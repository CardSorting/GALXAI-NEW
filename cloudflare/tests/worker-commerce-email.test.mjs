// [LAYER: INFRASTRUCTURE]
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import crypto from "node:crypto";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const hereDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(hereDir, "../..");
const frontendPkgUrl = pathToFileURL(path.join(repoRoot, "frontend", "package.json"));
const require = createRequire(frontendPkgUrl);
const ts = require("typescript");

function loadCompiledWorkerModule() {
  const srcDir = path.join(repoRoot, "cloudflare", "src");
  const outDir = fs.mkdtempSync(path.join(os.tmpdir(), "galxai-worker-test-"));
  for (const name of fs.readdirSync(srcDir)) {
    if (!name.endsWith(".ts") || name.endsWith(".d.ts")) continue;
    const raw = fs.readFileSync(path.join(srcDir, name), "utf8");
    const rewritten = raw.replace(
      /(from\s+["'])(\.\/[^"']+)(["'])/g,
      (_m, prefix, spec, suffix) => `${prefix}${spec}.mjs${suffix}`,
    );
    const out = ts.transpileModule(rewritten, {
      compilerOptions: {
        module: ts.ModuleKind.ESNext,
        target: ts.ScriptTarget.ES2022,
      },
      fileName: name,
    });
    fs.writeFileSync(
      path.join(outDir, name.replace(/\.ts$/, ".mjs")),
      out.outputText,
      "utf8",
    );
  }
  return import(pathToFileURL(path.join(outDir, "worker.mjs")).href);
}

function createMockEdgeEnv(containerHandler) {
  const orderCache = new Map();
  const edgeCarts = new Map();
  const emailMessages = [];
  const kvStore = new Map();
  const sentEmails = [];
  const containerCalls = [];

  const createStatement = (sql) => {
    const stmt = {
      _args: [],
      bind(...args) {
        stmt._args = args;
        return stmt;
      },
      async first() {
        const s = sql.replace(/\s+/g, " ").trim();
        if (s === "SELECT 1") return { 1: 1 };
        if (s.includes("FROM cms_order_tracking_cache")) {
          const orderId = String(stmt._args[0] ?? "");
          const row = orderCache.get(orderId);
          if (!row) return null;
          if (stmt._args.length >= 2) {
            const siteRef = String(stmt._args[1] ?? "");
            if (row.site_slug !== siteRef && row.app_id !== siteRef) return null;
          }
          return { ...row };
        }
        if (s.includes("FROM cms_edge_carts")) {
          const k = `${stmt._args[0]}::${stmt._args[1]}`;
          const row = edgeCarts.get(k);
          return row ? { cart_json: row.cart_json } : null;
        }
        if (s.includes("FROM cms_email_messages")) {
          const [siteSlug, cfMsgId] = stmt._args;
          const found = emailMessages.find(
            (m) =>
              m.site_slug === String(siteSlug ?? "") &&
              m.direction === "inbound" &&
              m.cf_message_id === String(cfMsgId ?? "")
          );
          return found ? { message_id: found.message_id } : null;
        }
        return null;
      },
      async all() {
        return { results: [] };
      },
      async run() {
        const s = sql.replace(/\s+/g, " ").trim();
        if (s.startsWith("INSERT INTO cms_order_tracking_cache")) {
          const [
            order_id,
            site_slug,
            app_id,
            customer_id,
            customer_user_id,
            guest_uid,
            tracking_token_hash,
            customer_email_hash,
            recipient_email,
            owner_view_json,
            public_view_json,
            order_items_json,
            tenant_id,
          ] = stmt._args;
          const prev = orderCache.get(order_id);
          orderCache.set(order_id, {
            order_id,
            site_slug,
            app_id,
            customer_id,
            customer_user_id,
            guest_uid: guest_uid ?? prev?.guest_uid ?? null,
            tracking_token_hash: tracking_token_hash ?? prev?.tracking_token_hash ?? null,
            customer_email_hash: customer_email_hash ?? prev?.customer_email_hash ?? null,
            recipient_email: recipient_email ?? prev?.recipient_email ?? null,
            tenant_id: tenant_id ?? prev?.tenant_id ?? null,
            owner_view_json:
              !tracking_token_hash && prev?.tracking_token_hash
                ? prev.owner_view_json
                : owner_view_json,
            public_view_json,
            order_items_json,
            updated_at: new Date().toISOString(),
          });
        } else if (s.startsWith("DELETE FROM cms_order_tracking_cache WHERE order_id")) {
          const oid = String(stmt._args[0] ?? "");
          if (stmt._args.length >= 2) {
            const siteRef = String(stmt._args[1] ?? "");
            const row = orderCache.get(oid);
            if (row && (row.site_slug === siteRef || row.app_id === siteRef)) {
              orderCache.delete(oid);
            }
          } else {
            orderCache.delete(oid);
          }
        } else if (s.startsWith("DELETE FROM cms_order_tracking_cache WHERE site_slug")) {
          const siteRef = String(stmt._args[0] ?? "");
          for (const [oid, row] of orderCache.entries()) {
            if (row.site_slug === siteRef || row.app_id === siteRef) orderCache.delete(oid);
          }
        } else if (s.startsWith("INSERT INTO cms_edge_carts")) {
          const [site_slug, identity_key, cart_json] = stmt._args;
          edgeCarts.set(`${site_slug}::${identity_key}`, { site_slug, identity_key, cart_json });
        } else if (s.startsWith("DELETE FROM cms_edge_carts")) {
          edgeCarts.delete(`${stmt._args[0]}::${stmt._args[1]}`);
        } else if (s.includes("INTO cms_email_messages")) {
          const [
            message_id,
            site_slug,
            order_id,
            direction,
            template_kind,
            sender_email,
            recipient_email,
            subject,
            status,
            cf_message_id,
          ] = stmt._args;
          emailMessages.push({
            message_id,
            site_slug,
            order_id,
            direction,
            template_kind,
            sender_email,
            recipient_email,
            subject,
            status,
            cf_message_id,
          });
        }
        return { success: true };
      },
    };
    return stmt;
  };

  const env = {
    GALXAI_INTERNAL_SECRET: "edge-internal-secret-1",
    GALXAI_EMAIL_FROM: "orders@orders.galx.ai",
    GALXAI_EMAIL_FROM_NAME: "GALXAI Storefront",
    DB: {
      prepare: (sql) => createStatement(sql),
      batch: async (stmts) => {
        const res = [];
        for (const st of stmts) res.push(await st.run());
        return res;
      },
    },
    TOKEN_CACHE: {
      async get(key) {
        return kvStore.has(key) ? kvStore.get(key) : null;
      },
      async put(key, val) {
        kvStore.set(key, val);
      },
      async delete(key) {
        kvStore.delete(key);
      },
    },
    EMAIL: {
      async send(msg) {
        sentEmails.push(msg);
        return { messageId: `cf_msg_${sentEmails.length}` };
      },
    },
    GALXAI_CONTAINER: {
      idFromName: (name) => `do:${name}`,
      get: (_id) => ({
        async fetch(input, init) {
          const req = input instanceof Request ? input : new Request(input, init);
          containerCalls.push(`${req.method} ${new URL(req.url).pathname}${new URL(req.url).search}`);
          return containerHandler(req);
        },
      }),
    },
  };

  return { env, orderCache, edgeCarts, emailMessages, kvStore, sentEmails, containerCalls };
}

test("Cloudflare Worker caches verified order tracking in D1, guards reorder + caches cart in KV/D1, and dispatches/receives Cloudflare Email Service messages", async () => {
  const { default: worker } = await loadCompiledWorkerModule();
  const orderId = "ord_edge123456";
  const validToken = "otk_valid_secret_99";
  const customerEmail = "buyer@example.com";

  const mockOrderView = {
    order_id: orderId,
    status: "fulfilled",
    fulfillment_status: "fulfilled",
    payment_status: "captured",
    shipping_address: {
      label: "HQ",
      line1: "100 Edge Way",
      city: "Austin",
      country: "US",
      postal_code: "78701",
    },
    customer_email_masked: "b***@example.com",
    tracking_token: validToken,
    items: [{ product_id: "prod_1", sku: "SKU-1", title: "Edge Kit", quantity: 2, unit_price_cents: 2500, line_total_cents: 5000 }],
    subtotal_cents: 5000,
    discount_cents: 0,
    shipping_cents: 0,
    tax_cents: 413,
    total_cents: 5413,
    steps: [{ key: "placed", label: "Order Placed", state: "completed", detail: "Placed" }],
    shipments: [],
    can_reorder: true,
    can_request_return: false,
    viewer_scope: "owner",
  };

  const inboundContainerRequests = [];
  const { env, sentEmails, emailMessages, containerCalls } = createMockEdgeEnv(async (req) => {
    const u = new URL(req.url);
    if (u.pathname === `/v1/cms/sites/acme/ops/orders/${orderId}/tracking`) {
      return Response.json(mockOrderView);
    }
    if (u.pathname === `/v1/cms/sites/acme/ops/orders/${orderId}/reorder` && req.method === "POST") {
      return Response.json({
        cart_id: "crt_reordered",
        items: [{ product_id: "prod_1", sku: "SKU-1", title: "Edge Kit", quantity: 2, unit_price_cents: 2500 }],
      });
    }
    if (u.pathname === "/v1/cms/sites/acme/ops/orders/ord_unknown999/request-link" && req.method === "POST") {
      return Response.json({ accepted: true, message: "If a matching order exists, a link was sent." }, { status: 202 });
    }
    if (u.pathname === "/internal/cms/ops/inbound-email") {
      const payload = await req.json();
      inboundContainerRequests.push({
        search: u.search,
        secret: req.headers.get("x-galxai-internal-secret"),
        payload,
      });
      return Response.json({ status: "received" });
    }
    return new Response("not found", { status: 404 });
  });

  // 1. First tracking lookup misses D1, proxies to container (MISS), and populates D1
  const r1 = await worker.fetch(
    new Request(
      `https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/tracking?order_token=${validToken}&email=${encodeURIComponent(customerEmail)}`,
    ),
    env,
  );
  assert.equal(r1.status, 200);
  assert.equal(r1.headers.get("x-galxai-edge-cache"), "MISS");
  const d1MissBody = await r1.json();
  assert.equal(d1MissBody.order_id, orderId);

  // 2. Second tracking lookup by token hits D1 directly (HIT-D1) with full owner_view_json (no container hop!)
  const callsAfterFirst = containerCalls.length;
  const r2 = await worker.fetch(
    new Request(`https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/tracking?order_token=${validToken}`),
    env,
  );
  assert.equal(r2.status, 200);
  assert.equal(r2.headers.get("x-galxai-edge-cache"), "HIT-D1");
  assert.equal(containerCalls.length, callsAfterFirst, "HIT-D1 must not call origin container");
  const ownerHitBody = await r2.json();
  assert.equal(ownerHitBody.tracking_token, validToken);

  // 3. Email-only lookup hits D1 with masked public_view_json (no shipping street or tracking token leaked!)
  const r3 = await worker.fetch(
    new Request(`https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/tracking?email=${encodeURIComponent(customerEmail)}`),
    env,
  );
  assert.equal(r3.status, 200);
  assert.equal(r3.headers.get("x-galxai-edge-cache"), "HIT-D1");
  const publicHitBody = await r3.json();
  assert.equal(publicHitBody.shipping_address, null);
  assert.equal(publicHitBody.tracking_token, null);

  // 4. Wrong token rejected at edge with 404 REJECT-D1 without touching container
  const r4 = await worker.fetch(
    new Request(`https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/tracking?order_token=otk_wrong`),
    env,
  );
  assert.equal(r4.status, 404);
  assert.equal(r4.headers.get("x-galxai-edge-cache"), "REJECT-D1");
  assert.equal(containerCalls.length, callsAfterFirst);

  // 5. Authorized reorder: bad token rejected at edge (404 REJECT-D1); valid token forwards & writes KV+D1 cart cache
  const guestToken = "guest_browser_tok_123456";
  const badReorder = await worker.fetch(
    new Request(`https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/reorder`, {
      method: "POST",
      headers: { "content-type": "application/json", "x-cart-token": guestToken },
      body: JSON.stringify({ order_token: "otk_wrong" }),
    }),
    env,
  );
  assert.equal(badReorder.status, 404);
  assert.equal(badReorder.headers.get("x-galxai-edge-cache"), "REJECT-D1");

  const goodReorder = await worker.fetch(
    new Request(`https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/reorder`, {
      method: "POST",
      headers: { "content-type": "application/json", "x-cart-token": guestToken },
      body: JSON.stringify({ order_token: validToken }),
    }),
    env,
  );
  assert.equal(goodReorder.status, 200);
  assert.equal(goodReorder.headers.get("x-galxai-edge-cache"), "WRITE-THROUGH");

  const callsBeforeCartGet = containerCalls.length;
  const cachedCart = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/acme/ops/cart", {
      headers: { "x-cart-token": guestToken },
    }),
    env,
  );
  assert.equal(cachedCart.status, 200);
  assert.equal(cachedCart.headers.get("x-galxai-edge-cache"), "HIT-KV");
  assert.equal(containerCalls.length, callsBeforeCartGet, "Cart GET must be served from KV cache");

  // 5b. Anti-poisoning guard: untrusted ?email= on token request cannot overwrite customer_email_hash or set recipient_email
  const poisonProbe = await worker.fetch(
    new Request(`https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/tracking?order_token=${validToken}&email=attacker@evil.com`),
    env,
  );
  assert.equal(poisonProbe.status, 200);
  const poisonCheck = await worker.fetch(
    new Request(`https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/tracking?email=attacker@evil.com`),
    env,
  );
  assert.equal(poisonCheck.status, 404);
  assert.equal(poisonCheck.headers.get("x-galxai-edge-cache"), "REJECT-D1");

  // Simulate Origin authoritative D1 mirror populating verified recipient_email for HIT-D1 magic-link dispatch
  await env.DB.prepare(
    `INSERT INTO cms_order_tracking_cache
     (order_id, site_slug, app_id, customer_id, customer_user_id, guest_uid,
      tracking_token_hash, customer_email_hash, recipient_email, owner_view_json,
      public_view_json, order_items_json, updated_at)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, '')`,
  )
    .bind(
      orderId,
      "acme",
      "acme",
      "cached",
      null,
      null,
      null,
      null,
      customerEmail,
      JSON.stringify(mockOrderView),
      JSON.stringify({ ...mockOrderView, shipping_address: null, tracking_token: null }),
      JSON.stringify(mockOrderView.items),
    )
    .run();

  // 6. Edge magic link request: known order dispatches email at edge (202 HIT-D1), unknown order still returns uniform 202
  const reqLinkKnown = await worker.fetch(
    new Request(`https://edge.galx.ai/v1/cms/sites/acme/ops/orders/${orderId}/request-link`, { method: "POST" }),
    env,
  );
  assert.equal(reqLinkKnown.status, 202);
  assert.equal(reqLinkKnown.headers.get("x-galxai-edge-cache"), "HIT-D1");
  assert.equal(sentEmails.length, 1);
  assert.equal(sentEmails[0].to[0].email, customerEmail);
  assert.ok(sentEmails[0].text.includes(`order_token=${encodeURIComponent(validToken)}`));

  const reqLinkUnknown = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/acme/ops/orders/ord_unknown999/request-link", { method: "POST" }),
    env,
  );
  assert.equal(reqLinkUnknown.status, 202);
  assert.equal(sentEmails.length, 1, "Unknown order must not send email");

  // 7. /internal/email/send guard + Worker binding dispatch
  const unauthSend = await worker.fetch(
    new Request("https://edge.galx.ai/internal/email/send", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ to: "a@b.com", subject: "Hi" }),
    }),
    env,
  );
  assert.equal(unauthSend.status, 401);

  const authSend = await worker.fetch(
    new Request("https://edge.galx.ai/internal/email/send", {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-galxai-internal-secret": env.GALXAI_INTERNAL_SECRET,
      },
      body: JSON.stringify({
        site_slug: "acme",
        order_id: orderId,
        template_kind: "shipment_dispatched",
        to: customerEmail,
        subject: "Your parcel is out for delivery",
        text: "Courier out for delivery",
        html: "<p>Courier out for delivery</p>",
      }),
    }),
    env,
  );
  assert.equal(authSend.status, 200);
  const authSendBody = await authSend.json();
  assert.equal(authSendBody.status, "sent_worker_binding");
  assert.equal(sentEmails.length, 2);

  // 8. Inbound Worker Email handler (`async email(message, env, ctx)`): auto-reply + container forward
  const mimeRaw = [
    `From: ${customerEmail}`,
    "To: support+acme@orders.galx.ai",
    `Subject: Question about order ${orderId}`,
    `Message-ID: <inbound-${crypto.randomUUID()}@mail.example.com>`,
    "",
    `Where is my order ${orderId}?`,
  ].join("\r\n");
  const rawStream = new ReadableStream({
    start(ctrl) {
      ctrl.enqueue(new TextEncoder().encode(mimeRaw));
      ctrl.close();
    },
  });
  const bgPromises = [];
  await worker.email(
    {
      from: customerEmail,
      to: "support+acme@orders.galx.ai",
      headers: new Headers({
        subject: `Question about order ${orderId}`,
        "message-id": "<msg-inbound-1@example.com>",
      }),
      raw: rawStream,
      rawSize: mimeRaw.length,
    },
    env,
    { waitUntil: (p) => bgPromises.push(Promise.resolve(p)) },
  );
  await Promise.all(bgPromises);

  assert.equal(sentEmails.length, 3, "Verified customer inbound email must trigger status auto-reply");
  assert.equal(sentEmails[2].to[0].email, customerEmail);
  assert.ok(sentEmails[2].text.includes(orderId));
  assert.equal(inboundContainerRequests.length, 1);
  assert.equal(inboundContainerRequests[0].search, "?slug=acme");
  assert.equal(inboundContainerRequests[0].secret, env.GALXAI_INTERNAL_SECRET);
  assert.equal(inboundContainerRequests[0].payload.order_id, orderId);
  assert.equal(inboundContainerRequests[0].payload.auto_replied_at_edge, true);
  assert.ok(emailMessages.some((m) => m.direction === "inbound" && m.status === "received"));
});

test("Zenith Cycle 4 Worker security, outbox rollback, WebSocket CORS, and session eviction regressions", async () => {
  const { default: worker } = await loadCompiledWorkerModule();
  const kvStore = new Map();
  const outboxRows = [{ entry_id: "obx_c4_1", tenant_id: "ten_1", run_id: "run_ws_1", dispatched: 0 }];
  const inboundLog = [];
  const inboundForwarded = [];
  const buyerDig = await crypto.subtle.digest("SHA-256", new TextEncoder().encode("buyer@example.com"));
  const buyerHashHex = Array.from(new Uint8Array(buyerDig)).map((b) => b.toString(16).padStart(2, "0")).join("");

  const env = {
    GALXAI_INTERNAL_SECRET: "edge-internal-secret-c4",
    GALXAI_EMAIL_FROM: "orders@orders.galx.ai",
    GALXAI_CORS_ORIGINS: "https://studio.galx.ai",
    CF_AI_GATEWAY_ID: "gw-test",
    TOKEN_CACHE: {
      async get(k) {
        return kvStore.has(k) ? kvStore.get(k) : null;
      },
      async put(k, v) {
        kvStore.set(k, v);
      },
      async delete(k) {
        kvStore.delete(k);
      },
    },
    DB: {
      prepare(sql) {
        const st = {
          _args: [],
          bind(...args) {
            st._args = args;
            return st;
          },
          async first() {
            const s = sql.replace(/\s+/g, " ").trim();
            if (s.includes("FROM api_tokens")) {
              return {
                tenant_id: "ten_1",
                account_id: "acct_1",
                role_id: "tenant_owner",
                scopes_override_json: null,
                expires_at: null,
              };
            }
            if (s.includes("FROM execution_runs")) {
              return { run_id: "run_ws_1", tenant_id: "ten_1", status: "STREAMING" };
            }
            if (s.includes("FROM cms_email_messages")) {
              const [slug, cfId] = st._args;
              const hit = inboundLog.find((m) => m.slug === slug && m.cf_id === cfId);
              return hit ? { message_id: hit.message_id } : null;
            }
            if (s.includes("FROM cms_order_tracking_cache")) {
              return {
                site_slug: "acme",
                customer_email_hash: buyerHashHex,
                owner_view_json: JSON.stringify({ order_id: "ord_c4test99", status: "confirmed" }),
              };
            }
            return null;
          },
          async all() {
            const s = sql.replace(/\s+/g, " ").trim();
            if (s.includes("FROM role_permissions")) {
              return {
                results: [
                  { permission_id: "runs:read" },
                  { permission_id: "accounts:write" },
                ],
              };
            }
            if (s.includes("FROM outbox_dispatch")) {
              return { results: outboxRows.filter((r) => r.dispatched === 0) };
            }
            return { results: [] };
          },
          async run() {
            const s = sql.replace(/\s+/g, " ").trim();
            if (s.startsWith("UPDATE outbox_dispatch SET dispatched = 1")) {
              const hit = outboxRows.find((r) => r.entry_id === st._args[0]);
              if (hit) hit.dispatched = 1;
            } else if (s.includes("INTO cms_email_messages")) {
              inboundLog.push({
                message_id: st._args[0],
                slug: st._args[1],
                cf_id: st._args[9],
              });
            }
            return { success: true };
          },
        };
        return st;
      },
      async batch(stmts) {
        const out = [];
        for (const s of stmts) out.push(await s.run());
        return out;
      },
    },
    DISPATCH_QUEUE: {
      async send() {
        throw new Error("queue unavailable");
      },
    },
    STREAM_HUB: {
      idFromName: (n) => `sh:${n}`,
      get: () => ({
        async fetch() {
          return { status: 101, statusText: "Switching Protocols", headers: new Headers(), body: null, webSocket: {} };
        },
      }),
    },
    GALXAI_CONTAINER: {
      idFromName: (n) => `do:${n}`,
      get: () => ({
        async fetch(input, init) {
          const req = input instanceof Request ? input : new Request(input, init);
          const u = new URL(req.url);
          if (u.pathname === "/internal/cms/ops/inbound-email") {
            inboundForwarded.push(await req.json());
          }
          return Response.json({ ok: true });
        },
      }),
    },
    ARTIFACTS: {
      async get() {
        return null;
      },
    },
    SINGLE_FLIGHT: {
      idFromName: (n) => `sf:${n}`,
      get: () => ({ async fetch() { return Response.json({ role: "leader", run_id: "r1" }); } }),
    },
    CMS_COORDINATION: {
      idFromName: (n) => `cc:${n}`,
      get: () => ({ async fetch() { return Response.json({ ok: true }); } }),
    },
    EMAIL: {
      async send() {
        return { messageId: "cf_dedup_1" };
      },
    },
  };

  // 1. Enterprise self-signup blocked with 403
  const entResp = await worker.fetch(
    new Request("https://edge.galx.ai/v1/auth/signup", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        email: "ent@example.com",
        display_name: "Ent",
        password: "Password!99",
        plan_tier: "enterprise",
      }),
    }),
    env,
  );
  assert.equal(entResp.status, 403);

  // 2. WebSocket 101 response passes untouched by applyCorsHeaders even with allowed Origin header
  const wsResp = await worker.fetch(
    new Request("https://edge.galx.ai/v1/runs/run_ws_1/events", {
      headers: { authorization: "Bearer gx_tok_test_ws", origin: "https://studio.galx.ai" },
    }),
    env,
  );
  assert.equal(wsResp.status, 101);
  assert.equal(wsResp.headers.has("access-control-allow-origin"), false);

  // 3. scheduled() leaves dispatched = 0 when DISPATCH_QUEUE.send throws
  await worker.scheduled({}, env);
  assert.equal(outboxRows[0].dispatched, 0);

  // 4. Duplicate inbound email Message-ID deduplicated & auto_replied_at_edge forwarded
  const makeMsg = () => {
    const rawText = "From: buyer@example.com\r\nTo: support+acme@orders.galx.ai\r\nSubject: ord_c4test99\r\n\r\nHello";
    return {
      from: "buyer@example.com",
      to: "support+acme@orders.galx.ai",
      headers: new Headers({ subject: "ord_c4test99", "message-id": "<dup-id-c4@mail.test>" }),
      raw: new ReadableStream({
        start(c) {
          c.enqueue(new TextEncoder().encode(rawText));
          c.close();
        },
      }),
      rawSize: rawText.length,
    };
  };
  const bgPromises = [];
  const emailCtx = { waitUntil: (p) => bgPromises.push(Promise.resolve(p)) };
  await worker.email(makeMsg(), env, emailCtx);
  await worker.email(makeMsg(), env, emailCtx);
  await Promise.all(bgPromises);
  assert.equal(inboundForwarded.length, 1);
  assert.equal(inboundForwarded[0].auto_replied_at_edge, true);

  // 5. /auth/password & /auth/logout evict portal_sess:<sha256> from KV
  const seedKvForPortalToken = async (tok) => {
    const dig = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(tok));
    const hex = Array.from(new Uint8Array(dig)).map((b) => b.toString(16).padStart(2, "0")).join("");
    const key = `portal_sess:${hex}`;
    kvStore.set(key, JSON.stringify({ user_id: "u1", account_kind: "customer" }));
    return key;
  };
  const pwKey = await seedKvForPortalToken("cusr_pw_rotate_1");
  const pwResp = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/acme/auth/password", {
      method: "POST",
      headers: { "content-type": "application/json", "x-portal-token": "cusr_pw_rotate_1" },
      body: JSON.stringify({ current_password: "a", new_password: "b" }),
    }),
    env,
  );
  assert.equal(pwResp.status, 200);
  assert.equal(kvStore.has(pwKey), false);

  const loKey = await seedKvForPortalToken("cusr_logout_1");
  const loResp = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/acme/auth/logout", {
      method: "POST",
      headers: { "x-portal-token": "cusr_logout_1" },
    }),
    env,
  );
  assert.equal(loResp.status, 200);
  assert.equal(kvStore.has(loKey), false);
});
