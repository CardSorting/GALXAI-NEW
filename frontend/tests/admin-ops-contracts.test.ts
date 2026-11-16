// [LAYER: UI]
import assert from "node:assert/strict";
import http from "node:http";
import test from "node:test";
import {
  changeProductSlug,
  createPromotion,
  formatCents,
  getAdminProductDetail,
  getCatalogQuality,
  portalFetch,
  reconcileProductProjections,
  resolveProductOffer,
  retireProduct,
  rollbackProduct,
  updateProductDraft,
} from "../src/lib/admin-ops-client.ts";

test("formatCents formats integer cents with currency precision", () => {
  assert.equal(formatCents(0), "$0.00");
  assert.equal(formatCents(4900), "$49.00");
  assert.equal(formatCents(1250), "$12.50");
});

test("admin-ops-client enforces Commission 17/18 promotion and product integrity request contracts", async () => {
  const captured: { method: string; url: string; auth?: string; body: unknown }[] = [];

  const server = http.createServer((req, res) => {
    const chunks: Buffer[] = [];
    req.on("data", (c) => chunks.push(Buffer.from(c)));
    req.on("end", () => {
      const raw = Buffer.concat(chunks).toString("utf8");
      const parsed = raw ? JSON.parse(raw) : null;
      captured.push({
        method: req.method ?? "GET",
        url: req.url ?? "",
        auth: req.headers.authorization,
        body: parsed,
      });

      res.setHeader("Content-Type", "application/json");
      if (req.url?.includes("/ops/promotions")) {
        res.end(
          JSON.stringify({
            promo_id: "prm_1",
            code: "SAVE15",
            kind: "percent_bps",
            value: 1500,
            min_order_cents: 1000,
            used_count: 0,
            active: true,
          }),
        );
        return;
      }
      if (req.url?.includes("/ops/offers/resolve")) {
        res.end(
          JSON.stringify({
            offer_key: "default:US:USD:v2:1:SAVE15",
            product_id: "prod_1",
            variant_sku: "ZEN-001",
            storefront_id: "default",
            market: "US",
            currency: "USD",
            unit_price_cents: 4165,
            price_basis: "promotion",
            promo_discount_cents: 735,
            available_qty: 5,
            eligible: true,
            product_version: 2,
          }),
        );
        return;
      }
      if (req.url?.includes("/ops/projections/reconcile")) {
        res.end(
          JSON.stringify({
            missing_in_projection: [],
            stale_in_projection: [],
            unpublished_leaks: [],
            repaired_count: 0,
          }),
        );
        return;
      }
      if (req.url?.includes("/ops/products/quality")) {
        res.end(
          JSON.stringify({
            findings: [],
            events_count: 3,
            projections: { source_version: 7, dirty: false, search_index: [] },
          }),
        );
        return;
      }
      res.end(
        JSON.stringify({
          product_id: "prod_1",
          sku: "ZEN-001",
          title: "Zenith Parka",
          slug: "zenith-parka-v2",
          price_cents: 4900,
          publish_state: "published",
          version: 2,
          draft_version: 2,
          published_version: 1,
        }),
      );
    });
  });

  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const addr = server.address();
  assert.ok(addr && typeof addr === "object");
  const baseUrl = `http://127.0.0.1:${addr.port}`;

  try {
    const promo = await createPromotion(baseUrl, "site_demo", "ptok_1", {
      code: "SAVE15",
      kind: "percent_bps",
      value: 1500,
      min_order_cents: 1000,
    });
    assert.equal(promo.kind, "percent_bps");
    assert.equal(promo.value, 1500);
    assert.equal(promo.used_count, 0);

    await getAdminProductDetail(baseUrl, "site_demo", "ptok_1", "prod_1");
    await updateProductDraft(baseUrl, "site_demo", "ptok_1", {
      product_id: "prod_1",
      expected_version: 1,
      price_cents: 4900,
      content: { title: "Zenith Parka Draft" },
    });
    await changeProductSlug(baseUrl, "site_demo", "ptok_1", "prod_1", {
      new_slug: "zenith-parka-v2",
      expected_version: 2,
    });
    await rollbackProduct(baseUrl, "site_demo", "ptok_1", "prod_1", 1);
    await retireProduct(baseUrl, "site_demo", "ptok_1", "prod_1", "End of season");

    const offer = await resolveProductOffer(baseUrl, "site_demo", {
      product_id: "prod_1",
      storefront_id: "default",
      market: "US",
      quantity: 1,
      promo_code: "SAVE15",
    });
    assert.equal(offer.eligible, true);
    assert.equal(offer.promo_discount_cents, 735);

    const reconcile = await reconcileProductProjections(baseUrl, "site_demo", "ptok_1");
    assert.equal(reconcile.repaired_count, 0);

    const quality = await getCatalogQuality(baseUrl, "site_demo", "ptok_1");
    assert.equal(quality.projections.source_version, 7);

    assert.equal(captured[0].auth, "Bearer ptok_1");
    assert.deepEqual(captured[0].body, {
      code: "SAVE15",
      kind: "percent_bps",
      value: 1500,
      min_order_cents: 1000,
    });
    assert.equal(captured[2].url, "/v1/cms/sites/site_demo/ops/products/draft");
    assert.deepEqual(captured[3].body, {
      new_slug: "zenith-parka-v2",
      expected_version: 2,
    });
    assert.deepEqual(captured[4].body, { target_version: 1 });
    assert.deepEqual(captured[5].body, { reason: "End of season" });
  } finally {
    server.close();
  }
});

test("portalFetch forwards both x-portal-token and tenantBearer for draft app_id and RBAC requests", async () => {
  const seenHeaders: http.IncomingHttpHeaders[] = [];
  const server = http.createServer((req, res) => {
    seenHeaders.push(req.headers);
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ ok: true }));
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const addr = server.address();
  assert.ok(addr && typeof addr === "object");
  const baseUrl = `http://127.0.0.1:${addr.port}`;
  try {
    await portalFetch(baseUrl, "cms_draft_app_1", "/auth/me", {
      portalToken: "cadm_session_tok",
      tenantBearer: "tok_tenant_a_secret",
    });
    assert.equal(seenHeaders[0]?.["x-portal-token"], "cadm_session_tok");
    assert.equal(seenHeaders[0]?.authorization, "Bearer tok_tenant_a_secret");
  } finally {
    server.close();
  }
});
