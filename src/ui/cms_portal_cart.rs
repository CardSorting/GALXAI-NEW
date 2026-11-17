// [LAYER: UI]
//! Interactive Storefront Catalog, Variant Selection, Cart Management, Promo Validation,
//! and Structured Guest/Authenticated Checkout JavaScript fragment for SSR `/portal`.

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
  state.catalogSearch = state.catalogSearch || "";
  state.shippingMethod = state.shippingMethod || "standard";
  state.paymentMethod = state.paymentMethod || "card";
  state.shippingAddress = state.shippingAddress || { label: "Primary", line1: "", city: "", postal_code: "", country: "US" };
  state.isCheckingOut = false;

  function cartHeaders() {
    var h = { "x-cart-token": guestCartTok };
    if (state.token) h["authorization"] = "Bearer " + state.token;
    return h;
  }

  function cartItemCount() {
    var c = state.cart;
    if (!c) return 0;
    if (typeof c.item_count === "number") return c.item_count;
    return (c.items || []).reduce(function(a, i) { return a + (i.quantity || 0); }, 0);
  }

  function currentShippingCents() {
    if (cartItemCount() === 0) return 0;
    return state.shippingMethod === "express" ? 1200 : 0;
  }

  var CART_BACKUP_KEY = "galxai_cart_backup_" + SLUG;
  var cartSyncAttempted = false;
  function readCartBackup() {
    try {
      var raw = localStorage.getItem(CART_BACKUP_KEY);
      if (!raw) return null;
      var parsed = JSON.parse(raw);
      return parsed && Array.isArray(parsed.items) ? parsed : null;
    } catch (_) { return null; }
  }
  function syncCartBackupFromState() {
    try {
      var items = (state.cart && Array.isArray(state.cart.items)) ? state.cart.items : [];
      if (items.length === 0) {
        localStorage.removeItem(CART_BACKUP_KEY);
        return;
      }
      var compact = items.map(function(i) {
        return { product_id: i.product_id, variant_id: i.variant_id || null, quantity: i.quantity || 1 };
      });
      localStorage.setItem(CART_BACKUP_KEY, JSON.stringify({ items: compact, promo_code: state.promoCode || null }));
    } catch (_) {}
  }
  async function maybeRestoreCartBackup() {
    if (cartSyncAttempted || cartItemCount() > 0) return;
    cartSyncAttempted = true;
    var backup = readCartBackup();
    if (!backup || !backup.items || backup.items.length === 0) return;
    try {
      var restored = await api("/ops/cart/sync", {
        method: "POST",
        headers: cartHeaders(),
        body: { items: backup.items, promo_code: backup.promo_code || null, merge_mode: "if_empty" }
      });
      if (restored && Array.isArray(restored.items)) state.cart = restored;
    } catch (_) {}
  }

  async function refreshCartOnly() {
    try {
      state.cart = await api("/ops/cart", { headers: cartHeaders() });
      await maybeRestoreCartBackup();
      syncCartBackupFromState();
    } catch (_) {}
  }

  async function loadPublicShop() {
    try {
      var [prods, cart] = await Promise.all([
        api("/ops/catalog"),
        api("/ops/cart", { headers: cartHeaders() }).catch(function() { return null; })
      ]);
      if (Array.isArray(prods)) state.publicProducts = prods;
      if (cart) {
        state.cart = cart;
        await maybeRestoreCartBackup();
        syncCartBackupFromState();
      }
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
      syncCartBackupFromState();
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
      syncCartBackupFromState();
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
      syncCartBackupFromState();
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
    if (state.isCheckingOut) return;
    state.err = ""; state.msg = "";
    state.isCheckingOut = true;
    render();
    try {
      var sa = state.shippingAddress || {};
      var hasAddr = Boolean((sa.line1 && sa.line1.trim()) || (sa.city && sa.city.trim()));
      var shippingObj = hasAddr ? {
        label: (sa.label && sa.label.trim()) || "Primary",
        line1: (sa.line1 || "").trim() || "Unspecified Street",
        city: (sa.city || "").trim() || "Online",
        country: (sa.country || "").trim() || "US",
        postal_code: (sa.postal_code || "").trim() || "00000"
      } : null;
      var payload = {
        promo_code: state.promoCode ? state.promoCode : null,
        guest_email: (!state.token && state.guestEmail) ? state.guestEmail.trim() : null,
        shipping_cents: currentShippingCents(),
        payment_method: state.paymentMethod || "card",
        shipping_address: shippingObj,
        idempotency_key: "chk_" + Date.now().toString(36) + "_" + Math.random().toString(36).slice(2, 8)
      };
      var ord = await api("/ops/cart/checkout", {
        method: "POST",
        headers: cartHeaders(),
        body: payload
      });
      var ordEmail = (!state.token && state.guestEmail)
        ? state.guestEmail.trim()
        : ((state.snapshot && state.snapshot.viewer && state.snapshot.viewer.email) || "");
      saveRecentOrder(ord, ordEmail);
      state.cart = { items: [], subtotal_cents: 0, item_count: 0, estimated_tax_cents: 0, estimated_total_cents: 0 };
      syncCartBackupFromState();
      state.promoCode = ""; state.promoDiscountCents = 0; state.promoNote = "";
      state.isCheckingOut = false;
      state.msg = "Order " + ord.order_id + " confirmed — Total " + usd(ord.total_cents) + " (" + ord.status + ").";
      state.view = "order";
      state.activeOrderId = ord.order_id;
      state.activeOrderToken = ord.tracking_token || "";
      syncUrlView("order", ord.order_id, ord.tracking_token || "");
      if (state.token) {
        await loadSnapshot();
      }
      await loadOrderTracking(ord.order_id, {
        orderToken: ord.tracking_token || "",
        email: ordEmail
      });
    } catch (e) {
      state.isCheckingOut = false;
      state.err = e.message;
      render();
    }
  }

  function renderCartCard() {
    var c = state.cart || { items: [], subtotal_cents: 0, item_count: 0 };
    var items = c.items || [];
    var sub = typeof c.subtotal_cents === "number"
      ? c.subtotal_cents
      : items.reduce(function(acc, i) { return acc + i.unit_price_cents * i.quantity; }, 0);
    var disc = Math.min(sub, state.promoDiscountCents || 0);
    var taxableSub = Math.max(0, sub - disc);
    var estTax = taxableSub > 0 ? Math.floor((taxableSub * 825 + 5000) / 10000) : 0;
    var shipCents = currentShippingCents();
    var netSub = taxableSub + estTax + shipCents;
    var count = cartItemCount();
    var sa = state.shippingAddress || { label: "Primary", line1: "", city: "", postal_code: "", country: "US" };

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
        el("h3", { style: "margin:0;", text: "Shopping Cart (" + count + ")" }),
        el("div", { className: "row" }, [
          el("strong", { text: "Total: " + usd(netSub) }),
          items.length > 0 ? el("button", {
            type: "button",
            className: "btn ghost",
            text: state.view === "checkout" ? "Back to Catalog" : "Focused Checkout",
            onClick: function() { navigateView(state.view === "checkout" ? "shop" : "checkout"); }
          }) : null
        ])
      ])
    ];
    if (items.length === 0) {
      children.push(
        el("div", { id: "cart-empty", className: "empty-state" }, [
          el("p", { className: "muted", style: "margin:0;", text: "Your shopping cart is empty. Add items from the catalog or reorder from Recent Orders." }),
          el("div", { className: "row", style: "margin-top:10px;justify-content:flex-start;" }, [
            el("button", { type: "button", className: "btn ghost", text: "Browse Catalog", onClick: function() { navigateView("shop"); } }),
            el("button", { type: "button", className: "btn ghost", text: "Track an Order", onClick: function() { navigateView("track"); } })
          ])
        ])
      );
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
        promoRow.push(el("input", {
          id: "cart-guest-email",
          type: "email",
          placeholder: "Receipt email (enables order lookup)",
          "aria-label": "Guest receipt email",
          value: state.guestEmail || "",
          onInput: function(e) { state.guestEmail = e.target.value; }
        }));
      }
      children.push(el("div", { className: "row", style: "margin-top:12px;" }, promoRow));

      var shipSelect = el("select", {
        id: "checkout-shipping-method",
        "aria-label": "Delivery method",
        value: state.shippingMethod || "standard",
        onChange: function(e) { state.shippingMethod = e.target.value; render(); }
      }, [
        el("option", { value: "standard", text: "Standard Ground Shipping (Free · 3-5 days)" }),
        el("option", { value: "express", text: "Express Priority Air ($12.00 · 1-2 days)" })
      ]);

      var paySelect = el("select", {
        id: "checkout-payment-method",
        "aria-label": "Payment method",
        value: state.paymentMethod || "card",
        onChange: function(e) { state.paymentMethod = e.target.value; }
      }, [
        el("option", { value: "card", text: "Credit / Debit Card" }),
        el("option", { value: "express_wallet", text: "Express Digital Wallet" }),
        el("option", { value: "invoice_net30", text: "Enterprise Invoice (Net-30)" })
      ]);

      var checkoutGrid = el("div", { className: "checkout-grid" }, [
        el("div", { className: "checkout-pane" }, [
          el("div", { className: "muted", style: "font-weight:700;text-transform:uppercase;margin-bottom:6px;", text: "1. Delivery & Address (Optional for Express)" }),
          el("label", { "for": "checkout-shipping-method", text: "Delivery Speed" }),
          shipSelect,
          el("label", { "for": "checkout-line1", text: "Street Address" }),
          el("input", { id: "checkout-line1", placeholder: "123 Market St, Suite 400", value: sa.line1 || "", onInput: function(e) { state.shippingAddress.line1 = e.target.value; } }),
          el("div", { className: "split" }, [
            el("div", null, [
              el("label", { "for": "checkout-city", text: "City" }),
              el("input", { id: "checkout-city", placeholder: "San Francisco", value: sa.city || "", onInput: function(e) { state.shippingAddress.city = e.target.value; } })
            ]),
            el("div", null, [
              el("label", { "for": "checkout-postal", text: "Postal Code" }),
              el("input", { id: "checkout-postal", placeholder: "94107", value: sa.postal_code || "", onInput: function(e) { state.shippingAddress.postal_code = e.target.value; } })
            ])
          ]),
          el("label", { "for": "checkout-country", text: "Country" }),
          el("input", { id: "checkout-country", placeholder: "US", value: sa.country || "US", onInput: function(e) { state.shippingAddress.country = e.target.value; } })
        ]),
        el("div", { className: "checkout-pane" }, [
          el("div", { className: "muted", style: "font-weight:700;text-transform:uppercase;margin-bottom:6px;", text: "2. Payment & Order Ledger" }),
          el("label", { "for": "checkout-payment-method", text: "Payment Method" }),
          paySelect,
          el("div", { className: "ledger-box" }, [
            el("div", { className: "row" }, [el("span", { className: "muted", text: "Subtotal (" + count + " items)" }), el("span", { text: usd(sub) })]),
            disc > 0 ? el("div", { className: "row" }, [el("span", { className: "muted", text: "Promo Discount" }), el("span", { className: "ok-inline", text: "-" + usd(disc) })]) : null,
            el("div", { className: "row" }, [el("span", { className: "muted", text: state.shippingMethod === "express" ? "Express Shipping" : "Standard Shipping" }), el("span", { text: shipCents === 0 ? "Free ($0.00)" : usd(shipCents) })]),
            el("div", { className: "row" }, [el("span", { className: "muted", text: "Estimated Tax (8.25%)" }), el("span", { text: usd(estTax) })]),
            el("div", { className: "row ledger-total" }, [el("strong", { text: "Estimated Total" }), el("strong", { text: usd(netSub) })])
          ]),
          el("button", {
            id: "btn-checkout-cart",
            type: "button",
            className: "btn",
            style: "width:100%;margin-top:12px;",
            disabled: state.isCheckingOut ? "disabled" : null,
            text: state.isCheckingOut ? "Placing Order..." : "Checkout Cart",
            onClick: function() { void cartCheckout(); }
          })
        ])
      ]);
      children.push(checkoutGrid);
      if (state.promoNote) children.push(el("div", { id: "cart-promo-note", className: "ok", text: state.promoNote }));
      if (state.promoErr) children.push(el("div", { id: "cart-promo-note", className: "err", role: "alert", text: state.promoErr }));
    }
    return el("div", { id: "cart-section", className: "card" }, children);
  }
"##;
