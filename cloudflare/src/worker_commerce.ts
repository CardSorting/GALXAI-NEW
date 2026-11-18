// [LAYER: INFRASTRUCTURE]
// Cloudflare Edge Commerce Acceleration: Workers KV + D1 Caching for Carts,
// Anti-Enumeration D1 Order Tracking Cache, Authorized Edge Reorder Guards,
// and Edge-Native Magic Tracking Link Email Dispatch via `worker_email.ts`.
import {
  type AuthPrincipal,
  constantTimeEqual,
  edgeSha256Hex,
  type Env,
} from "./worker_auth";
import { escapeHtmlEdge, sendWorkerTransactionalEmail } from "./worker_email";
import { edgeErrorJson, tryParseJsonObject } from "./shared";

function maskEmailEdge(email: string): string | null {
  const at = email.indexOf("@");
  if (at <= 0 || at === email.length - 1) return null;
  const first = email[0];
  const domain = email.slice(at + 1);
  return `${first}***@${domain}`.toLowerCase();
}

export async function pruneStaleEdgeCarts(env: Env): Promise<void> {
  try {
    await env.DB.prepare(
      `DELETE FROM cms_edge_carts WHERE datetime(updated_at) < datetime('now', '-7 days')`
    ).run();
  } catch {
    // Best-effort cleanup if migration pending
  }
}

interface CachedOrderRow {
  order_id: string;
  tenant_id?: string | null;
  site_slug: string;
  app_id: string;
  customer_id: string;
  customer_user_id: string | null;
  guest_uid: string | null;
  tracking_token_hash: string | null;
  customer_email_hash: string | null;
  recipient_email: string | null;
  owner_view_json: string;
  public_view_json: string;
  order_items_json: string;
  updated_at: string;
}

interface CachedPortalSession {
  site_slug?: string;
  user_id?: string;
  customer_id?: string | null;
  account_kind?: string;
  role?: string;
}

function safeDecodeSegment(raw: string): string | null {
  try {
    const dec = decodeURIComponent(raw).trim();
    if (!dec || dec.includes("/") || dec.includes("..") || dec.includes("\0")) return null;
    return dec;
  } catch {
    return null;
  }
}

function withCacheHeader(resp: Response, tag: string): Response {
  const headers = new Headers(resp.headers);
  headers.set("x-galxai-edge-cache", tag);
  return new Response(resp.body, {
    status: resp.status,
    statusText: resp.statusText,
    headers,
  });
}

function withTextBodyAndCacheHeader(resp: Response, textBody: string, tag: string): Response {
  const headers = new Headers(resp.headers);
  headers.set("x-galxai-edge-cache", tag);
  return new Response(textBody, {
    status: resp.status,
    statusText: resp.statusText,
    headers,
  });
}

function extractPortalToken(request: Request): string | null {
  const pt = request.headers.get("x-portal-token")?.trim();
  if (pt) return pt;
  const auth = request.headers.get("authorization") ?? "";
  const bearer = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
  if (bearer && (bearer.startsWith("cusr_") || bearer.startsWith("cadm_"))) {
    return bearer;
  }
  return null;
}

function extractGuestCartToken(request: Request): string | null {
  const gt = request.headers.get("x-cart-token")?.trim();
  return gt && gt.length >= 12 ? gt : null;
}

async function resolveCartIdentityKey(
  portalTok: string | null,
  guestTok: string | null
): Promise<string | null> {
  if (portalTok) {
    return `portal:${await edgeSha256Hex(portalTok)}`;
  }
  if (guestTok) {
    return `guest:${await edgeSha256Hex(guestTok)}`;
  }
  return null;
}

async function resolveCachedPortalSession(
  env: Env,
  siteSlug: string,
  portalTok: string | null
): Promise<CachedPortalSession | null> {
  if (!portalTok) return null;
  try {
    const hash = await edgeSha256Hex(portalTok);
    const raw = await env.TOKEN_CACHE.get(`portal_sess:${hash}`);
    if (!raw) return null;
    const sess = tryParseJsonObject(raw) as CachedPortalSession | null;
    if (!sess || !sess.site_slug || sess.site_slug !== siteSlug) {
      return null;
    }
    return sess;
  } catch {
    return null;
  }
}

async function forwardToContainer(
  request: Request,
  env: Env,
  _principal: AuthPrincipal | null,
  fwdHeaders: Headers,
  bufferedBody?: ArrayBuffer | null
): Promise<Response> {
  const containerId = env.GALXAI_CONTAINER.idFromName("galxai-primary");
  const hasBody = request.method !== "GET" && request.method !== "HEAD";
  const fwdReq =
    bufferedBody !== undefined && bufferedBody !== null
      ? new Request(request.url, { method: request.method, headers: fwdHeaders, body: bufferedBody })
      : new Request(request, { headers: fwdHeaders });
  return env.GALXAI_CONTAINER.get(containerId).fetch(
    hasBody ? fwdReq : new Request(request, { headers: fwdHeaders })
  );
}

async function writeCartCache(
  env: Env,
  siteSlug: string,
  cartIdKey: string,
  cartJson: string
): Promise<void> {
  const kvKey = `cart:${siteSlug}:${cartIdKey}`;
  try {
    await env.TOKEN_CACHE.put(kvKey, cartJson, { expirationTtl: 60 });
    await env.DB.prepare(
      `INSERT INTO cms_edge_carts (site_slug, identity_key, cart_json, updated_at)
       VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
       ON CONFLICT(site_slug, identity_key) DO UPDATE SET
         cart_json = excluded.cart_json,
         updated_at = excluded.updated_at`
    )
      .bind(siteSlug, cartIdKey, cartJson)
      .run();
  } catch {
    // Best-effort edge cache write
  }
}

async function clearCartCache(env: Env, siteSlug: string, cartIdKey: string | null): Promise<void> {
  if (!cartIdKey) return;
  try {
    await env.TOKEN_CACHE.delete(`cart:${siteSlug}:${cartIdKey}`);
    await env.DB.prepare(`DELETE FROM cms_edge_carts WHERE site_slug = ?1 AND identity_key = ?2`)
      .bind(siteSlug, cartIdKey)
      .run();
  } catch {
    // Best-effort edge cache invalidation
  }
}

async function verifyCachedOrderAccess(
  row: CachedOrderRow,
  orderTokenQuery: string | null,
  emailQuery: string | null,
  guestTok: string | null,
  portalTok: string | null,
  portalSess: CachedPortalSession | null,
  principal: AuthPrincipal | null
): Promise<"owner" | "public" | "miss" | "denied"> {
  if (principal?.permissions.includes("accounts:read")) {
    if (!row.tenant_id) {
      return "miss";
    }
    return row.tenant_id === principal.tenantId ? "owner" : "denied";
  }
  if (portalSess) {
    if (portalSess.account_kind === "staff") return "owner";
    if (
      portalSess.account_kind === "customer" &&
      (portalSess.customer_id === row.customer_id ||
        (row.customer_user_id && portalSess.user_id === row.customer_user_id))
    ) {
      return "owner";
    }
  }
  const cleanToken = orderTokenQuery?.trim() ?? "";
  if (cleanToken && row.tracking_token_hash) {
    const providedHash = await edgeSha256Hex(cleanToken);
    if (await constantTimeEqual(providedHash, row.tracking_token_hash)) {
      return "owner";
    }
  }
  if (guestTok && row.guest_uid) {
    const ghash = await edgeSha256Hex(guestTok);
    const expectedGuestUid = `usr_guest_${ghash.slice(0, 24)}`;
    if (await constantTimeEqual(expectedGuestUid, row.guest_uid)) {
      return "owner";
    }
  }
  const normEmail = emailQuery?.trim().toLowerCase() ?? "";
  if (
    normEmail &&
    !normEmail.endsWith("@guest.local") &&
    !normEmail.endsWith("@galxai.local")
  ) {
    if (row.customer_email_hash) {
      const providedEmailHash = await edgeSha256Hex(normEmail);
      if (await constantTimeEqual(providedEmailHash, row.customer_email_hash)) {
        return "public";
      }
    } else if (!cleanToken && !portalTok && !guestTok) {
      return "miss";
    }
  }
  if (portalTok && !portalSess) {
    return "miss";
  }
  return "denied";
}

async function populateOrderCacheFromView(
  env: Env,
  siteSlug: string,
  view: Record<string, unknown>,
  rawEmailHint: string | null,
  guestTok: string | null,
  portalSess: CachedPortalSession | null,
  principal: AuthPrincipal | null = null
): Promise<void> {
  const orderId = typeof view.order_id === "string" ? view.order_id : "";
  if (!orderId) return;
  const resolvedTenantId =
    typeof view.tenant_id === "string" && view.tenant_id.trim()
      ? view.tenant_id.trim()
      : principal?.tenantId ?? null;
  const tok = typeof view.tracking_token === "string" ? view.tracking_token.trim() : "";
  const tokHash = tok ? await edgeSha256Hex(tok) : null;
  const cleanEmail = rawEmailHint?.trim().toLowerCase() ?? "";
  const validEmail =
    cleanEmail && !cleanEmail.endsWith("@guest.local") && !cleanEmail.endsWith("@galxai.local")
      ? cleanEmail
      : null;
  const expectedMasked =
    typeof view.customer_email_masked === "string" ? view.customer_email_masked.trim().toLowerCase() : "";
  const emailVerifiedForCache =
    Boolean(validEmail && expectedMasked && maskEmailEdge(validEmail) === expectedMasked);
  const emailHash = emailVerifiedForCache && validEmail ? await edgeSha256Hex(validEmail) : null;
  const guestUid =
    guestTok && view.viewer_scope === "guest_verified"
      ? `usr_guest_${(await edgeSha256Hex(guestTok)).slice(0, 24)}`
      : null;
  const publicViewObj = {
    ...view,
    shipping_address: null,
    tracking_token: null,
    viewer_scope: "guest_verified",
  };
  const ownerJson = JSON.stringify(view);
  const publicJson = JSON.stringify(publicViewObj);
  const itemsJson = JSON.stringify(Array.isArray(view.items) ? view.items : []);
  try {
    await env.DB.prepare(
      `INSERT INTO cms_order_tracking_cache
       (order_id, site_slug, app_id, customer_id, customer_user_id, guest_uid,
        tracking_token_hash, customer_email_hash, recipient_email, owner_view_json,
        public_view_json, order_items_json, tenant_id, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
       ON CONFLICT(order_id) DO UPDATE SET
         tracking_token_hash = COALESCE(excluded.tracking_token_hash, cms_order_tracking_cache.tracking_token_hash),
         customer_email_hash = COALESCE(excluded.customer_email_hash, cms_order_tracking_cache.customer_email_hash),
         recipient_email = COALESCE(excluded.recipient_email, cms_order_tracking_cache.recipient_email),
         guest_uid = COALESCE(excluded.guest_uid, cms_order_tracking_cache.guest_uid),
         tenant_id = COALESCE(excluded.tenant_id, cms_order_tracking_cache.tenant_id),
         owner_view_json = CASE
           WHEN excluded.tracking_token_hash IS NOT NULL THEN excluded.owner_view_json
           ELSE cms_order_tracking_cache.owner_view_json
         END,
         public_view_json = excluded.public_view_json,
         order_items_json = excluded.order_items_json,
         updated_at = excluded.updated_at`
    )
      .bind(
        orderId,
        siteSlug,
        siteSlug,
        portalSess?.customer_id ?? "cached",
        portalSess?.user_id ?? null,
        guestUid,
        tokHash,
        emailHash,
        null,
        ownerJson,
        publicJson,
        itemsJson,
        resolvedTenantId
      )
      .run();
  } catch {
    // Best-effort D1 cache population
  }
}

export async function handleEdgeCommerceRoute(
  request: Request,
  url: URL,
  env: Env,
  principal: AuthPrincipal | null,
  useEdgeControlPlane: boolean,
  fwdHeaders: Headers
): Promise<Response | null> {
  if (!useEdgeControlPlane) return null;
  const siteMatch = url.pathname.match(/^\/v1\/cms\/sites\/([^/]+)(\/.*)$/);
  if (!siteMatch) return null;
  const siteSlug = safeDecodeSegment(siteMatch[1]);
  if (!siteSlug) return null;
  const rest = siteMatch[2];
  const portalTok = extractPortalToken(request);
  const guestTok = extractGuestCartToken(request);
  const cartIdKey = await resolveCartIdentityKey(portalTok, guestTok);

  // 1. Tracking Lookup: GET /ops/orders/:order_id/tracking
  const trackMatch = rest.match(/^\/ops\/orders\/([^/]+)\/tracking$/);
  if (trackMatch && request.method === "GET") {
    const orderId = safeDecodeSegment(trackMatch[1]);
    if (!orderId) return null;
    const portalSess = await resolveCachedPortalSession(env, siteSlug, portalTok);
    try {
      const row = await env.DB.prepare(
        `SELECT * FROM cms_order_tracking_cache
         WHERE order_id = ?1 AND (site_slug = ?2 OR app_id = ?2) LIMIT 1`
      )
        .bind(orderId, siteSlug)
        .first<CachedOrderRow>();
      if (row) {
        const verdict = await verifyCachedOrderAccess(
          row,
          url.searchParams.get("order_token"),
          url.searchParams.get("email"),
          guestTok,
          portalTok,
          portalSess,
          principal
        );
        if (verdict === "owner" || verdict === "public") {
          const payload = verdict === "owner" ? row.owner_view_json : row.public_view_json;
          return new Response(payload, {
            status: 200,
            headers: {
              "content-type": "application/json",
              "cache-control": "no-store",
              "x-galxai-edge-cache": "HIT-D1",
            },
          });
        }
        if (verdict === "denied") {
          return withCacheHeader(
            edgeErrorJson(404, "not_found", "order not found or verification details did not match"),
            "REJECT-D1"
          );
        }
      }
    } catch {
      // Fall through to container if D1 migration not yet applied
    }
    const resp = await forwardToContainer(request, env, principal, fwdHeaders);
    if (resp.ok) {
      const raw = await resp.text();
      const viewObj = tryParseJsonObject(raw);
      if (viewObj) {
        await populateOrderCacheFromView(
          env,
          siteSlug,
          viewObj,
          url.searchParams.get("email"),
          guestTok,
          portalSess,
          principal
        );
      }
      return withTextBodyAndCacheHeader(resp, raw, "MISS");
    }
    return withCacheHeader(resp, "MISS");
  }

  // 2. Authorized One-Click Reorder: POST /ops/orders/:order_id/reorder
  const reorderMatch = rest.match(/^\/ops\/orders\/([^/]+)\/reorder$/);
  if (reorderMatch && request.method === "POST") {
    const orderId = safeDecodeSegment(reorderMatch[1]);
    if (!orderId) return null;
    const cl = Number(request.headers.get("content-length") ?? "0");
    if (Number.isFinite(cl) && cl > 65_536) {
      return edgeErrorJson(413, "payload_too_large", "request body exceeds 64 KiB limit");
    }
    const rawBody = await request.arrayBuffer();
    if (rawBody.byteLength > 65_536) {
      return edgeErrorJson(413, "payload_too_large", "request body exceeds 64 KiB limit");
    }
    const bodyObj = tryParseJsonObject(new TextDecoder().decode(rawBody));
    const orderTok =
      url.searchParams.get("order_token") ??
      (typeof bodyObj?.order_token === "string" ? bodyObj.order_token : null);
    const emailParam =
      url.searchParams.get("email") ??
      (typeof bodyObj?.email === "string" ? bodyObj.email : null);
    const portalSess = await resolveCachedPortalSession(env, siteSlug, portalTok);
    try {
      const row = await env.DB.prepare(
        `SELECT * FROM cms_order_tracking_cache
         WHERE order_id = ?1 AND (site_slug = ?2 OR app_id = ?2) LIMIT 1`
      )
        .bind(orderId, siteSlug)
        .first<CachedOrderRow>();
      if (row) {
        const verdict = await verifyCachedOrderAccess(
          row,
          orderTok,
          emailParam,
          guestTok,
          portalTok,
          portalSess,
          principal
        );
        if (verdict === "denied") {
          return withCacheHeader(
            edgeErrorJson(404, "not_found", "order not found or verification details did not match"),
            "REJECT-D1"
          );
        }
      }
    } catch {
      // Fall through to container
    }
    const resp = await forwardToContainer(request, env, principal, fwdHeaders, rawBody);
    if (resp.ok && cartIdKey) {
      const cartJson = await resp.text();
      await writeCartCache(env, siteSlug, cartIdKey, cartJson);
      return withTextBodyAndCacheHeader(resp, cartJson, "WRITE-THROUGH");
    }
    return resp;
  }

  // 3. Magic Tracking Link Email: POST /ops/orders/:order_id/request-link
  const reqLinkMatch = rest.match(/^\/ops\/orders\/([^/]+)\/request-link$/);
  if (reqLinkMatch && request.method === "POST") {
    const orderId = safeDecodeSegment(reqLinkMatch[1]);
    if (!orderId) return null;
    if (env.EMAIL) {
      try {
        const row = await env.DB.prepare(
          `SELECT site_slug, recipient_email, owner_view_json FROM cms_order_tracking_cache
           WHERE order_id = ?1 AND (site_slug = ?2 OR app_id = ?2) LIMIT 1`
        )
          .bind(orderId, siteSlug)
          .first<{ site_slug: string; recipient_email: string | null; owner_view_json: string }>();
        if (row && row.recipient_email) {
          const rlKey = `rl:reqlink:${siteSlug}:${orderId}`;
          const recentlySent = await env.TOKEN_CACHE.get(rlKey);
          if (!recentlySent) {
            await env.TOKEN_CACHE.put(rlKey, "1", { expirationTtl: 60 });
            const view = tryParseJsonObject(row.owner_view_json);
            const tok = typeof view?.tracking_token === "string" ? view.tracking_token : "";
            const status = typeof view?.status === "string" ? view.status : "confirmed";
            const tokenQs = tok ? `&order_token=${encodeURIComponent(tok)}` : "";
            const link = `${url.origin}/v1/cms/sites/${encodeURIComponent(row.site_slug)}/portal?view=order&order_id=${encodeURIComponent(orderId)}${tokenQs}`;
            await sendWorkerTransactionalEmail(env, {
              siteSlug: row.site_slug,
              orderId,
              templateKind: "order_tracking_link",
              to: row.recipient_email,
              subject: `Your Order Status & Tracking Link — ${orderId}`,
              text: `Track live order ${orderId} (${status}): ${link}`,
              html: `<p>Track order <code>${escapeHtmlEdge(orderId)}</code> (status: <strong>${escapeHtmlEdge(status)}</strong>):</p><p><a href="${escapeHtmlEdge(link)}">Open Live Order Status</a></p>`,
            });
          }
          return Response.json(
            {
              accepted: true,
              delivery: "cloudflare_email_service",
              message:
                "If an order with a verified receipt email matches this ID, a direct tracking link has been sent.",
            },
            { status: 202, headers: { "x-galxai-edge-cache": "HIT-D1" } }
          );
        }
      } catch {
        // Fall through on cache miss
      }
    }
    return null;
  }

  // 4. Edge Cart Cache: GET/POST/PUT/PATCH/DELETE /ops/cart*
  if (rest === "/ops/cart" && request.method === "GET" && cartIdKey) {
    try {
      const kvHit = await env.TOKEN_CACHE.get(`cart:${siteSlug}:${cartIdKey}`);
      if (kvHit) {
        return new Response(kvHit, {
          status: 200,
          headers: {
            "content-type": "application/json",
            "cache-control": "no-store",
            "x-galxai-edge-cache": "HIT-KV",
          },
        });
      }
      const d1Hit = await env.DB.prepare(
        `SELECT cart_json FROM cms_edge_carts WHERE site_slug = ?1 AND identity_key = ?2 LIMIT 1`
      )
        .bind(siteSlug, cartIdKey)
        .first<{ cart_json: string }>();
      if (d1Hit?.cart_json) {
        await env.TOKEN_CACHE.put(`cart:${siteSlug}:${cartIdKey}`, d1Hit.cart_json, {
          expirationTtl: 60,
        });
        return new Response(d1Hit.cart_json, {
          status: 200,
          headers: {
            "content-type": "application/json",
            "cache-control": "no-store",
            "x-galxai-edge-cache": "HIT-D1",
          },
        });
      }
    } catch {
      // Fall through cleanly
    }
    const resp = await forwardToContainer(request, env, principal, fwdHeaders);
    if (resp.ok) {
      const cartJson = await resp.text();
      await writeCartCache(env, siteSlug, cartIdKey, cartJson);
      return withTextBodyAndCacheHeader(resp, cartJson, "MISS");
    }
    return withCacheHeader(resp, "MISS");
  }

  if (
    (rest === "/ops/cart/items" || rest.startsWith("/ops/cart/items/") || rest === "/ops/cart/sync") &&
    cartIdKey
  ) {
    const resp = await forwardToContainer(request, env, principal, fwdHeaders);
    if (resp.ok) {
      const cartJson = await resp.text();
      await writeCartCache(env, siteSlug, cartIdKey, cartJson);
      return withTextBodyAndCacheHeader(resp, cartJson, "WRITE-THROUGH");
    }
    return resp;
  }

  if (rest === "/ops/cart/checkout" && request.method === "POST") {
    const resp = await forwardToContainer(request, env, principal, fwdHeaders);
    if (resp.ok) {
      await clearCartCache(env, siteSlug, cartIdKey);
    }
    return resp;
  }

  // 5. Auth Session Caching + Guest Cart Merge Invalidations
  if ((rest === "/auth/login" || rest === "/auth/register") && request.method === "POST") {
    const resp = await forwardToContainer(request, env, principal, fwdHeaders);
    if (resp.ok) {
      const raw = await resp.text();
      const session = tryParseJsonObject(raw);
      const issuedTok = typeof session?.token === "string" ? session.token : "";
      const usr = session?.user as Record<string, unknown> | undefined;
      if (issuedTok && usr) {
        const tokHash = await edgeSha256Hex(issuedTok);
        await env.TOKEN_CACHE.put(
          `portal_sess:${tokHash}`,
          JSON.stringify({
            site_slug: siteSlug,
            user_id: usr.user_id,
            customer_id: usr.customer_id ?? null,
            account_kind: usr.account_kind,
            role: usr.role,
          }),
          { expirationTtl: 900 }
        );
      }
      if (guestTok) {
        await clearCartCache(env, siteSlug, `guest:${await edgeSha256Hex(guestTok)}`);
      }
      return new Response(raw, { status: resp.status, headers: resp.headers });
    }
    return resp;
  }

  if ((rest === "/auth/logout" || rest === "/auth/password") && request.method === "POST" && portalTok) {
    const resp = await forwardToContainer(request, env, principal, fwdHeaders);
    if (resp.ok) {
      const tokHash = await edgeSha256Hex(portalTok);
      await env.TOKEN_CACHE.delete(`portal_sess:${tokHash}`);
      if (rest === "/auth/logout") {
        await clearCartCache(env, siteSlug, `portal:${tokHash}`);
      }
    }
    return resp;
  }

  // 6. Order / Fulfillment / Webhook Mutation Cache Coherency
  const orderMutMatch = rest.match(
    /^\/ops\/orders\/([^/]+)\/(status|capture|fulfill|refund)$/
  );
  if (
    orderMutMatch ||
    rest === "/ops/payments/webhook" ||
    /^\/ops\/shipments\/[^/]+\/events$/.test(rest) ||
    /^\/ops\/returns\/[^/]+\/process$/.test(rest)
  ) {
    const resp = await forwardToContainer(request, env, principal, fwdHeaders);
    if (resp.ok && !resp.headers.get("x-galxai-d1-synced")) {
      const explicitOid = orderMutMatch ? safeDecodeSegment(orderMutMatch[1]) : null;
      try {
        if (explicitOid) {
          await env.DB.prepare(
            `DELETE FROM cms_order_tracking_cache WHERE order_id = ?1 AND (site_slug = ?2 OR app_id = ?2)`
          )
            .bind(explicitOid, siteSlug)
            .run();
        } else {
          await env.DB.prepare(
            `DELETE FROM cms_order_tracking_cache WHERE site_slug = ?1 OR app_id = ?1`
          )
            .bind(siteSlug)
            .run();
        }
      } catch {
        // Ignore if D1 table unavailable
      }
    }
    return resp;
  }

  return null;
}
