// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";
import {
  generateAppFromPrompt,
  transpileTsxToJs,
} from "../src/lib/app-builder.ts";
import {
  fetchOrderEmails,
  fetchOrderTracking,
  recordShipmentScanEvent,
  reorderOrderIntoCart,
  requestOrderTrackingLink,
  resendOrderStatusEmail,
  syncCartWithServer,
} from "../src/lib/admin-order-ops.ts";

test("Generated CMS bundle supports Shop, Cart, Checkout, Order Status, Track, and Recent Orders routes cleanly", () => {
  const bundle = generateAppFromPrompt("Create a hardware storefront CMS", "build");
  const appTsx = bundle.files.find((f) => f.path === "src/App.tsx");
  assert.ok(appTsx, "Expected generated src/App.tsx");

  for (const token of [
    'activeSlug === "shop"',
    'activeSlug === "cart"',
    'activeSlug === "checkout"',
    'activeSlug === "orders"',
    'activeSlug === "track"',
    'activeSlug.startsWith("orders/")',
    "fetchClientOrderTracking",
    "reorderClientOrder",
    "rememberRecentOrder",
    "saveLocalCartBackup",
    "syncLocalCartBackupIfEmpty",
    "requestClientOrderMagicLink",
    "Email Tracking Link",
    "/ops/cart/sync",
    "Shopping Cart Drawer",
    "ORDER STATUS &amp; LIVE TRACKING",
    "Track Your Order",
    "Recent Orders",
    "shipping_cents:",
    "payment_method:",
  ]) {
    assert.ok(
      appTsx.content.includes(token),
      `Expected generated src/App.tsx to include '${token}'`,
    );
  }

  const compiledJs = transpileTsxToJs(appTsx.content);
  assert.doesNotThrow(
    () => new vm.Script(compiledJs),
    "Generated commerce SPA TSX must transpile into valid ES module/script JS",
  );
});

test("admin-order-ops encodes order tracking, 1-click reorder, and carrier scan endpoints accurately", async () => {
  const calls: { url: string; method: string; headers: Record<string, string>; body: unknown }[] =
    [];
  const origFetch = globalThis.fetch;
  globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const hdrs = (init?.headers ?? {}) as Record<string, string>;
    calls.push({
      url: String(input),
      method: String(init?.method ?? "GET"),
      headers: hdrs,
      body: init?.body ? JSON.parse(String(init.body)) : undefined,
    });
    if (String(input).includes("/tracking")) {
      return new Response(
        JSON.stringify({
          order_id: "ord_123",
          status: "fulfilled",
          fulfillment_status: "fulfilled",
          payment_status: "captured",
          refunded_cents: 0,
          items: [],
          subtotal_cents: 5000,
          discount_cents: 0,
          shipping_cents: 0,
          tax_cents: 0,
          total_cents: 5000,
          steps: [],
          shipments: [],
          returns_count: 0,
          can_reorder: true,
          can_request_return: true,
          viewer_scope: "guest_verified",
          created_at: new Date().toISOString(),
          updated_at: new Date().toISOString(),
        }),
        { status: 200, headers: { "content-type": "application/json" } },
      );
    }
    return new Response(
      JSON.stringify({ shipment_id: "shp_1", cart_id: "cart_1", items: [] }),
      { status: 200, headers: { "content-type": "application/json" } },
    );
  }) as typeof fetch;

  try {
    const statusView = await fetchOrderTracking("http://127.0.0.1:8080", "demo-shop", "ord_123", {
      email: "buyer@example.com",
      orderToken: "otk_abc",
    });
    assert.equal(statusView.order_id, "ord_123");
    assert.equal(
      calls[0]?.url,
      "http://127.0.0.1:8080/v1/cms/sites/demo-shop/ops/orders/ord_123/tracking?email=buyer%40example.com&order_token=otk_abc",
    );

    await reorderOrderIntoCart("http://127.0.0.1:8080", "demo-shop", "ord_123", {
      cartToken: "guest_cart_1234567890",
      orderToken: "otk_abc",
    });
    assert.equal(calls[1]?.method, "POST");
    assert.equal(calls[1]?.headers["x-cart-token"], "guest_cart_1234567890");
    assert.deepEqual(calls[1]?.body, { order_token: "otk_abc" });

    await recordShipmentScanEvent(
      "http://127.0.0.1:8080",
      "demo-shop",
      "cadm_staff",
      "shp_99",
      {
        event_id: "shpev_test_1",
        status: "delivered",
        detail: "Front door signed",
        source: "studio_admin",
      },
      "tok_owner",
    );
    assert.equal(
      calls[2]?.url,
      "http://127.0.0.1:8080/v1/cms/sites/demo-shop/ops/shipments/shp_99/events",
    );
    assert.equal(calls[2]?.headers["x-portal-token"], "cadm_staff");
    assert.equal(calls[2]?.headers.authorization, "Bearer tok_owner");
    assert.deepEqual(calls[2]?.body, {
      event_id: "shpev_test_1",
      status: "delivered",
      detail: "Front door signed",
      source: "studio_admin",
    });

    await requestOrderTrackingLink("http://127.0.0.1:8080", "demo-shop", "ord_123");
    assert.equal(calls[3]?.method, "POST");
    assert.equal(
      calls[3]?.url,
      "http://127.0.0.1:8080/v1/cms/sites/demo-shop/ops/orders/ord_123/request-link",
    );

    await syncCartWithServer(
      "http://127.0.0.1:8080",
      "demo-shop",
      [{ product_id: "prod_1", quantity: 2 }],
      { cartToken: "guest_cart_1234567890", promoCode: "SAVE10", mergeMode: "if_empty" },
    );
    assert.equal(calls[4]?.method, "POST");
    assert.equal(calls[4]?.url, "http://127.0.0.1:8080/v1/cms/sites/demo-shop/ops/cart/sync");
    assert.deepEqual(calls[4]?.body, {
      items: [{ product_id: "prod_1", quantity: 2 }],
      promo_code: "SAVE10",
      merge_mode: "if_empty",
    });

    await resendOrderStatusEmail(
      "http://127.0.0.1:8080",
      "demo-shop",
      "cadm_staff",
      "ord_123",
      "tok_owner",
    );
    assert.equal(calls[5]?.method, "POST");
    assert.equal(
      calls[5]?.url,
      "http://127.0.0.1:8080/v1/cms/sites/demo-shop/ops/orders/ord_123/resend-email",
    );

    await fetchOrderEmails("http://127.0.0.1:8080", "demo-shop", "cadm_staff", {
      orderId: "ord_123",
      tenantBearer: "tok_owner",
    });
    assert.equal(calls[6]?.method, "GET");
    assert.equal(
      calls[6]?.url,
      "http://127.0.0.1:8080/v1/cms/sites/demo-shop/ops/emails?order_id=ord_123",
    );
  } finally {
    globalThis.fetch = origFetch;
  }
});
