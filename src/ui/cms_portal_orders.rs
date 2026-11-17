// [LAYER: UI]
//! Dedicated Order Confirmation, 5-Stage Lifecycle Stepper, Carrier Tracking Timeline,
//! Guest Order Lookup, Recent Orders History, and URL-Synchronized Commerce Nav for SSR `/portal`.

pub(crate) const PORTAL_ORDER_CSS: &str = r##"
  .commerce-subnav { display:flex; flex-wrap:wrap; gap:8px; margin-bottom:16px; padding:10px 12px; border-radius:14px; background:var(--card); border:1px solid var(--border); }
  .subnav-pill { border:1px solid var(--border); background:transparent; color:var(--muted); padding:7px 13px; border-radius:999px; font-size:12px; font-weight:600; cursor:pointer; }
  .subnav-pill:hover { color:var(--text); border-color:var(--accent); }
  .subnav-pill.active { background:var(--accent); color:#fff; border-color:var(--accent); }
  .checkout-grid { display:grid; gap:14px; grid-template-columns:repeat(auto-fit,minmax(min(280px,100%),1fr)); margin-top:14px; padding-top:14px; border-top:1px solid var(--border); }
  .checkout-pane { border:1px solid var(--border); border-radius:12px; padding:14px; background:color-mix(in srgb,var(--bg) 55%,var(--card)); min-width:0; }
  .ledger-box { margin-top:12px; padding:10px 12px; border-radius:10px; border:1px solid var(--border); background:var(--card); display:flex; flex-direction:column; gap:6px; font-size:12px; }
  .ledger-total { padding-top:8px; border-top:1px solid var(--border); font-size:14px; }
  .ok-inline { color:#10b981; font-weight:600; }
  .empty-state { padding:14px; border-radius:12px; border:1px dashed var(--border); margin-top:10px; }
  .lifecycle-stepper { list-style:none; margin:16px 0 8px; padding:0; display:grid; gap:10px; grid-template-columns:repeat(auto-fit,minmax(160px,1fr)); }
  .step-item { display:flex; gap:10px; align-items:flex-start; padding:10px 12px; border-radius:12px; border:1px solid var(--border); background:color-mix(in srgb,var(--bg) 50%,var(--card)); min-width:0; }
  .step-item.step-completed { border-color:rgba(16,185,129,0.4); }
  .step-item.step-current { border-color:var(--accent); box-shadow:0 0 0 1px color-mix(in srgb,var(--accent) 30%,transparent); }
  .step-item.step-issue { border-color:rgba(225,29,72,0.45); }
  .step-dot { width:24px; height:24px; border-radius:999px; display:flex; align-items:center; justify-content:center; font-size:11px; font-weight:700; flex-shrink:0; border:1px solid var(--border); color:var(--muted); }
  .step-completed .step-dot { background:#10b981; border-color:#10b981; color:#fff; }
  .step-current .step-dot { background:var(--accent); border-color:var(--accent); color:#fff; }
  .step-issue .step-dot { background:#e11d48; border-color:#e11d48; color:#fff; }
  .step-title { font-weight:700; font-size:12px; }
  .scan-timeline { margin:8px 0 0; padding-inline-start:18px; display:flex; flex-direction:column; gap:6px; font-size:12px; }
  .timeline-stack { display:flex; flex-direction:column; gap:10px; }
  .card, #order-status-panel { overflow-wrap:anywhere; }
  @media (max-width:640px) { main { padding:14px 10px 48px; } .auth-box { padding:16px; } }
"##;

pub(crate) const PORTAL_ORDERS_SCRIPT: &str = r##"
  var RECENT_ORDERS_KEY = "galxai_recent_orders_" + SLUG;
  state.view = state.view || "default";
  state.activeOrderId = state.activeOrderId || "";
  state.activeOrderToken = state.activeOrderToken || "";
  state.activeOrderView = state.activeOrderView || null;
  state.orderLoading = false;
  state.orderErr = "";
  state.trackOrderId = state.trackOrderId || "";
  state.trackEmail = state.trackEmail || "";
  state.recentFilter = state.recentFilter || "all";

  function readUrlParams() {
    try {
      var sp = new URLSearchParams(window.location.search || "");
      var v = (sp.get("view") || "").trim().toLowerCase();
      var oid = (sp.get("order_id") || "").trim();
      var otok = (sp.get("order_token") || "").trim();
      var eml = (sp.get("email") || "").trim();
      if (v) state.view = v;
      if (oid) {
        state.activeOrderId = oid;
        state.trackOrderId = oid;
        if (!v) state.view = "order";
      }
      if (otok) state.activeOrderToken = otok;
      if (eml) state.trackEmail = eml;
    } catch (_) {}
  }

  function syncUrlView(view, orderId, orderToken) {
    try {
      var url = new URL(window.location.href);
      if (!view || view === "default" || view === "workspace") {
        url.searchParams.delete("view");
        url.searchParams.delete("order_id");
        url.searchParams.delete("order_token");
      } else {
        url.searchParams.set("view", view);
        if (orderId) url.searchParams.set("order_id", orderId);
        else url.searchParams.delete("order_id");
        if (orderToken) url.searchParams.set("order_token", orderToken);
        else url.searchParams.delete("order_token");
      }
      window.history.replaceState({}, "", url.toString());
    } catch (_) {}
  }

  function navigateView(view, opts) {
    opts = opts || {};
    state.view = view;
    state.err = "";
    if (!opts.keepMsg) state.msg = "";
    state.orderErr = "";
    if (opts.order_id !== undefined) state.activeOrderId = opts.order_id;
    if (opts.order_token !== undefined) state.activeOrderToken = opts.order_token;
    syncUrlView(view, opts.order_id || "", opts.order_token || "");
    if (view === "order" && state.activeOrderId) {
      void loadOrderTracking(state.activeOrderId, {
        orderToken: state.activeOrderToken,
        email: state.trackEmail
      });
    } else {
      render();
    }
  }

  window.addEventListener("popstate", function() {
    state.view = "default";
    state.activeOrderId = "";
    state.activeOrderToken = "";
    readUrlParams();
    if (state.view === "order" && state.activeOrderId) {
      void loadOrderTracking(state.activeOrderId, {
        orderToken: state.activeOrderToken,
        email: state.trackEmail
      });
    } else {
      render();
    }
  });

  function loadRecentOrders() {
    try {
      var raw = localStorage.getItem(RECENT_ORDERS_KEY);
      var parsed = raw ? JSON.parse(raw) : [];
      return Array.isArray(parsed) ? parsed : [];
    } catch (_) { return []; }
  }

  function saveRecentOrder(ord, email) {
    if (!ord || !ord.order_id) return;
    var items = ord.items || [];
    var rec = {
      order_id: ord.order_id,
      tracking_token: ord.tracking_token || "",
      total_cents: ord.total_cents || 0,
      status: ord.status || "confirmed",
      fulfillment_status: ord.fulfillment_status || "pending",
      payment_status: ord.payment_status || "authorized",
      item_count: items.reduce(function(a, i) { return a + (i.quantity || 1); }, 0),
      first_item_title: items[0] ? items[0].title : "Order",
      email: email || "",
      created_at: ord.created_at || new Date().toISOString()
    };
    var existing = loadRecentOrders().filter(function(r) { return r && r.order_id !== ord.order_id; });
    existing.unshift(rec);
    if (existing.length > 20) existing = existing.slice(0, 20);
    try { localStorage.setItem(RECENT_ORDERS_KEY, JSON.stringify(existing)); } catch (_) {}
  }

  async function loadOrderTracking(orderId, opts) {
    opts = opts || {};
    if (!orderId) return;
    state.orderLoading = true;
    state.orderErr = "";
    state.activeOrderId = orderId;
    if (opts.orderToken) state.activeOrderToken = opts.orderToken;
    render();
    try {
      var qp = [];
      if (opts.orderToken || state.activeOrderToken) {
        qp.push("order_token=" + encodeURIComponent(opts.orderToken || state.activeOrderToken));
      }
      if (opts.email) {
        qp.push("email=" + encodeURIComponent(opts.email));
      }
      var suffix = qp.length ? ("?" + qp.join("&")) : "";
      var viewData = await api("/ops/orders/" + encodeURIComponent(orderId) + "/tracking" + suffix, {
        headers: cartHeaders()
      });
      state.activeOrderView = viewData;
      state.orderLoading = false;
      state.orderErr = "";
      saveRecentOrder(viewData, opts.email || "");
      render();
    } catch (e) {
      state.orderLoading = false;
      state.orderErr = e.message;
      render();
    }
  }

  async function reorderOrder(orderId, opts) {
    opts = opts || {};
    state.err = ""; state.msg = "";
    try {
      var body = {};
      if (opts.orderToken || state.activeOrderToken) body.order_token = opts.orderToken || state.activeOrderToken;
      if (opts.email) body.email = opts.email;
      state.cart = await api("/ops/orders/" + encodeURIComponent(orderId) + "/reorder", {
        method: "POST",
        headers: cartHeaders(),
        body: body
      });
      state.msg = "Items from " + orderId + " added back to your cart.";
      navigateView("cart", { keepMsg: true });
    } catch (e) {
      state.err = e.message;
      render();
    }
  }

  function renderCommerceNavBar() {
    var cartN = cartItemCount();
    var recentCount = (state.snapshot && Array.isArray(state.snapshot.orders) ? state.snapshot.orders.length : 0) || loadRecentOrders().length;
    var items = [
      { id: "shop", label: "Storefront" },
      { id: "cart", label: "Cart (" + cartN + ")" },
      { id: "track", label: "Track Order" },
      { id: "orders", label: "Recent Orders (" + recentCount + ")" },
      { id: "account", label: state.token ? "Portal Workspace" : "Account / Staff Sign In" }
    ];
    return el("nav", { className: "commerce-subnav", "aria-label": "Storefront and order navigation" }, items.map(function(it) {
      var active = (state.view === it.id) || (state.view === "default" && it.id === "shop") || (state.view === "workspace" && it.id === "account");
      return el("button", {
        type: "button",
        className: "subnav-pill" + (active ? " active" : ""),
        "aria-current": active ? "page" : null,
        text: it.label,
        onClick: function() {
          if (state.token && it.id === "account") {
            navigateView("workspace");
          } else {
            navigateView(it.id);
          }
        }
      });
    }));
  }

  function renderOrderStatusPanel() {
    if (state.orderLoading && !state.activeOrderView) {
      return el("div", { id: "order-status-panel", className: "card" }, [
        el("h3", { text: "Loading Order " + state.activeOrderId + "..." }),
        el("p", { className: "muted", text: "Fetching live fulfillment & shipment tracking details." })
      ]);
    }
    if (state.orderErr && !state.activeOrderView) {
      return el("div", { id: "order-status-panel", className: "card" }, [
        el("h3", { text: "Verify Order Access" }),
        el("div", { className: "err", role: "alert", text: state.orderErr }),
        el("button", { type: "button", className: "btn ghost", text: "Open Order Lookup", onClick: function() { navigateView("track"); } })
      ]);
    }
    var o = state.activeOrderView;
    if (!o) {
      return el("div", { id: "order-status-panel", className: "card" }, [
        el("p", { className: "muted", text: "No order selected." }),
        el("button", { type: "button", className: "btn ghost", text: "Track an Order", onClick: function() { navigateView("track"); } })
      ]);
    }

    var stepper = el("ol", { className: "lifecycle-stepper", "aria-label": "Order fulfillment progress" }, (o.steps || []).map(function(st, i) {
      return el("li", { className: "step-item step-" + st.state }, [
        el("div", { className: "step-dot", text: st.state === "completed" ? "✓" : (st.state === "issue" ? "!" : String(i + 1)) }),
        el("div", { className: "step-body" }, [
          el("div", { className: "step-title", text: st.label }),
          el("div", { className: "muted", text: st.detail }),
          st.timestamp ? el("div", { className: "muted", text: new Date(st.timestamp).toLocaleString() }) : null
        ])
      ]);
    }));

    var shipmentCards = (o.shipments || []).length === 0
      ? el("p", { className: "muted", text: "No carrier shipment created yet. Once the warehouse packs and dispatches your items, carrier tracking events will stream here automatically." })
      : el("div", { className: "timeline-stack" }, (o.shipments || []).map(function(shp) {
          var evList = (shp.events || []).slice().reverse();
          return el("div", { className: "card" }, [
            el("div", { className: "row" }, [
              el("strong", { text: shp.carrier + " · " + shp.tracking_number }),
              el("span", { className: "badge", text: shp.shipment_status || shp.status })
            ]),
            el("div", { className: "muted", style: "margin:4px 0 8px;", text: "Dispatched " + new Date(shp.shipped_at).toLocaleString() }),
            evList.length === 0
              ? el("p", { className: "muted", text: "Label created; awaiting first carrier scan." })
              : el("ul", { className: "scan-timeline" }, evList.map(function(ev) {
                  return el("li", null, [
                    el("strong", { text: String(ev.status).replace(/_/g, " ").toUpperCase() }),
                    document.createTextNode(" — " + ev.detail + " "),
                    el("span", { className: "muted", text: "(" + new Date(ev.occurred_at).toLocaleString() + ")" })
                  ]);
                }))
          ]);
        }));

    var receiptRows = (o.items || []).map(function(li) {
      return [
        li.title + " (" + li.sku + (li.variant_id ? " · " + li.variant_id : "") + ")",
        String(li.quantity),
        usd(li.unit_price_cents),
        usd(li.line_total_cents)
      ];
    });

    var shareUrl = window.location.origin + "/v1/cms/sites/" + encodeURIComponent(SLUG)
      + "/portal?view=order&order_id=" + encodeURIComponent(o.order_id)
      + (o.tracking_token ? ("&order_token=" + encodeURIComponent(o.tracking_token)) : "");

    return el("div", { id: "order-status-panel", className: "card" }, [
      el("div", { className: "row" }, [
        el("div", null, [
          el("span", { className: "badge", text: "ORDER STATUS & TRACKING" }),
          el("h2", { style: "margin:6px 0 2px;font-size:20px;", text: "Order " + o.order_id }),
          el("div", { className: "muted", text: "Placed " + new Date(o.created_at).toLocaleString() + (o.customer_email_masked ? " · Receipt: " + o.customer_email_masked : "") })
        ]),
        el("div", { className: "row" }, [
          el("span", { className: "badge", text: "Order: " + o.status }),
          el("span", { className: "badge", text: "Payment: " + o.payment_status }),
          el("span", { className: "badge", text: "Fulfillment: " + o.fulfillment_status })
        ])
      ]),
      stepper,
      el("div", { className: "split", style: "margin-top:14px;" }, [
        el("div", { className: "card" }, [
          el("h3", { style: "margin-top:0;", text: "Carrier & Tracking Timeline" }),
          shipmentCards
        ]),
        el("div", { className: "card" }, [
          el("h3", { style: "margin-top:0;", text: "Itemized Receipt & Summary" }),
          makeTable(["Item", "Qty", "Unit", "Total"], receiptRows),
          el("div", { className: "ledger-box", style: "margin-top:10px;" }, [
            el("div", { className: "row" }, [el("span", { className: "muted", text: "Subtotal" }), el("span", { text: usd(o.subtotal_cents) })]),
            o.discount_cents > 0 ? el("div", { className: "row" }, [el("span", { className: "muted", text: "Promo (" + (o.promo_code || "") + ")" }), el("span", { text: "-" + usd(o.discount_cents) })]) : null,
            el("div", { className: "row" }, [el("span", { className: "muted", text: "Shipping" }), el("span", { text: o.shipping_cents > 0 ? usd(o.shipping_cents) : "Free ($0.00)" })]),
            el("div", { className: "row" }, [el("span", { className: "muted", text: "Tax" }), el("span", { text: usd(o.tax_cents) })]),
            el("div", { className: "row ledger-total" }, [el("strong", { text: "Total Paid" }), el("strong", { text: usd(o.total_cents) })])
          ]),
          o.shipping_destination_summary ? el("div", { className: "muted", style: "margin-top:8px;", text: "Destination: " + o.shipping_destination_summary }) : null,
          o.payment_method ? el("div", { className: "muted", text: "Method: " + o.payment_method }) : null
        ])
      ]),
      el("div", { className: "row", style: "margin-top:12px;" }, [
        el("button", { type: "button", className: "btn ghost", text: "Refresh Status", onClick: function() { void loadOrderTracking(o.order_id, { orderToken: o.tracking_token || state.activeOrderToken, email: state.trackEmail }); } }),
        o.can_reorder ? el("button", { type: "button", className: "btn", text: "Buy Again", onClick: function() { void reorderOrder(o.order_id, { orderToken: o.tracking_token || state.activeOrderToken, email: state.trackEmail }); } }) : null,
        el("button", { type: "button", className: "btn ghost", text: "Copy Status Link", onClick: function() {
          try { navigator.clipboard.writeText(shareUrl); state.msg = "Order status link copied to clipboard."; } catch (_) { state.msg = shareUrl; }
          render();
        } }),
        el("button", { type: "button", className: "btn ghost", text: "Continue Shopping", onClick: function() { navigateView("shop"); } })
      ])
    ]);
  }

  function renderTrackLookupCard() {
    var recent = loadRecentOrders();
    var oidIn = el("input", { id: "track-order-id", placeholder: "ord_...", "aria-label": "Order ID", value: state.trackOrderId || "", onInput: function(e) { state.trackOrderId = e.target.value; } });
    var emailIn = el("input", { id: "track-order-email", type: "email", placeholder: "Receipt email used at checkout", "aria-label": "Receipt email", value: state.trackEmail || "", onInput: function(e) { state.trackEmail = e.target.value; } });
    var kids = [
      el("h3", { style: "margin-top:0;", text: "Track an Order" }),
      el("p", { className: "muted", text: "Enter your Order ID and the receipt email used at checkout to inspect live fulfillment & carrier scan milestones." }),
      el("div", { className: "split" }, [
        el("div", null, [el("label", { "for": "track-order-id", text: "Order ID" }), oidIn]),
        el("div", null, [el("label", { "for": "track-order-email", text: "Receipt Email" }), emailIn])
      ]),
      state.orderErr ? el("div", { className: "err", role: "alert", text: state.orderErr }) : null,
      el("div", { className: "row", style: "justify-content:flex-start;" }, [
        el("button", {
          id: "btn-track-order",
          type: "button",
          className: "btn",
          text: "Track Order",
          onClick: async function() {
            var oid = oidIn.value.trim();
            var em = emailIn.value.trim();
            if (!oid) { state.orderErr = "Enter an Order ID (e.g. ord_...)."; render(); return; }
            state.trackOrderId = oid;
            state.trackEmail = em;
            state.view = "order";
            syncUrlView("order", oid, "");
            await loadOrderTracking(oid, { email: em });
          }
        }),
        el("button", {
          id: "btn-email-track-link",
          type: "button",
          className: "btn ghost",
          text: "Email Me Tracking Link",
          onClick: async function() {
            var oid = oidIn.value.trim();
            if (!oid) { state.orderErr = "Enter an Order ID to email a tracking link."; render(); return; }
            state.orderErr = ""; state.err = ""; state.msg = "";
            try {
              var res = await api("/ops/orders/" + encodeURIComponent(oid) + "/request-link", { method: "POST" });
              state.msg = (res && res.message) || "If a matching order exists, a tracking link has been sent via Cloudflare Email Service.";
            } catch (e) {
              state.orderErr = e.message;
            }
            render();
          }
        })
      ])
    ];
    if (recent.length > 0) {
      kids.push(el("div", { style: "margin-top:16px;" }, [
        el("div", { className: "muted", style: "font-weight:600;margin-bottom:6px;", text: "Quick Select from This Browser:" }),
        el("div", { className: "row", style: "justify-content:flex-start;" }, recent.slice(0, 5).map(function(r) {
          return el("button", {
            type: "button",
            className: "btn ghost",
            text: r.order_id.slice(0, 14) + " · " + usd(r.total_cents),
            onClick: function() { navigateView("order", { order_id: r.order_id, order_token: r.tracking_token || "" }); }
          });
        }))
      ]));
    }
    return el("div", { id: "order-track-panel", className: "card" }, kids);
  }

  function renderRecentOrdersCard(accountOrders) {
    var recent = loadRecentOrders();
    var merged = [];
    var seen = {};
    (accountOrders || []).forEach(function(o) {
      seen[o.order_id] = true;
      merged.push(o);
    });
    recent.forEach(function(r) {
      if (!seen[r.order_id]) merged.push(r);
    });
    var filtered = merged.filter(function(o) {
      if (state.recentFilter === "active") return o.status !== "fulfilled" && o.status !== "completed" && o.status !== "cancelled" && o.status !== "refunded";
      if (state.recentFilter === "fulfilled") return o.status === "fulfilled" || o.status === "completed";
      return true;
    });
    return el("div", { id: "recent-orders-panel", className: "card" }, [
      el("div", { className: "row" }, [
        el("h3", { style: "margin:0;", text: "Recent Orders (" + merged.length + ")" }),
        el("div", { className: "tabs", style: "margin-bottom:0;" }, [
          ["all", "All"], ["active", "In Progress"], ["fulfilled", "Fulfilled"]
        ].map(function(pair) {
          return el("button", {
            type: "button",
            className: "tab" + (state.recentFilter === pair[0] ? " active" : ""),
            text: pair[1],
            onClick: function() { state.recentFilter = pair[0]; render(); }
          });
        }))
      ]),
      filtered.length === 0
        ? el("p", { className: "muted", text: "No orders match this filter yet. Place an order or use Track Order with your Order ID and email." })
        : el("div", { className: "split", style: "margin-top:12px;" }, filtered.map(function(o) {
            var count = o.items ? o.items.reduce(function(a, i) { return a + i.quantity; }, 0) : (o.item_count || 1);
            var title = (o.items && o.items[0] && o.items[0].title) || o.first_item_title || "Storefront Order";
            return el("div", { className: "card" }, [
              el("div", { className: "row" }, [
                el("strong", { text: o.order_id }),
                el("span", { className: "badge", text: o.status })
              ]),
              el("div", { className: "muted", style: "margin:4px 0;", text: title + (count > 1 ? " (+ " + (count - 1) + " more)" : "") + " · " + usd(o.total_cents) }),
              el("div", { className: "muted", text: "Placed " + new Date(o.created_at).toLocaleDateString() }),
              el("div", { className: "row", style: "margin-top:10px;" }, [
                el("button", { type: "button", className: "btn ghost", text: "View Status & Track", onClick: function() { navigateView("order", { order_id: o.order_id, order_token: o.tracking_token || "" }); } }),
                el("button", { type: "button", className: "btn ghost", text: "Buy Again", onClick: function() { void reorderOrder(o.order_id, { orderToken: o.tracking_token || "" }); } })
              ])
            ]);
          }))
    ]);
  }

  function renderCatalogSearchUpdate() {
    render();
    var elIn = document.getElementById("catalog-search");
    if (elIn) {
      elIn.focus();
      var len = elIn.value.length;
      try { elIn.setSelectionRange(len, len); } catch (_) {}
    }
  }

  function renderPortalViewShell(authBoxNode) {
    var hdr = document.getElementById("hdr-user");
    var isSignedIn = Boolean(state.token && state.snapshot && state.snapshot.viewer);
    if (hdr) {
      if (isSignedIn) {
        var u = state.snapshot.viewer;
        var isStaff = u.account_kind === "staff";
        hdr.replaceChildren(
          el("span", { className: "badge " + (isStaff ? "staff" : "customer"), text: u.display_name + " · " + u.role }),
          el("button", { type: "button", className: "btn ghost", text: "Workspace", onClick: function() { navigateView("workspace"); } }),
          el("a", { className: "btn ghost", href: "/v1/cms/sites/" + encodeURIComponent(SLUG) + "/preview", text: "Site" }),
          el("button", {
            type: "button",
            className: "btn ghost",
            text: "Sign Out",
            onClick: async function() {
              try { await api("/auth/logout", { method: "POST" }); } catch (_) {}
              state.token = ""; state.snapshot = null; state.cart = null;
              state.promoCode = ""; state.promoDiscountCents = 0; state.promoNote = "";
              try { localStorage.removeItem(TOK_KEY); } catch (_) {}
              navigateView("shop");
              await loadPublicShop();
            }
          })
        );
      } else {
        hdr.replaceChildren(el("a", {
          className: "btn ghost",
          href: "/v1/cms/sites/" + encodeURIComponent(SLUG) + "/preview",
          text: "Back to Site"
        }));
      }
    }
    var nodes = [renderCommerceNavBar()];
    if (state.err) nodes.push(el("div", { className: "err", role: "alert", text: state.err }));
    if (state.msg) nodes.push(el("div", { className: "ok", role: "status", "aria-live": "polite", text: state.msg }));

    var accOrders = (state.snapshot && state.snapshot.orders) ? state.snapshot.orders : [];
    if (state.view === "order") {
      nodes.push(renderOrderStatusPanel());
    } else if (state.view === "track") {
      nodes.push(renderTrackLookupCard());
    } else if (state.view === "orders") {
      nodes.push(renderRecentOrdersCard(accOrders));
    } else if (state.view === "cart" || state.view === "checkout") {
      nodes.push(renderCartCard(), renderRecentOrdersCard(accOrders));
    } else if (state.view === "shop") {
      nodes.push(renderGuestCatalogCard(), renderCartCard());
    } else if (state.view === "account" || state.isAuthenticating || state.authMode !== "customer_login") {
      if (authBoxNode) nodes.push(authBoxNode);
    } else {
      nodes.push(renderGuestCatalogCard(), renderCartCard());
      if (authBoxNode) nodes.push(authBoxNode);
    }
    document.getElementById("app-root").replaceChildren.apply(document.getElementById("app-root"), nodes);
  }
"##;
