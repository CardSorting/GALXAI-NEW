// [LAYER: UI]
import assert from "node:assert/strict";
import crypto from "node:crypto";

async function apiJson(baseUrl, pathname, { method = "GET", bearer = null, body = null, headers = {} } = {}) {
  const reqHeaders = { ...headers };
  if (bearer) reqHeaders.authorization = `Bearer ${bearer}`;
  if (body !== null && !reqHeaders["content-type"]) {
    reqHeaders["content-type"] = "application/json";
  }
  const res = await fetch(`${baseUrl}${pathname}`, {
    method,
    headers: reqHeaders,
    body: body === null ? undefined : typeof body === "string" ? body : JSON.stringify(body),
  });
  const text = await res.text();
  let json = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {
    json = text;
  }
  return { status: res.status, headers: res.headers, text, json };
}

export async function runStage1LandingAndConnection(ctx) {
  const { page, uiUrl, apiUrl } = ctx;
  await page.goto(`${uiUrl}/`, { waitUntil: "domcontentloaded" });
  await page.getByRole("heading", { name: /Publish your CMS app on HEAV3NS-PRESS/i }).waitFor();

  await page.getByRole("link", { name: "Sign Up" }).first().click();
  await page.waitForURL(/\/settings/);

  await page.getByLabel("Connection Mode").selectOption("live");
  await page.getByPlaceholder("http://127.0.0.1:8080").fill(apiUrl);
  await page.getByRole("button", { name: "Test Connection" }).click();

  return 4;
}

export async function runStage2AuthAndRbac(ctx) {
  const { page, apiUrl } = ctx;
  const uniq = `${Date.now()}`;
  const email = `owner.${uniq}@galx.local`;
  const password = "JourneyOwnerPassword!99";

  await page.getByRole("tab", { name: "Create Account" }).click();
  await page.getByPlaceholder("Jane Operator").fill("Journey Owner");
  await page.getByPlaceholder("Acme Inference Lab").fill(`Journey Lab ${uniq}`);
  await page.getByPlaceholder("jane@acme.dev").fill(email);
  await page.getByLabel("Password (8+ chars)").fill(password);
  await page.getByLabel("Plan Tier").selectOption("pro");
  await page.getByRole("button", { name: "Create Workspace Account" }).click();

  await page.waitForFunction(
    () => {
      try {
        const s = JSON.parse(localStorage.getItem("galxai_frontend_settings") || "{}");
        return typeof s.bearerToken === "string" && s.bearerToken.startsWith("gx_tok_");
      } catch {
        return false;
      }
    },
    null,
    { timeout: 10000 }
  );

  const settings = await page.evaluate(() => JSON.parse(localStorage.getItem("galxai_frontend_settings") || "{}"));
  assert.ok(settings.bearerToken?.startsWith("gx_tok_"), "browser session must persist gx_tok_ token");
  assert.ok(settings.tenantId?.startsWith("ten_"), "browser session must persist ten_ tenantId");
  ctx.ownerToken = settings.bearerToken;
  ctx.tenantId = settings.tenantId;
  ctx.ownerEmail = email;
  ctx.ownerPassword = password;

  await page.getByPlaceholder("ci-runner").fill("journey-auditor");
  await page.getByLabel("RBAC Role").selectOption("auditor_readonly");
  await page.getByRole("button", { name: "Mint Scoped Token" }).click();

  const codeEl = page.locator("code", { hasText: /^gx_tok_/ }).first();
  await codeEl.waitFor({ timeout: 10000 });
  const auditorToken = (await codeEl.innerText()).trim();
  assert.ok(auditorToken.startsWith("gx_tok_"), "minted scoped token should display gx_tok_");

  const audRead = await apiJson(apiUrl, "/v1/shards", { bearer: auditorToken });
  assert.equal(audRead.status, 200, "auditor_readonly should read /v1/shards");
  const audDeny = await apiJson(apiUrl, "/v1/shards", {
    method: "POST",
    bearer: auditorToken,
    body: { shard_id: "deny-write", provider: "openai", api_key: "sk-deny" },
  });
  assert.equal(audDeny.status, 403, "auditor_readonly write must return 403");

  const auditRes = await apiJson(apiUrl, "/v1/auth/audit", { bearer: ctx.ownerToken });
  assert.equal(auditRes.status, 200);
  assert.ok(
    Array.isArray(auditRes.json) && auditRes.json.some((e) => e.outcome === "denied"),
    "auth audit log must record denied RBAC probe"
  );

  await page.getByRole("button", { name: "Revoke" }).first().click();
  await page.getByText(/Revoked/).first().waitFor({ timeout: 10000 });
  ctx.revokedToken = auditorToken;

  const afterRevoke = await apiJson(apiUrl, "/v1/shards", { bearer: auditorToken });
  assert.equal(afterRevoke.status, 401, "revoked token must immediately fail with 401");

  const tenantB = await apiJson(apiUrl, "/v1/auth/signup", {
    method: "POST",
    body: {
      email: `tenantb.${uniq}@galx.local`,
      display_name: "Tenant B Isolation",
      password: "TenantBPassword!99",
      workspace_name: "Beta Isolation",
      plan_tier: "standard",
    },
  });
  assert.equal(tenantB.status, 201);
  ctx.tenantBToken = tenantB.json.bearer_token;

  return 10;
}

export async function runStage3ShardsPoolsQuota(ctx) {
  const { page, uiUrl, apiUrl, llmUrl, ownerToken } = ctx;
  await page.goto(`${uiUrl}/shards`, { waitUntil: "domcontentloaded" });
  await page.getByRole("heading", { name: /Shards & Workload Pools/i }).waitFor();

  await page.getByRole("button", { name: "Register Shard" }).click();
  await page.getByLabel("Shard ID").fill("shard-ui-modal");
  await page.getByLabel("Model Evidence ID").fill("gpt-4o");
  await page.getByRole("button", { name: "Save Shard" }).click();
  await page.getByText("shard-ui-modal", { exact: true }).first().waitFor({ timeout: 10000 });

  const shardRes = await apiJson(apiUrl, "/v1/shards", {
    method: "POST",
    bearer: ownerToken,
    body: {
      shard_id: "shard-loopback-live",
      provider: "openai",
      api_key: "sk-loopback-e2e",
      max_concurrency: 6,
      model_evidence: [
        {
          model_id: "gpt-4o",
          capabilities: ["reasoning", "low_latency", "tools_and_code", "streaming", "long_context"],
          verified_at: "2026-01-01T00:00:00Z",
          expires_at: null,
        },
      ],
      provider_config: { endpoint: llmUrl },
    },
  });
  assert.equal(shardRes.status, 201, `loopback shard failed: ${JSON.stringify(shardRes.json)}`);

  const poolRes = await apiJson(apiUrl, "/v1/pools", {
    method: "POST",
    bearer: ownerToken,
    body: {
      pool_id: "pool-journey-live",
      name: "Journey Live Pool",
      required_capabilities: ["reasoning"],
      supported_models: ["gpt-4o"],
      shard_ids: ["shard-loopback-live"],
      policy: "LeastLoaded",
      max_pool_concurrency: 6,
    },
  });
  assert.equal(poolRes.status, 201, `loopback pool failed: ${JSON.stringify(poolRes.json)}`);

  await page.reload({ waitUntil: "domcontentloaded" });
  await page.getByText("shard-loopback-live", { exact: true }).first().waitFor({ timeout: 10000 });
  await page.getByText("Journey Live Pool", { exact: true }).first().waitFor({ timeout: 10000 });

  const quotas = await apiJson(apiUrl, "/v1/quotas", { bearer: ownerToken });
  assert.equal(quotas.status, 200);
  assert.equal(quotas.json.tier, "pro");
  assert.ok(quotas.json.usage?.active_shards >= 2, `expected active_shards >= 2, got ${JSON.stringify(quotas.json)}`);

  return 6;
}

export async function runStage4InferenceCacheCas(ctx) {
  const { page, uiUrl, apiUrl, ownerToken } = ctx;
  await page.goto(`${uiUrl}/studio`, { waitUntil: "domcontentloaded" });
  await page.getByLabel("Model").selectOption("gpt-4o");
  await page.getByLabel("Workload Pool").selectOption("pool-journey-live");
  await page.getByLabel("App prompt").fill(
    "Build a link in bio flagship store for github @heav3ns and website https://heav3ns.dev"
  );
  await page.getByLabel("Submit prompt").click();

  await page.waitForURL(/\/workspace\/.+/, { timeout: 15000 });
  const appId = decodeURIComponent(page.url().split("/workspace/")[1].split("?")[0]);
  assert.ok(appId, "workspace URL must contain appId");
  ctx.appId = appId;

  let completedRun = null;
  let lastRunsJson = null;
  const deadline = Date.now() + 15000;
  while (Date.now() < deadline) {
    const runs = await apiJson(apiUrl, "/v1/runs", { bearer: ownerToken });
    lastRunsJson = runs.json;
    if (runs.status === 200 && Array.isArray(runs.json)) {
      completedRun = runs.json.find((r) =>
        ["succeeded", "delivered"].includes(String(r.status).toLowerCase())
      );
      if (completedRun) break;
    }
    await new Promise((r) => setTimeout(r, 250));
  }
  assert.ok(
    completedRun,
    `live SSE run submitted by Studio must reach Succeeded/Delivered; saw: ${JSON.stringify(lastRunsJson)}`
  );
  ctx.runId = completedRun.run_id;

  const manifest = await apiJson(apiUrl, `/v1/runs/${completedRun.run_id}/manifest`, { bearer: ownerToken });
  assert.equal(manifest.status, 200);
  assert.ok(manifest.json.result_checksum_sha256, "run manifest must contain SHA-256 checksum");

  const usage = await apiJson(apiUrl, "/v1/usage", { bearer: ownerToken });
  assert.equal(usage.status, 200);
  assert.ok(Array.isArray(usage.json) && usage.json.length >= 1, "usage attribution must record run");

  await page.goto(`${uiUrl}/ledger`, { waitUntil: "domcontentloaded" });
  await page.getByLabel("Prompt text to compress").fill("Basically, really deliver the actual federated run right now.");
  await page.getByRole("button", { name: "Compress" }).click();
  await page.getByText(/Saved ~\d+ tokens/).waitFor({ timeout: 10000 });

  await page.getByLabel("CAS blob payload").fill('{"journey":"stage4","cas":"ok"}');
  await page.getByRole("button", { name: "Store Blob" }).click();
  await page.getByText(/CAS blob stored/i).waitFor({ timeout: 10000 });

  return 7;
}

export async function runStage5CmsRtlPublish(ctx) {
  const { page, uiUrl, apiUrl, appId } = ctx;
  ctx.siteSlug = `e2e-flagship-${Date.now()}`;

  await page.goto(`${uiUrl}/workspace/${encodeURIComponent(appId)}?tab=cms`, { waitUntil: "domcontentloaded" });
  await page.getByLabel("Editing page copy language").waitFor({ timeout: 10000 });
  await page.getByLabel("Editing page copy language").selectOption("ar");
  await page.getByRole("button", { name: "Copy Base Text" }).click();
  await page.getByLabel("Page Title (ar)").fill("متجر جالكسي الرسمي");
  await page.getByText("Synced", { exact: true }).waitFor({ timeout: 10000 });

  await page.getByRole("button", { name: /^Publish$/ }).click();
  const dialog = page.getByRole("dialog");
  await dialog.waitFor({ timeout: 10000 });
  await dialog.locator("input").first().fill(ctx.siteSlug);
  await dialog.getByRole("button", { name: /Publish to HEAV3NS-PRESS|Publish HEAV3NS-MICRO Update/ }).click();

  const previewLink = dialog.getByRole("link", { name: "Open Local Preview" });
  await previewLink.waitFor({ timeout: 10000 });
  const previewHref = await previewLink.getAttribute("href");
  assert.ok(
    previewHref?.startsWith(`${apiUrl}/v1/cms/sites/${ctx.siteSlug}/preview`),
    `preview link must point to backend origin, got: ${previewHref}`
  );
  await page.keyboard.press("Escape");

  const enPreview = await apiJson(apiUrl, `/v1/cms/sites/${ctx.siteSlug}/preview`);
  assert.equal(enPreview.status, 200);
  const arPreview = await apiJson(apiUrl, `/v1/cms/sites/${ctx.siteSlug}/preview?lang=ar`);
  assert.equal(arPreview.status, 200);
  assert.ok(arPreview.text.includes('dir="rtl"'), "Arabic preview must set dir=rtl");
  assert.ok(arPreview.text.includes("متجر جالكسي الرسمي"), "Arabic preview must render Arabic title");

  return 6;
}

export async function runStage6FeedsBioQrAnalytics(ctx) {
  const { page, uiUrl, apiUrl, siteSlug, appId } = ctx;
  for (const suffix of ["/feed.json", "/sitemap.xml", "/robots.txt", "/atom.xml", "/rss.xml", "/llms.txt"]) {
    const res = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}${suffix}`);
    assert.equal(res.status, 200, `${suffix} must return 200`);
  }

  const bio = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/bio`);
  assert.equal(bio.status, 200);

  const qr = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/qr.svg`);
  assert.equal(qr.status, 200);
  assert.ok(qr.text.includes("<svg"), "qr.svg must return SVG markup");
  const etag = qr.headers.get("etag");
  assert.ok(etag, "qr.svg must emit ETag header");
  const qr304 = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/qr.svg`, {
    headers: { "if-none-match": etag },
  });
  assert.equal(qr304.status, 304, "qr.svg conditional If-None-Match must return 304");

  const vcard = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/contact.vcf`);
  assert.equal(vcard.status, 200);
  assert.ok(vcard.text.includes("BEGIN:VCARD"), "contact.vcf must contain VCARD");

  const match = bio.text.match(new RegExp(`/v1/cms/sites/${siteSlug}/go/([^"'?\\s]+)`));
  assert.ok(match, "bio HTML must expose /go/:link_id tracking URL");
  const goRes = await fetch(`${apiUrl}/v1/cms/sites/${siteSlug}/go/${match[1]}?via=qr`, {
    redirect: "manual",
  });
  assert.equal(goRes.status, 302, "bio redirect must emit 302 Found");

  await page.goto(`${uiUrl}/analytics/${encodeURIComponent(appId)}`, { waitUntil: "domcontentloaded" });
  await page.getByText(/Visitor Telemetry|Link in Bio/i).first().waitFor({ timeout: 10000 });

  return 12;
}

export async function runStage7MessengerInboxCsat(ctx) {
  const { page, uiUrl, apiUrl, siteSlug, appId } = ctx;
  const visitorMsg = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/chat/messages`, {
    method: "POST",
    body: { sender_name: "Layla Visitor", body: "Do you ship internationally?" },
  });
  assert.equal(visitorMsg.status, 201, `visitor chat failed: ${JSON.stringify(visitorMsg.json)}`);
  const threadId = visitorMsg.json.thread_id || visitorMsg.json.thread?.thread_id;
  const visitorToken = visitorMsg.json.visitor_token;
  assert.ok(threadId && visitorToken, "visitor chat must return thread_id & visitor_token");
  ctx.chatThreadId = threadId;

  await page.goto(`${uiUrl}/inbox/${encodeURIComponent(appId)}`, { waitUntil: "domcontentloaded" });
  await page.getByText("Do you ship internationally?").first().waitFor({ timeout: 10000 });

  await page.getByRole("button", { name: "AI Draft" }).click();
  await page.waitForFunction(
    () => (document.querySelector('textarea[aria-label="Owner reply message"]')?.value || "").length > 0,
    null,
    { timeout: 10000 }
  );

  await page.getByRole("button", { name: "Internal Note" }).click();
  await page.getByLabel("Owner reply message").fill("VIP internal whisper — never show customer");
  await page.getByRole("button", { name: "Save Note" }).click();
  await page.getByText("VIP internal whisper — never show customer").first().waitFor({ timeout: 10000 });

  const visitorView = await apiJson(
    apiUrl,
    `/v1/cms/sites/${siteSlug}/chat/threads/${threadId}?visitor_token=${encodeURIComponent(visitorToken)}`
  );
  assert.equal(visitorView.status, 200);
  const leaked = JSON.stringify(visitorView.json).includes("VIP internal whisper");
  assert.equal(leaked, false, "internal owner note must never leak to visitor view");

  await page.getByRole("button", { name: "Reply", exact: true }).click();
  await page.getByLabel("Owner reply message").fill("Yes, we ship worldwide within 48 hours!");
  await page.getByRole("button", { name: "Send" }).click();
  await page.getByText("Yes, we ship worldwide within 48 hours!").first().waitFor({ timeout: 10000 });

  await page.getByRole("button", { name: "Mark Resolved" }).click();
  await page.getByRole("button", { name: "Reopen Thread" }).waitFor({ timeout: 10000 });

  const csat = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/chat/threads/${threadId}/csat`, {
    method: "POST",
    body: { visitor_token: visitorToken, rating: 5, comment: "Fast helpful answer" },
  });
  assert.equal(csat.status, 200);

  return 9;
}

export async function runStage8AdminAndProductIntegrity(ctx) {
  const { page, uiUrl, apiUrl, siteSlug, appId } = ctx;
  await page.goto(`${uiUrl}/admin/${encodeURIComponent(appId)}`, { waitUntil: "domcontentloaded" });
  await page.getByRole("button", { name: "Owner SSO" }).click();
  await page.getByRole("tab", { name: "Catalog & Inventory" }).waitFor({ timeout: 10000 });
  await page.getByRole("tab", { name: "Catalog & Inventory" }).click();

  await page.getByLabel("Product SKU", { exact: true }).fill("GX-PRO-01");
  await page.getByLabel("Product Title", { exact: true }).fill("Galaxy Pro Unit");
  await page.getByLabel("Canonical URL slug (optional)", { exact: true }).fill("galaxy-pro-v1");
  await page.getByRole("button", { name: "Create Product" }).click();
  await page.getByText("Galaxy Pro Unit").first().waitFor({ timeout: 10000 });

  await page.getByLabel("Promo code", { exact: true }).fill("JOURNEY10");
  await page.getByRole("button", { name: "Add promotion" }).click();
  await page.getByText("JOURNEY10").first().waitFor({ timeout: 10000 });

  const prodRow = page.locator("tr", { hasText: "GX-PRO-01" });
  await prodRow.getByRole("button", { name: "Inspect" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.waitFor({ timeout: 10000 });

  await dialog.getByPlaceholder("product-slug").fill("galaxy-pro-v2");
  await dialog.getByRole("button", { name: "Update Slug" }).click();
  await dialog.getByText("Slug updated to /galaxy-pro-v2").first().waitFor({ timeout: 10000 });

  const slugRes = await fetch(`${apiUrl}/v1/cms/sites/${siteSlug}/product-url/resolve?slug=galaxy-pro-v1`, {
    redirect: "manual",
  });
  assert.equal(slugRes.status, 301, "old slug must resolve via HTTP 301 redirect");
  assert.ok(String(slugRes.headers.get("location") || "").includes("galaxy-pro-v2"));

  await dialog.getByRole("tab", { name: "Offer Simulator" }).click();
  await dialog.getByRole("button", { name: "Evaluate Authoritative Offer" }).click();
  await dialog.getByText("Eligible", { exact: true }).first().waitFor({ timeout: 10000 });
  await page.keyboard.press("Escape");

  await page.getByRole("tab", { name: "Users & RBAC" }).click();
  await page.getByText(/Identity & RBAC Directory/i).waitFor({ timeout: 10000 });

  return 8;
}

export async function runStage9StorefrontCartWebhookReturn(ctx) {
  const { page, context, apiUrl, siteSlug, webhookSecret } = ctx;
  const portalPage = await context.newPage();
  const portalErrors = [];
  portalPage.on("pageerror", (err) => portalErrors.push(err.message));

  let custEmail = "";
  try {
    // Check published SSR preview mobile viewport navigation & zero horizontal overflow
    await portalPage.setViewportSize({ width: 390, height: 844 });
    await portalPage.goto(`${apiUrl}/v1/cms/sites/${siteSlug}/preview`, { waitUntil: "domcontentloaded" });
    await portalPage.locator('nav.nav-commerce a[href*="?view=shop"]').waitFor({ timeout: 10000 });
    await portalPage.locator('nav.nav-commerce a[href*="?view=track"]').waitFor({ timeout: 10000 });
    const mobilePreviewOverflow = await portalPage.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    assert.ok(mobilePreviewOverflow <= 1, `mobile preview horizontal overflow: ${mobilePreviewOverflow}px`);
    await portalPage.setViewportSize({ width: 1280, height: 860 });

    await portalPage.goto(`${apiUrl}/v1/cms/sites/${siteSlug}/portal`, { waitUntil: "domcontentloaded" });
    await portalPage.locator("#guest-catalog-list .card", { hasText: "Galaxy Pro Unit" }).getByRole("button", { name: "+ Cart" }).click();
    await portalPage.locator("#cart-items").waitFor({ timeout: 10000 });

    custEmail = `shopper.${Date.now()}@galx.local`;
    await portalPage.getByRole("tab", { name: "Customer Sign Up" }).click();
    await portalPage.locator("#auth-name").fill("Sam Shopper");
    await portalPage.locator("#auth-email").fill(custEmail);
    await portalPage.locator("#auth-pass").fill("ShopperPass!99");
    await portalPage.getByRole("button", { name: "Create Account" }).click();
    await portalPage.getByRole("tab", { name: "My Account & Shop" }).waitFor({ timeout: 10000 });

    await portalPage.locator("#cart-items").getByText("Galaxy Pro Unit").waitFor({ timeout: 10000 }).catch(async (err) => {
      const rootTxt = await portalPage.locator("#app-root").innerText().catch(() => "");
      throw new Error(`${err.message}\n--- PORTAL #app-root ---\n${rootTxt.slice(0, 1200)}`);
    });
    await portalPage.locator("#checkout-shipping-method").selectOption("express");
    await portalPage.locator("#checkout-line1").fill("100 Zenith Way");
    await portalPage.locator("#checkout-city").fill("Austin");
    await portalPage.locator("#checkout-postal").fill("78701");
    await portalPage.locator("#cart-promo").fill("JOURNEY10");
    await portalPage.locator("#btn-apply-promo").click();
    await portalPage.locator("#cart-promo-note").getByText(/Promo JOURNEY10 applied/i).waitFor({ timeout: 10000 });

    await portalPage.locator("#btn-checkout-cart").click();
    const okBanner = portalPage.locator('.ok[role="status"]', { hasText: /Order ord_/ });
    await okBanner.waitFor({ timeout: 10000 }).catch(async (err) => {
      const rootTxt = await portalPage.locator("#app-root").innerText().catch(() => "");
      throw new Error(`${err.message}\n--- PORTAL CHECKOUT #app-root ---\n${rootTxt.slice(0, 1200)}`);
    });
    const okText = await okBanner.innerText();
    const orderMatch = okText.match(/(ord_[a-zA-Z0-9]+)/);
    assert.ok(orderMatch, `expected order ID in banner: ${okText}`);
    const orderId = orderMatch[1];
    ctx.orderId = orderId;
    ctx.custEmail = custEmail;
    await portalPage.locator("#order-status-panel").getByText("Order Placed").waitFor({ timeout: 10000 });
    assert.equal(portalErrors.length, 0, `SSR portal page errors: ${portalErrors.join("; ")}`);

    const sso = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/auth/owner-sso`, {
      method: "POST",
      bearer: ctx.ownerToken,
    });
    assert.equal(sso.status, 200, `owner-sso failed: ${JSON.stringify(sso.json)}`);
    ctx.staffPortalToken = sso.json.token;

    const overview = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/ops/overview`, {
      bearer: ctx.ownerToken,
      headers: { "x-portal-token": ctx.staffPortalToken },
    });
    assert.equal(overview.status, 200, `ops overview failed: ${JSON.stringify(overview.json)}`);
    const order = overview.json.orders.find((o) => o.order_id === orderId);
    assert.ok(order, "checked-out order must exist in overview");

    const badWebhook = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/ops/payments/webhook`, {
      method: "POST",
      body: {
        event_id: `evt_bad_${Date.now()}`,
        order_id: orderId,
        provider_ref: "pi_unsigned",
        outcome: "captured",
      },
    });
    assert.equal(badWebhook.status, 401, "unsigned webhook must be rejected when signature required");

    const whBody = JSON.stringify({
      event_id: `evt_ok_${Date.now()}`,
      order_id: orderId,
      provider_ref: "pi_journey_captured",
      outcome: "captured",
      amount_cents: order.total_cents,
      currency: "USD",
    });
    const ts = Math.floor(Date.now() / 1000);
    const sig = crypto.createHmac("sha256", webhookSecret).update(`${ts}.${whBody}`).digest("hex");
    const goodWebhook = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/ops/payments/webhook`, {
      method: "POST",
      body: whBody,
      headers: { "stripe-signature": `t=${ts},v1=${sig}` },
    });
    assert.equal(goodWebhook.status, 200, `signed webhook failed: ${JSON.stringify(goodWebhook.json)}`);
    assert.equal(goodWebhook.json.payment_status, "captured");
  } finally {
    await portalPage.close();
  }

  await page.reload({ waitUntil: "domcontentloaded" });
  await page.getByRole("tab", { name: "Orders & Fulfillment" }).waitFor({ timeout: 10000 });
  await page.getByRole("tab", { name: "Orders & Fulfillment" }).click();
  const orderRow = page.locator("tr", { hasText: ctx.orderId.slice(0, 12) });
  await orderRow.getByRole("button", { name: "Ship & Fulfill" }).waitFor({ timeout: 10000 });
  await orderRow.getByRole("button", { name: "Ship & Fulfill" }).click();
  await orderRow.getByText(/FedEx Priority: TRK-/).waitFor({ timeout: 10000 });

  await orderRow.getByRole("button", { name: "Inspect & Track" }).click();
  const orderDlg = page.getByRole("dialog");
  await orderDlg.waitFor({ timeout: 10000 });
  await orderDlg.getByLabel("Carrier scan status").selectOption("out_for_delivery");
  await orderDlg.getByLabel("Carrier scan detail").fill("Courier arrived at Austin hub");
  await orderDlg.getByRole("button", { name: "Post Tracking Update" }).click();
  await orderDlg.getByText(/Courier arrived at Austin hub/).first().waitFor({ timeout: 10000 });
  await orderDlg.getByRole("button", { name: "Send Status Email" }).click();
  await orderDlg.getByText(custEmail).first().waitFor({ timeout: 10000 });
  await page.keyboard.press("Escape");
  await orderDlg.waitFor({ state: "detached", timeout: 10000 });

  // Verify customer Order Lookup (?view=track), Magic Tracking Link & 1-click Buy Again at mobile viewport (390x844)
  const trackPage = await context.newPage();
  const trackErrors = [];
  trackPage.on("pageerror", (err) => trackErrors.push(err.message));
  try {
    await trackPage.setViewportSize({ width: 390, height: 844 });
    await trackPage.goto(`${apiUrl}/v1/cms/sites/${siteSlug}/portal?view=track`, { waitUntil: "domcontentloaded" });
    await trackPage.locator("#track-order-id").fill(ctx.orderId);
    await trackPage.locator("#btn-email-track-link").click();
    await trackPage.locator('[role="status"]').waitFor({ timeout: 10000 });
    await trackPage.locator("#track-order-email").fill(custEmail);
    await trackPage.locator("#btn-track-order").click();
    await trackPage.locator("#order-status-panel").getByText(/Courier arrived at Austin hub/).first().waitFor({ timeout: 10000 });
    const mobileTrackOverflow = await trackPage.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    assert.ok(mobileTrackOverflow <= 1, `mobile order tracking overflow: ${mobileTrackOverflow}px`);
    await trackPage.locator("#order-status-panel").getByRole("button", { name: "Buy Again" }).click();
    await trackPage.locator("#cart-items").getByText("Galaxy Pro Unit").waitFor({ timeout: 10000 });
    assert.equal(trackErrors.length, 0, `track page errors: ${trackErrors.join("; ")}`);
  } finally {
    await trackPage.close();
  }

  await page.getByRole("tab", { name: /Returns & Refunds/ }).click();
  await page.getByRole("button", { name: "Submit Return Request" }).waitFor({ timeout: 10000 });
  await page.getByRole("button", { name: "Submit Return Request" }).click();
  await page.getByRole("button", { name: "Approve + Refund" }).first().waitFor({ timeout: 10000 });
  await page.getByRole("button", { name: "Approve + Refund" }).first().click();
  await page.getByRole("button", { name: "Confirm Refund?" }).first().click();
  await page.getByText("Return approved & refunded").first().waitFor({ timeout: 10000 });

  const bApps = await apiJson(apiUrl, "/v1/cms/apps", { bearer: ctx.tenantBToken });
  assert.equal(bApps.status, 200);
  assert.equal(bApps.json.length, 0, "Tenant B must see zero Tenant A CMS apps");

  return 11;
}

export async function runStage10ColdRestartDurability(ctx) {
  const { apiUrl, appId, siteSlug, ownerEmail, ownerPassword, ownerToken, revokedToken, tenantBToken } = ctx;

  const login = await apiJson(apiUrl, "/v1/auth/login", {
    method: "POST",
    body: { email: ownerEmail, password: ownerPassword },
  });
  assert.equal(login.status, 200, "owner login must succeed after cold restart");

  const me = await apiJson(apiUrl, "/v1/auth/me", { bearer: ownerToken });
  assert.equal(me.status, 200, "owner bearer token must survive cold restart");

  const revoked = await apiJson(apiUrl, "/v1/shards", { bearer: revokedToken });
  assert.equal(revoked.status, 401, "revoked token must remain 401 after cold restart");

  const preview = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/preview`);
  assert.equal(preview.status, 200, "published site preview must survive cold restart");

  const threads = await apiJson(apiUrl, `/v1/cms/apps/${appId}/chat/threads`, { bearer: ownerToken });
  assert.equal(threads.status, 200);
  const thr = threads.json.find((t) => t.thread_id === ctx.chatThreadId);
  assert.ok(thr && thr.csat_rating === 5, "resolved chat CSAT=5 thread must survive cold restart");

  const overview = await apiJson(apiUrl, `/v1/cms/sites/${siteSlug}/ops/overview`, {
    bearer: ownerToken,
    headers: { "x-portal-token": ctx.staffPortalToken },
  });
  assert.equal(overview.status, 200);
  assert.ok(overview.json.orders.some((o) => o.order_id === ctx.orderId), "order must survive cold restart");
  assert.ok(overview.json.shipments.length >= 1, "shipment must survive cold restart");

  const bShards = await apiJson(apiUrl, "/v1/shards", { bearer: tenantBToken });
  assert.equal(bShards.status, 200);
  assert.equal(bShards.json.length, 0, "Tenant B isolation must persist after cold restart");

  return 8;
}
