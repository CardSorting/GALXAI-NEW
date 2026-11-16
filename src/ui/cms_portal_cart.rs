// [LAYER: UI]
//! Interactive Storefront Catalog, Variant Selection, Cart Management, Promo Validation,
//! and Guest/Authenticated Checkout JavaScript fragment for SSR `/portal`.

pub(crate) const PORTAL_CART_SCRIPT: &str = r##"
  var CART_TOK_KEY = "galxai_site_cart_tok_" + SLUG;
  var guestCartTok = "";
  try { guestCartTok = localStorage.getItem(CART_TOK_KEY) || ""; } catch (_) {}
  if (!guestCartTok || guestCartTok.length < 12) {
    guestCartTok = "guest_" + ((typeof crypto !== "undefined" && crypto.randomUUID)
      ? crypto.randomUUID().replace(/-/g, "")
      : (Date.now().toString(36) + Math.random().toString(36).slice(2) + "000000000000"));
    try { localStorage.setItem(CART_TOK_KEY, guestCartTok); } catch (_) {}
  }

  state.publicProducts = state.publicProducts || [];
  state.cart = state.cart || null;
  state.promoCode = state.promoCode || "";
  state.promoDiscountCents = state.promoDiscountCents || 0;
  state.promoNote = state.promoNote || "";
  state.guestEmail = state.guestEmail || "";
  state.selectedVariants = state.selectedVariants || {};

  function cartHeaders() {
    var h = { "x-cart-token": guestCartTok };
    if (state.token) h["authorization"] = "Bearer " + state.token;
    return h;
  }

  async function refreshCartOnly() {
    try {
      state.cart = await api("/ops/cart", { headers: cartHeaders() });
    } catch (_) {}
  }

  async function loadPublicShop() {
    try {
      var [prods, cart] = await Promise.all([
        api("/ops/catalog"),
        api("/ops/cart", { headers: cartHeaders() }).catch(function() { return null; })
      ]);
      if (Array.isArray(prods)) state.publicProducts = prods;
      if (cart) state.cart = cart;
    } catch (_) {}
    render();
  }

  async function cartAddItem(productId, variantId, qty) {
    state.err = ""; state.msg = ""; state.promoErr = "";
    try {
      state.cart = await api("/ops/cart/items", {
        method: "POST",
        headers: cartHeaders(),
        body: { product_id: productId, variant_id: variantId || null, quantity: qty || 1 }
      });
      if (state.promoCode) await revalidatePromoSilent();
      state.msg = "Added item to cart.";
      render();
    } catch (e) { state.err = e.message; render(); }
  }

  async function cartUpdateQty(productId, variantId, nextQty) {
    state.err = ""; state.msg = "";
    try {
      if (nextQty <= 0) {
        return await cartRemoveItem(productId, variantId);
      }
      state.cart = await api("/ops/cart/items/" + encodeURIComponent(productId), {
        method: "PATCH",
        headers: cartHeaders(),
        body: { variant_id: variantId || null, quantity: nextQty }
      });
      if (state.promoCode) await revalidatePromoSilent();
      state.msg = "Cart quantity updated.";
      render();
    } catch (e) { state.err = e.message; render(); }
  }

  async function cartRemoveItem(productId, variantId) {
    state.err = ""; state.msg = "";
    try {
      var q = variantId ? ("?variant_id=" + encodeURIComponent(variantId)) : "";
      state.cart = await api("/ops/cart/items/" + encodeURIComponent(productId) + q, {
        method: "DELETE",
        headers: cartHeaders()
      });
      if (state.promoCode) await revalidatePromoSilent();
      state.msg = "Item removed from cart.";
      render();
    } catch (e) { state.err = e.message; render(); }
  }

  async function revalidatePromoSilent() {
    if (!state.promoCode || !state.cart || !state.cart.subtotal_cents) {
      state.promoDiscountCents = 0; state.promoNote = ""; return;
    }
    try {
      var res = await api("/ops/promotions/validate", {
        method: "POST",
        body: { code: state.promoCode, subtotal_cents: state.cart.subtotal_cents }
      });
      if (res && res.valid) {
        state.promoDiscountCents = res.discount_cents || 0;
        state.promoNote = "Promo " + res.code + " applied (-" + usd(state.promoDiscountCents) + ")";
      } else {
        state.promoDiscountCents = 0; state.promoNote = "";
      }
    } catch (e) {
      state.promoDiscountCents = 0; state.promoNote = "";
      state.err = e.message;
    }
  }

  async function cartApplyPromo(code) {
    state.err = ""; state.msg = ""; state.promoNote = ""; state.promoDiscountCents = 0;
    var trimmed = String(code || "").trim();
    state.promoCode = trimmed;
    if (!trimmed) { render(); return; }
    var sub = (state.cart && typeof state.cart.subtotal_cents === "number")
      ? state.cart.subtotal_cents
      : (state.cart && state.cart.items ? state.cart.items.reduce(function(a, i) { return a + i.unit_price_cents * i.quantity; }, 0) : 0);
    try {
      var res = await api("/ops/promotions/validate", {
        method: "POST",
        body: { code: trimmed, subtotal_cents: sub }
      });
      if (res && res.valid) {
        state.promoDiscountCents = res.discount_cents || 0;
        state.promoErr = "";
        state.promoNote = "Promo " + res.code + " applied: -" + usd(state.promoDiscountCents);
        state.msg = state.promoNote;
        render();
      } else {
        state.promoDiscountCents = 0;
        state.promoNote = "";
        state.promoErr = (res && res.reason) || "Invalid or inapplicable promo code.";
        state.err = state.promoErr;
        render();
      }
    } catch (e) {
      state.promoDiscountCents = 0;
      state.promoNote = "";
      state.promoErr = e.message;
      state.err = e.message;
      render();
    }
  }

  async function cartCheckout() {
    state.err = ""; state.msg = "";
    try {
      var payload = {
        promo_code: state.promoCode ? state.promoCode : null,
        guest_email: (!state.token && state.guestEmail) ? state.guestEmail : null,
        idempotency_key: "chk_" + Date.now().toString(36) + "_" + Math.random().toString(36).slice(2, 8)
      };
      var ord = await api("/ops/cart/checkout", {
        method: "POST",
        headers: cartHeaders(),
        body: payload
      });
      state.cart = { items: [], subtotal_cents: 0, item_count: 0, estimated_tax_cents: 0, estimated_total_cents: 0 };
      state.promoCode = ""; state.promoDiscountCents = 0; state.promoNote = "";
      state.msg = "Order " + ord.order_id + " confirmed — Total " + usd(ord.total_cents) + " (" + ord.status + ").";
      if (state.token) { await loadSnapshot(); } else { await loadPublicShop(); }
    } catch (e) { state.err = e.message; render(); }
  }

  function renderCartCard() {
    var c = state.cart || { items: [], subtotal_cents: 0, item_count: 0 };
    var items = c.items || [];
    var sub = typeof c.subtotal_cents === "number"
      ? c.subtotal_cents
      : items.reduce(function(acc, i) { return acc + i.unit_price_cents * i.quantity; }, 0);
    var disc = Math.min(sub, state.promoDiscountCents || 0);
    var netSub = Math.max(0, sub - disc);
    var promoInput = el("input", {
      id: "cart-promo",
      type: "text",
      placeholder: "Promo code",
      "aria-label": "Promo code",
      value: state.promoCode || "",
      onInput: function(e) { state.promoCode = e.target.value; }
    });
    var children = [
      el("div", { className: "row" }, [
        el("h3", { style: "margin:0;", text: "Shopping Cart (" + (c.item_count || items.reduce(function(a, i) { return a + i.quantity; }, 0)) + ")" }),
        el("strong", { text: "Subtotal: " + usd(sub) })
      ])
    ];
    if (items.length === 0) {
      children.push(el("p", { id: "cart-empty", className: "muted", text: "Your shopping cart is empty. Add products below to check out." }));
    } else {
      var tbl = makeTable(["Item", "Price", "Quantity", "Line Total", "Remove"], items.map(function(item) {
        var qtyInput = el("input", {
          type: "number",
          min: "1",
          max: "999",
          style: "width:64px;",
          "aria-label": "Quantity for " + item.title,
          value: String(item.quantity),
          onChange: function(e) {
            var parsed = parseInt(e.target.value, 10);
            if (!isNaN(parsed)) void cartUpdateQty(item.product_id, item.variant_id, parsed);
          }
        });
        var stepper = el("div", { className: "row" }, [
          el("button", { type: "button", className: "btn ghost", "aria-label": "Decrease quantity for " + item.title, text: "-", onClick: function() { void cartUpdateQty(item.product_id, item.variant_id, item.quantity - 1); } }),
          qtyInput,
          el("button", { type: "button", className: "btn ghost", "aria-label": "Increase quantity for " + item.title, text: "+", onClick: function() { void cartUpdateQty(item.product_id, item.variant_id, item.quantity + 1); } })
        ]);
        var rmBtn = el("button", {
          type: "button",
          className: "btn ghost",
          "aria-label": "Remove " + item.title,
          text: "Remove",
          onClick: function() { void cartRemoveItem(item.product_id, item.variant_id); }
        });
        return [
          item.title + " (" + item.sku + (item.variant_id ? " · " + item.variant_id : "") + ")",
          usd(item.unit_price_cents),
          stepper,
          usd(item.unit_price_cents * item.quantity),
          rmBtn
        ];
      }));
      tbl.id = "cart-items";
      children.push(tbl);
      var promoRow = [
        promoInput,
        el("button", { id: "btn-apply-promo", type: "button", className: "btn ghost", text: "Apply Promo", onClick: function() { void cartApplyPromo(promoInput.value); } })
      ];
      if (!state.token) {
        var guestIn = el("input", {
          id: "cart-guest-email",
          type: "email",
          placeholder: "Guest receipt email (optional)",
          "aria-label": "Guest receipt email",
          value: state.guestEmail || "",
          onInput: function(e) { state.guestEmail = e.target.value; }
        });
        promoRow.push(guestIn);
      }
      promoRow.push(el("button", { id: "btn-checkout-cart", type: "button", className: "btn", text: "Checkout Cart", onClick: function() { void cartCheckout(); } }));
      children.push(el("div", { className: "row", style: "margin-top:10px;" }, promoRow));
      var summaryParts = ["Subtotal " + usd(sub)];
      if (disc > 0) summaryParts.push("Promo Discount -" + usd(disc));
      summaryParts.push("Net Before Tax " + usd(netSub));
      children.push(el("div", { className: "muted", style: "margin-top:8px;", text: summaryParts.join(" · ") }));
      if (state.promoNote) children.push(el("div", { id: "cart-promo-note", className: "ok", text: state.promoNote }));
      if (state.promoErr) children.push(el("div", { id: "cart-promo-note", className: "err", role: "alert", text: state.promoErr }));
    }
    return el("div", { id: "cart-section", className: "card" }, children);
  }
"##;
