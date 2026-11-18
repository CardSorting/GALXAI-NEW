// [LAYER: UI]
//! Dedicated SSR Portal & Admin RBAC Console rendered per published customer CMS site (`/portal`).

use axum::response::Html;

use crate::domain::cms::{find_cms_locale, negotiate_cms_locale, CmsAppRecord};
use crate::plumbing::escape_html;
use crate::ui::cms_theme_css::resolve_effective_micro_theme;

/// Renders the per-site Customer Auth + Staff Admin RBAC Enterprise Portal (`/v1/cms/sites/:slug/portal`).
pub fn render_cms_portal_html(
    app: &CmsAppRecord,
    slug: &str,
    requested_lang: Option<&str>,
    accept_lang: Option<&str>,
) -> Html<String> {
    let theme = resolve_effective_micro_theme(app);
    let active_code = negotiate_cms_locale(
        requested_lang,
        accept_lang,
        theme.default_locale.as_deref(),
        &theme.enabled_locales,
    );
    let locale_spec = find_cms_locale(active_code);
    let dir_attr = if locale_spec.rtl { "rtl" } else { "ltr" };

    let dark = theme.surface == "dark";
    let (bg, card, text, muted, border) = if dark {
        (
            "#0b0f19",
            "#111827",
            "#f8fafc",
            "#94a3b8",
            "rgba(148,163,184,0.22)",
        )
    } else if theme.surface == "paper" {
        (
            "#fbf9f5",
            "#ffffff",
            "#1c1917",
            "#57534e",
            "rgba(28,25,23,0.14)",
        )
    } else {
        (
            "#f8fafc",
            "#ffffff",
            "#0f172a",
            "#47534e",
            "rgba(15,23,42,0.12)",
        )
    };
    let accent = match theme.accent_class.as_str() {
        "emerald" => "#047857",
        "rose" => "#be123c",
        "amber" => "#b45309",
        "violet" => "#6d28d9",
        _ => "#4f46e5",
    };

    let site_title = escape_html(theme.site_title.as_deref().unwrap_or(&app.name));
    let slug_escaped = escape_html(slug);
    let slug_json = crate::plumbing::html::safe_script_json(&slug);

    let html = PORTAL_HTML_TEMPLATE
        .replace("__LANG__", &escape_html(active_code))
        .replace("__DIR__", dir_attr)
        .replace("__SITE_TITLE__", &site_title)
        .replace("__SLUG__", &slug_escaped)
        .replace("__SLUG_JSON__", &slug_json)
        .replace("__BG__", bg)
        .replace("__CARD__", card)
        .replace("__TEXT__", text)
        .replace("__MUTED__", muted)
        .replace("__BORDER__", border)
        .replace("__ACCENT__", accent)
        .replace(
            "__PORTAL_ORDER_CSS__",
            crate::ui::cms_portal_orders::PORTAL_ORDER_CSS,
        )
        .replace(
            "__PORTAL_CART_SCRIPT__",
            crate::ui::cms_portal_cart::PORTAL_CART_SCRIPT,
        )
        .replace(
            "__PORTAL_ORDERS_SCRIPT__",
            crate::ui::cms_portal_orders::PORTAL_ORDERS_SCRIPT,
        );

    Html(html)
}

const PORTAL_HTML_TEMPLATE: &str = r##"<!doctype html>
<html lang="__LANG__" dir="__DIR__">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<link rel="icon" type="image/svg+xml" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'%3E%3Ccircle cx='16' cy='16' r='14' fill='%234f46e5'/%3E%3C/svg%3E" />
<title>__SITE_TITLE__ — Portal & Admin RBAC</title>
<style>
  :root { --bg:__BG__; --card:__CARD__; --text:__TEXT__; --muted:__MUTED__; --border:__BORDER__; --accent:__ACCENT__; }
  * { box-sizing:border-box; }
  body { margin:0; font-family:system-ui,-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif; background:var(--bg); color:var(--text); min-height:100vh; }
  header { position:sticky; top:0; z-index:20; background:var(--card); border-bottom:1px solid var(--border); padding:12px 20px; display:flex; align-items:center; justify-content:space-between; gap:12px; flex-wrap:wrap; }
  .brand { font-weight:700; font-size:15px; display:flex; align-items:center; gap:8px; text-decoration:none; color:var(--text); }
  .dot { width:10px; height:10px; border-radius:999px; background:var(--accent); display:inline-block; }
  .badge { font-size:11px; font-weight:600; padding:3px 9px; border-radius:999px; border:1px solid var(--border); display:inline-block; }
  .badge.staff { background:color-mix(in srgb,var(--accent) 16%,transparent); color:var(--accent); border-color:color-mix(in srgb,var(--accent) 40%,transparent); }
  .badge.customer { background:rgba(16,185,129,0.14); color:#10b981; border-color:rgba(16,185,129,0.35); }
  main { max-width:1160px; margin:0 auto; padding:24px 16px 64px; }
  .auth-box { max-width:460px; margin:28px auto; background:var(--card); border:1px solid var(--border); border-radius:16px; padding:24px; box-shadow:0 16px 40px rgba(0,0,0,0.12); }
  .tabs { display:flex; gap:6px; flex-wrap:wrap; margin-bottom:16px; }
  .tab { border:1px solid var(--border); background:transparent; color:var(--muted); padding:7px 12px; border-radius:9px; font-size:12px; font-weight:600; cursor:pointer; }
  .tab.active { background:var(--accent); color:#fff; border-color:var(--accent); }
  label { display:block; font-size:11px; font-weight:600; color:var(--muted); margin:10px 0 4px; }
  input, select, textarea { width:100%; padding:9px 11px; border-radius:9px; border:1px solid var(--border); background:var(--bg); color:var(--text); font-size:13px; }
  .btn { margin-top:14px; border:0; border-radius:9px; padding:9px 14px; background:var(--accent); color:#fff; font-size:13px; font-weight:600; cursor:pointer; text-decoration:none; display:inline-block; }
  .btn.ghost { background:transparent; color:var(--text); border:1px solid var(--border); margin-top:0; font-size:12px; padding:6px 10px; }
  .grid { display:grid; gap:14px; grid-template-columns:repeat(auto-fit,minmax(220px,1fr)); margin-bottom:18px; }
  .card { background:var(--card); border:1px solid var(--border); border-radius:14px; padding:16px; margin-bottom:12px; min-width:0; }
  .metric { font-size:24px; font-weight:700; margin-top:4px; }
  .muted { color:var(--muted); font-size:12px; }
  .row { display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap; }
  .table-wrap { width:100%; overflow-x:auto; -webkit-overflow-scrolling:touch; }
  table { width:100%; border-collapse:collapse; font-size:12px; margin-top:10px; }
  th, td { text-align:left; padding:8px 10px; border-bottom:1px solid var(--border); vertical-align:top; }
  th { color:var(--muted); font-size:11px; text-transform:uppercase; }
  .err { margin-top:10px; margin-bottom:10px; padding:9px 12px; border-radius:9px; background:rgba(225,29,72,0.12); color:#e11d48; font-size:12px; }
  .ok { margin-top:10px; margin-bottom:10px; padding:9px 12px; border-radius:9px; background:rgba(16,185,129,0.12); color:#10b981; font-size:12px; }
  .split { display:grid; gap:16px; grid-template-columns:repeat(auto-fit,minmax(min(320px,100%),1fr)); }
  .split > * { min-width:0; }
  :focus-visible { outline:2px solid var(--accent); outline-offset:2px; }
  .btn:disabled, button:disabled { opacity:0.45; cursor:not-allowed; }
  __PORTAL_ORDER_CSS__
  @media (prefers-reduced-motion: reduce) { *, *::before, *::after { transition-duration:0.01ms !important; animation-duration:0.01ms !important; } }
</style>
</head>
<body>
<header>
  <a class="brand" href="/v1/cms/sites/__SLUG__/preview"><span class="dot"></span><span>__SITE_TITLE__ · Portal</span></a>
  <div class="row" id="hdr-user">
    <a class="btn ghost" href="/v1/cms/sites/__SLUG__/preview">Back to Site</a>
  </div>
</header>
<main id="app-root"></main>
<script>
(function() {
  var SLUG = __SLUG_JSON__;
  var TOK_KEY = "galxai_site_portal_tok_" + SLUG;
  var state = { token: "", snapshot: null, authMode: "customer_login", tab: "overview", msg: "", err: "" };
  try { state.token = localStorage.getItem(TOK_KEY) || ""; } catch (_) {}

  function el(tag, attrs, children) {
    var node = document.createElement(tag);
    var deferredValue;
    if (attrs) {
      Object.keys(attrs).forEach(function(k) {
        var v = attrs[k];
        if (v === undefined || v === null) return;
        if (k === "className") node.className = v;
        else if (k === "text") node.textContent = String(v);
        else if (k === "value") deferredValue = String(v);
        else if (k === "type") node.type = String(v);
        else if (k === "placeholder") node.placeholder = String(v);
        else if (k.indexOf("on") === 0 && typeof v === "function") node.addEventListener(k.slice(2).toLowerCase(), v);
        else node.setAttribute(k, String(v));
      });
    }
    if (children) {
      children.forEach(function(c) {
        if (!c) return;
        if (typeof c === "string" || typeof c === "number") node.appendChild(document.createTextNode(String(c)));
        else node.appendChild(c);
      });
    }
    if (deferredValue !== undefined) {
      node.value = deferredValue;
    }
    return node;
  }

  function usd(c) { return "$" + (Number(c || 0) / 100).toFixed(2); }
  function hasPerm(p) {
    return state.snapshot && (state.snapshot.viewer_permissions || []).indexOf(p) !== -1;
  }

  async function api(path, opts) {
    opts = opts || {};
    var headers = Object.assign({ "content-type": "application/json" }, opts.headers || {});
    if (state.token) headers["authorization"] = "Bearer " + state.token;
    var res = await fetch("/v1/cms/sites/" + encodeURIComponent(SLUG) + path, {
      method: opts.method || "GET",
      headers: headers,
      body: opts.body ? JSON.stringify(opts.body) : undefined
    });
    var text = await res.text();
    var data = null;
    try { data = JSON.parse(text); } catch (_) { data = text; }
    if (!res.ok) {
      var errMsg = (data && data.error && data.error.message) || ("Request failed (" + res.status + ")");
      throw new Error(errMsg);
    }
    return data;
  }

  async function loadSnapshot() {
    if (!state.token) { state.snapshot = null; render(); return; }
    try {
      state.snapshot = await api("/ops/overview");
      await refreshCartOnly();
      render();
    } catch (e) {
      state.token = "";
      state.snapshot = null;
      try { localStorage.removeItem(TOK_KEY); } catch (_) {}
      state.err = e.message;
      render();
    }
  }

  function makeTable(headers, rows) {
    var thead = el("thead", null, [
      el("tr", null, headers.map(function(h) { return el("th", { text: h }); }))
    ]);
    var tbody = el("tbody", null, rows.map(function(cols) {
      return el("tr", null, cols.map(function(cell) {
        return el("td", null, [typeof cell === "string" ? document.createTextNode(cell) : cell]);
      }));
    }));
    return el("div", { className: "table-wrap" }, [el("table", null, [thead, tbody])]);
  }

__PORTAL_CART_SCRIPT__
__PORTAL_ORDERS_SCRIPT__

  function renderGuestCatalogCard() {
    var allProds = state.publicProducts || [];
    var q = (state.catalogSearch || "").trim().toLowerCase();
    var prods = q ? allProds.filter(function(p) {
      return String(p.title || "").toLowerCase().indexOf(q) !== -1 || String(p.sku || "").toLowerCase().indexOf(q) !== -1 || String(p.category || "").toLowerCase().indexOf(q) !== -1;
    }) : allProds;
    return el("div", { id: "guest-catalog-list", className: "card" }, [
      el("div", { className: "row", style: "margin-bottom:10px;" }, [
        el("h3", { style: "margin:0;", text: "Storefront Catalog (" + prods.length + ")" }),
        el("input", {
          id: "catalog-search",
          type: "search",
          placeholder: "Filter catalog...",
          "aria-label": "Filter storefront catalog",
          style: "max-width:240px;",
          value: state.catalogSearch || "",
          onInput: function(e) { state.catalogSearch = e.target.value; renderCatalogSearchUpdate(); }
        })
      ]),
      prods.length === 0
        ? el("p", { className: "muted", text: allProds.length === 0 ? "No published products available yet." : "No products match your filter." })
        : el("div", { className: "split" }, prods.map(function(p) {
            var activeVars = (p.variants || []).filter(function(v) { return !v.retired && v.active !== false; });
            var selVarId = state.selectedVariants[p.product_id] || (activeVars[0] && activeVars[0].variant_id) || "";
            var selVar = activeVars.find(function(v) { return v.variant_id === selVarId; }) || null;
            var dispPrice = (selVar && selVar.price_cents != null) ? selVar.price_cents : p.price_cents;
            var dispSku = selVar ? selVar.sku : p.sku;
            var cardKids = [
              el("div", { className: "row" }, [el("strong", { text: p.title }), el("span", { className: "badge", text: usd(dispPrice) })]),
              el("div", { className: "muted", text: "SKU: " + dispSku })
            ];
            if (activeVars.length > 0) {
              cardKids.push(el("select", {
                "aria-label": "Variant for " + p.title,
                value: selVarId,
                onChange: function(e) { state.selectedVariants[p.product_id] = e.target.value; render(); }
              }, activeVars.map(function(v) {
                return el("option", { value: v.variant_id, text: v.label + " (" + usd(v.price_cents != null ? v.price_cents : p.price_cents) + ")" });
              })));
            }
            cardKids.push(el("button", {
              type: "button",
              className: "btn",
              text: "+ Cart",
              onClick: function() { void cartAddItem(p.product_id, selVarId || null, 1); }
            }));
            return el("div", { className: "card" }, cardKids);
          }))
    ]);
  }

  function renderAuth() {
    var m = state.authMode;
    var hdr = document.getElementById("hdr-user");
    if (hdr) {
      hdr.replaceChildren(el("a", {
        className: "btn ghost",
        href: "/v1/cms/sites/" + encodeURIComponent(SLUG) + "/preview",
        text: "Back to Site"
      }));
    }

    var modeTabs = [
      ["customer_login", "Customer Sign In"],
      ["customer_register", "Customer Sign Up"],
      ["admin_login", "Staff / Admin RBAC"]
    ].map(function(pair) {
      return el("button", {
        type: "button",
        role: "tab",
        "aria-selected": m === pair[0] ? "true" : "false",
        className: "tab" + (m === pair[0] ? " active" : ""),
        text: pair[1],
        onClick: function() { state.authMode = pair[0]; state.err = ""; state.msg = ""; render(); }
      });
    });

    var nameIn = el("input", { id: "auth-name", placeholder: "Jane Doe" });
    var emailIn = el("input", { id: "auth-email", type: "email", placeholder: "user@example.com" });
    var passIn = el("input", { id: "auth-pass", type: "password", placeholder: "min 8 chars" });

    var boxChildren = [
      el("div", { className: "tabs", role: "tablist", "aria-label": "Portal authentication mode" }, modeTabs),
      el("h2", { style: "margin:0 0 6px;font-size:18px;", text: m === "admin_login" ? "Staff Admin Sign In" : (m === "customer_register" ? "Create Customer Account" : "Customer Portal Sign In") }),
      el("p", { className: "muted", text: m === "admin_login" ? "Role-separated authentication for Site Owners, Ops Admins, Support, Commerce, and Warehouse staff. Customer accounts are blocked here." : "Sign in or register as a customer to place orders, track shipments, open support tickets, and request returns." })
    ];
    if (m === "customer_register") {
      boxChildren.push(el("label", { "for": "auth-name", text: "Full Name" }), nameIn);
    }
    boxChildren.push(
      el("label", { "for": "auth-email", text: "Email" }), emailIn,
      el("label", { "for": "auth-pass", text: "Password (min 8 chars)" }), passIn,
      el("button", {
        type: "button",
        className: "btn",
        disabled: state.isAuthenticating ? "disabled" : null,
        text: state.isAuthenticating ? "Signing In..." : (m === "customer_register" ? "Create Account" : "Sign In"),
        onClick: async function() {
          if (state.isAuthenticating) return;
          state.isAuthenticating = true; state.err = ""; state.msg = ""; render();
          try {
            var data;
            var authHeaders = (typeof guestCartTok === "string" && guestCartTok.length >= 12)
              ? { "x-cart-token": guestCartTok }
              : {};
            if (state.authMode === "customer_register") {
              data = await api("/auth/register", { method: "POST", headers: authHeaders, body: { email: emailIn.value.trim(), display_name: nameIn.value.trim(), password: passIn.value } });
            } else {
              data = await api("/auth/login", { method: "POST", headers: authHeaders, body: { email: emailIn.value.trim(), password: passIn.value, required_portal: state.authMode === "admin_login" ? "admin" : "customer" } });
            }
            state.token = data.token;
            try { localStorage.setItem(TOK_KEY, state.token); } catch (_) {}
            state.isAuthenticating = false; state.authMode = "customer_login"; state.tab = "overview"; state.view = "workspace";
            syncUrlView("workspace");
            await loadSnapshot();
          } catch (e) { state.isAuthenticating = false; state.err = e.message; render(); }
        }
      })
    );
    renderPortalViewShell(el("div", { className: "auth-box" }, boxChildren));
  }

  function renderWorkspace() {
    var s = state.snapshot;
    var u = s.viewer;
    var isStaff = u.account_kind === "staff";
    var hdr = document.getElementById("hdr-user");
    if (hdr) {
      hdr.replaceChildren(
        el("span", { className: "badge " + (isStaff ? "staff" : "customer"), text: u.display_name + " · " + u.role }),
        el("a", { className: "btn ghost", href: "/v1/cms/sites/" + encodeURIComponent(SLUG) + "/preview", text: "Site" }),
        el("button", {
          type: "button",
          className: "btn ghost",
          text: "Sign Out",
          onClick: async function() {
            try { await api("/auth/logout", { method: "POST" }); } catch (_) {}
            state.token = ""; state.snapshot = null;
            state.cart = null; state.promoCode = ""; state.promoDiscountCents = 0; state.promoNote = "";
            try { localStorage.removeItem(TOK_KEY); } catch (_) {}
            await loadPublicShop();
          }
        })
      );
    }

    var tabs = isStaff
      ? [
          { id: "overview", label: "Overview", ok: true },
          { id: "customers", label: "Customers", ok: hasPerm("customers:read") },
          { id: "catalog", label: "Products & Stock", ok: hasPerm("catalog:read") || hasPerm("inventory:read") },
          { id: "orders", label: "Orders & Shipments", ok: hasPerm("orders:read") || hasPerm("fulfillment:ship") },
          { id: "tickets", label: "Support Tickets", ok: hasPerm("tickets:read") },
          { id: "returns", label: "Returns & Refunds", ok: hasPerm("orders:read") || hasPerm("returns:approve") || hasPerm("payments:refund") },
          { id: "tasks", label: "Tasks & Approvals", ok: true },
          { id: "rbac", label: "Users & RBAC", ok: hasPerm("users:read") },
          { id: "audit", label: "Audit Log", ok: hasPerm("audit:read") }
        ].filter(function(t) { return t.ok; })
      : [
          { id: "overview", label: "My Account & Shop" },
          { id: "orders", label: "My Orders (" + s.orders.length + ")" },
          { id: "tickets", label: "Support Tickets (" + s.tickets.length + ")" },
          { id: "returns", label: "Returns (" + s.returns.length + ")" }
        ];
    if (!tabs.some(function(t) { return t.id === state.tab; })) state.tab = "overview";

    var nodes = [
      renderCommerceNavBar(),
      el("div", { className: "tabs", role: "tablist", "aria-label": "Portal sections" }, tabs.map(function(t, idx) {
        return el("button", {
          id: "portal-tab-" + t.id,
          type: "button",
          role: "tab",
          "aria-selected": state.tab === t.id ? "true" : "false",
          className: "tab" + (state.tab === t.id ? " active" : ""),
          text: t.label,
          onClick: function() { state.tab = t.id; state.err = ""; state.msg = ""; render(); },
          onKeyDown: function(e) {
            var nextIdx = null;
            if (e.key === "ArrowRight") nextIdx = (idx + 1) % tabs.length;
            else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + tabs.length) % tabs.length;
            else if (e.key === "Home") nextIdx = 0;
            else if (e.key === "End") nextIdx = tabs.length - 1;
            if (nextIdx !== null) {
              e.preventDefault();
              var nextTab = tabs[nextIdx].id;
              state.tab = nextTab; state.err = ""; state.msg = ""; render();
              var focusEl = document.getElementById("portal-tab-" + nextTab);
              if (focusEl) focusEl.focus();
            }
          }
        });
      }))
    ];
    if (state.err) nodes.push(el("div", { className: "err", role: "alert", text: state.err }));
    if (state.msg) nodes.push(el("div", { className: "ok", role: "status", "aria-live": "polite", text: state.msg }));

    if (state.tab === "overview") {
      var kpis = [
        el("div", { className: "card" }, [el("div", { className: "muted", text: "Boundary" }), el("div", { className: "metric", text: isStaff ? "Staff Admin" : "Customer" }), el("div", { className: "muted", text: "Role: " + u.role })]),
        el("div", { className: "card" }, [el("div", { className: "muted", text: isStaff ? "Total Orders" : "My Orders" }), el("div", { className: "metric", text: String(s.counters.total_orders) }), el("div", { className: "muted", text: "Revenue " + usd(s.counters.total_revenue_cents) })]),
        el("div", { className: "card" }, [el("div", { className: "muted", text: "Open Tickets" }), el("div", { className: "metric", text: String(s.counters.open_tickets) }), el("div", { className: "muted", text: "Pending Returns " + s.counters.pending_returns })])
      ];
      nodes.push(el("div", { className: "grid" }, kpis));
      nodes.push(el("div", { className: "card" }, [
        el("h3", { text: isStaff ? "Catalog & Quick Order" : "Catalog — Place an Order" }),
        el("div", { className: "split" }, s.products.map(function(p) {
          var avail = s.inventory.filter(function(l) { return l.product_id === p.product_id; }).reduce(function(sum, l) { return sum + Math.max(0, l.on_hand - l.reserved - (l.damaged || 0) - (l.quarantined || 0)); }, 0);
          var pubState = p.publish_state || "published";
          var canBuy = avail > 0 && pubState === "published";
          var activeVars = (p.variants || []).filter(function(v) { return !v.retired && v.active !== false; });
          var selVarId = state.selectedVariants[p.product_id] || (activeVars[0] && activeVars[0].variant_id) || "";
          var selVar = activeVars.find(function(v) { return v.variant_id === selVarId; }) || null;
          var dispPrice = (selVar && selVar.price_cents != null) ? selVar.price_cents : p.price_cents;
          var dispSku = selVar ? selVar.sku : p.sku;
          var children = [
            el("div", { className: "row" }, [el("strong", { text: p.title }), el("span", { className: "badge", text: usd(dispPrice) })]),
            el("div", { className: "muted", text: "SKU: " + dispSku + " · Available: " + avail + (pubState !== "published" ? " · " + pubState : "") })
          ];
          if (activeVars.length > 0) {
            children.push(el("select", {
              "aria-label": "Variant for " + p.title,
              value: selVarId,
              onChange: function(e) { state.selectedVariants[p.product_id] = e.target.value; render(); }
            }, activeVars.map(function(v) {
              return el("option", { value: v.variant_id, text: v.label + " (" + usd(v.price_cents != null ? v.price_cents : p.price_cents) + ")" });
            })));
          }
          if (!isStaff || hasPerm("orders:write")) {
            var actions = [
              el("button", {
                type: "button",
                className: "btn",
                disabled: !canBuy ? "disabled" : null,
                text: canBuy ? "Order 1 Unit" : (pubState !== "published" ? "Unavailable" : "Out of Stock"),
                onClick: async function() {
                  if (!canBuy) return;
                  try {
                    var cid = isStaff ? (s.customers[0] && s.customers[0].customer_id) : u.customer_id;
                    if (!cid) throw new Error("Create a customer record first.");
                    await api("/ops/orders", { method: "POST", body: { customer_id: cid, items: [{ product_id: p.product_id, variant_id: selVarId || null, quantity: 1 }] } });
                    state.msg = "Order placed & stock reserved.";
                    await loadSnapshot();
                  } catch (e) { state.err = e.message; render(); }
                }
              })
            ];
            if (!isStaff) {
              actions.push(el("button", {
                type: "button",
                className: "btn ghost",
                disabled: !canBuy ? "disabled" : null,
                text: "+ Cart",
                onClick: function() { if (canBuy) void cartAddItem(p.product_id, selVarId || null, 1); }
              }));
            }
            children.push(el("div", { className: "row" }, actions));
          }
          return el("div", { className: "card" }, children);
        }))
      ]));
      if (!isStaff) {
        nodes.push(renderCartCard());
      }
      var curPwd = el("input", { type: "password", placeholder: "Current password" });
      var newPwd = el("input", { type: "password", placeholder: "New password (min 8 chars)" });
      nodes.push(el("div", { className: "card" }, [
        el("h3", { text: "Security & Password Rotation" }),
        el("div", { className: "row" }, [
          curPwd,
          newPwd,
          el("button", {
            type: "button", className: "btn ghost", text: "Update Password",
            onClick: async function() {
              try {
                await api("/auth/password", { method: "POST", body: { current_password: curPwd.value, new_password: newPwd.value } });
                curPwd.value = ""; newPwd.value = "";
                state.msg = "Password rotated & other sessions revoked.";
                render();
              } catch (e) { state.err = e.message; render(); }
            }
          })
        ])
      ]));
    } else if (state.tab === "customers" && isStaff) {
      var listCard = el("div", { className: "card" }, [
        el("h3", { text: "Customers (" + s.customers.length + ")" }),
        makeTable(["Name", "Email", "Segment"], s.customers.map(function(c) { return [c.name, c.email, c.segment]; }))
      ]);
      var parts = [listCard];
      if (hasPerm("customers:write")) {
        var cn = el("input", { placeholder: "Full Name" });
        var ce = el("input", { type: "email", placeholder: "Email" });
        parts.push(el("div", { className: "card" }, [
          el("h3", { text: "Create Customer" }), cn, ce,
          el("button", {
            type: "button", className: "btn", text: "Save Customer",
            onClick: async function() {
              try {
                await api("/ops/customers", { method: "POST", body: { name: cn.value, email: ce.value, segment: "Enterprise" } });
                state.msg = "Customer saved."; await loadSnapshot();
              } catch (e) { state.err = e.message; render(); }
            }
          })
        ]));
      }
      nodes.push(el("div", { className: "split" }, parts));
    } else if (state.tab === "catalog" && isStaff) {
      nodes.push(el("div", { className: "card" }, [
        el("h3", { text: "Inventory & Warehouses" }),
        makeTable(["SKU", "Product", "Price", "Stock", "Action"], s.products.map(function(p) {
          var lvls = s.inventory.filter(function(l) { return l.product_id === p.product_id; });
          var lvl = lvls.reduce(function(acc, l) { return { on_hand: acc.on_hand + l.on_hand, reserved: acc.reserved + l.reserved }; }, { on_hand: 0, reserved: 0 });
          var act = hasPerm("inventory:adjust")
            ? el("button", {
                type: "button", className: "btn ghost", text: "+10 Restock",
                onClick: async function() {
                  try {
                    await api("/ops/inventory/adjust", { method: "POST", body: { product_id: p.product_id, delta: 10, reason: "Portal restock" } });
                    state.msg = "Inventory updated (+10)."; await loadSnapshot();
                  } catch (e) { state.err = e.message; render(); }
                }
              })
            : "Read-only";
          return [p.sku, p.title, usd(p.price_cents), lvl.on_hand + " hand / " + lvl.reserved + " rsv", act];
        }))
      ]));
    } else if (state.tab === "orders") {
      if (!isStaff) {
        nodes.push(renderRecentOrdersCard(s.orders));
      } else {
        nodes.push(el("div", { className: "card" }, [
          el("h3", { text: "Orders & Fulfillment" }),
          makeTable(["Order", "Total", "Status", "Payment", "Fulfillment", "Inspect"], s.orders.map(function(o) {
            var shp = s.shipments.find(function(sh) { return sh.order_id === o.order_id; });
            var act = shp ? (shp.carrier + " #" + shp.tracking_number)
              : (hasPerm("fulfillment:ship") && o.status !== "fulfilled" && o.status !== "cancelled" && o.status !== "refunded"
                ? el("button", {
                    type: "button", className: "btn ghost", text: "Ship Order",
                    onClick: async function() {
                      try {
                        await api("/ops/orders/" + encodeURIComponent(o.order_id) + "/fulfill", { method: "POST", body: { carrier: "UPS", tracking_number: "1Z-" + Date.now().toString(36).toUpperCase() } });
                        state.msg = "Order shipped."; await loadSnapshot();
                      } catch (e) { state.err = e.message; render(); }
                    }
                  })
                : o.status);
            var trackBtn = el("button", {
              type: "button", className: "btn ghost", text: "Status & Timeline",
              onClick: function() { navigateView("order", { order_id: o.order_id, order_token: o.tracking_token || "" }); }
            });
            return [o.order_id.slice(0, 14), usd(o.total_cents), o.status, o.payment_status, act, trackBtn];
          }))
        ]));
      }
    } else if (state.tab === "tickets") {
      var listBox = el("div", { className: "card" }, [
        el("h3", { text: "Support Tickets (" + s.tickets.length + ")" })
      ].concat(s.tickets.map(function(t) {
        var rIn = el("input", { placeholder: "Write reply..." });
        return el("div", { className: "card" }, [
          el("div", { className: "row" }, [el("strong", { text: t.subject }), el("span", { className: "badge", text: t.status })])
        ].concat(t.messages.map(function(m) {
          return el("div", { className: "muted", text: m.author_name + (m.is_internal ? " (Internal)" : "") + ": " + m.body });
        })).concat([
          el("div", { className: "row" }, [
            rIn,
            el("button", {
              type: "button", className: "btn ghost", text: "Reply",
              onClick: async function() {
                try {
                  await api("/ops/tickets/" + encodeURIComponent(t.ticket_id) + "/messages", { method: "POST", body: { body: rIn.value, is_internal: false } });
                  state.msg = "Reply posted."; await loadSnapshot();
                } catch (e) { state.err = e.message; render(); }
              }
            })
          ])
        ]));
      })));
      var ts = el("input", { placeholder: "Subject", "aria-label": "Ticket subject" });
      var tb = el("textarea", { placeholder: "Issue details", "aria-label": "Issue details" });
      var newBox = el("div", { className: "card" }, [
        el("h3", { text: "Open New Ticket" }), ts, tb,
        el("button", {
          type: "button", className: "btn", text: "Submit Ticket",
          onClick: async function() {
            try {
              var body = { subject: ts.value, order_id: s.orders[0] ? s.orders[0].order_id : null, body: tb.value };
              if (isStaff && s.customers[0]) body.customer_id = s.customers[0].customer_id;
              await api("/ops/tickets", { method: "POST", body: body });
              state.msg = "Ticket created."; await loadSnapshot();
            } catch (e) { state.err = e.message; render(); }
          }
        })
      ]);
      nodes.push(el("div", { className: "split" }, [listBox, newBox]));
    } else if (state.tab === "returns") {
      var retTable = el("div", { className: "card" }, [
        el("h3", { text: "Returns & Refunds" }),
        makeTable(["Return", "Order", "Refund", "Status", "Action"], s.returns.map(function(r) {
          var act = (isStaff && hasPerm("returns:approve") && r.status === "requested")
            ? el("button", {
                type: "button", className: "btn ghost", text: "Approve & Refund",
                onClick: async function(ev) {
                  var b = ev.currentTarget;
                  if (b.dataset.armed !== "1") {
                    b.dataset.armed = "1"; b.dataset.orig = b.textContent; b.textContent = "Confirm Refund?";
                    b.style.borderColor = "#f87171"; b.style.color = "#fecaca";
                    setTimeout(function() { if (b.isConnected && b.dataset.armed === "1") { delete b.dataset.armed; b.textContent = b.dataset.orig || "Approve & Refund"; b.style.borderColor = ""; b.style.color = ""; } }, 3500);
                    return;
                  }
                  delete b.dataset.armed; b.textContent = b.dataset.orig || "Approve & Refund"; b.style.borderColor = ""; b.style.color = "";
                  try {
                    await api("/ops/returns/" + encodeURIComponent(r.return_id) + "/process", { method: "POST", body: { status: "refunded", approve_refund: true } });
                    state.msg = "Return refunded."; await loadSnapshot();
                  } catch (e) { state.err = e.message; render(); }
                }
              })
            : r.status;
          return [r.return_id.slice(0, 12), r.order_id.slice(0, 12), usd(r.refund_amount_cents), r.status, act];
        }))
      ]);
      var retParts = [retTable];
      if (!isStaff && s.orders.length > 0) {
        var rr = el("input", { value: "Damaged box", "aria-label": "Return reason" });
        retParts.push(el("div", { className: "card" }, [
          el("h3", { text: "Request Return" }), rr,
          el("button", {
            type: "button", className: "btn", text: "Submit Return",
            onClick: async function() {
              try {
                await api("/ops/returns", { method: "POST", body: { order_id: s.orders[0].order_id, reason: rr.value, refund_amount_cents: s.orders[0].total_cents, restock: true } });
                state.msg = "Return submitted."; await loadSnapshot();
              } catch (e) { state.err = e.message; render(); }
            }
          })
        ]));
      }
      nodes.push(el("div", { className: "split" }, retParts));
    } else if (state.tab === "tasks" && isStaff) {
      var taskTable = el("div", { className: "card" }, [
        el("h3", { text: "Tasks & Approvals (" + (s.tasks || []).length + ")" }),
        makeTable(["Task", "Target", "Status", "Action"], (s.tasks || []).map(function(t) {
          var act = (hasPerm("tasks:write") && t.status === "open")
            ? el("button", {
                type: "button", className: "btn ghost", text: "Approve",
                onClick: async function() {
                  try {
                    await api("/ops/tasks/" + encodeURIComponent(t.task_id) + "/resolve", { method: "POST", body: { status: "approved" } });
                    state.msg = "Task approved."; await loadSnapshot();
                  } catch (e) { state.err = e.message; render(); }
                }
              })
            : t.status;
          return [t.title, t.target_type + ":" + t.target_id.slice(0, 12), t.status, act];
        }))
      ]);
      var taskParts = [taskTable];
      if (hasPerm("tasks:write")) {
        var tkTitle = el("input", { placeholder: "Task title", "aria-label": "Task title" });
        var tkTarget = el("input", { placeholder: "Target ID (optional)", "aria-label": "Target ID" });
        taskParts.push(el("div", { className: "card" }, [
          el("h3", { text: "Create Approval Item" }), tkTitle, tkTarget,
          el("button", {
            type: "button", className: "btn", text: "Create Task",
            onClick: async function() {
              try {
                await api("/ops/tasks", { method: "POST", body: { kind: "approval", title: tkTitle.value, target_type: "order", target_id: tkTarget.value || "general" } });
                state.msg = "Task created."; await loadSnapshot();
              } catch (e) { state.err = e.message; render(); }
            }
          })
        ]));
      }
      nodes.push(el("div", { className: "split" }, taskParts));
    } else if (state.tab === "rbac" && isStaff) {
      var rbacList = el("div", { className: "card" }, [
        el("h3", { text: "CMS Users vs Admin Roles" }),
        makeTable(["Name", "Email", "Kind", "Role", "Status", "Sessions"], s.users.map(function(usr) {
          var revBtn = hasPerm("users:write")
            ? el("button", {
                type: "button", className: "btn ghost", text: "Revoke",
                onClick: async function(ev) {
                  var b = ev.currentTarget;
                  if (b.dataset.armed !== "1") {
                    b.dataset.armed = "1"; b.dataset.orig = b.textContent; b.textContent = "Confirm Revoke?";
                    b.style.borderColor = "#f87171"; b.style.color = "#fecaca";
                    setTimeout(function() { if (b.isConnected && b.dataset.armed === "1") { delete b.dataset.armed; b.textContent = b.dataset.orig || "Revoke"; b.style.borderColor = ""; b.style.color = ""; } }, 3500);
                    return;
                  }
                  delete b.dataset.armed; b.textContent = b.dataset.orig || "Revoke"; b.style.borderColor = ""; b.style.color = "";
                  try {
                    var res = await api("/ops/users/" + encodeURIComponent(usr.user_id) + "/revoke-sessions", { method: "POST" });
                    state.msg = "Revoked " + (res ? res.revoked_count : 0) + " active session(s)."; render();
                  } catch (e) { state.err = e.message; render(); }
                }
              })
            : "";
          return [usr.display_name, usr.email, usr.account_kind, usr.role, usr.status, revBtn];
        }))
      ]);
      var rbacParts = [rbacList];
      if (hasPerm("roles:assign")) {
        var un = el("input", { placeholder: "Name", "aria-label": "Staff display name" });
        var ue = el("input", { type: "email", placeholder: "Email", "aria-label": "Staff email" });
        var up = el("input", { type: "password", placeholder: "Password", "aria-label": "Staff password" });
        var ur = el("select", { "aria-label": "Staff role" }, [
          el("option", { value: "ops_admin", text: "Ops Admin" }),
          el("option", { value: "support_agent", text: "Support Agent" }),
          el("option", { value: "commerce_manager", text: "Commerce Manager" }),
          el("option", { value: "warehouse_operator", text: "Warehouse Operator" }),
          el("option", { value: "auditor_readonly", text: "Read-Only Auditor" })
        ]);
        rbacParts.push(el("div", { className: "card" }, [
          el("h3", { text: "Provision Staff Account" }), un, ue, up, ur,
          el("button", {
            type: "button", className: "btn", text: "Create Staff User",
            onClick: async function() {
              try {
                await api("/ops/users", { method: "POST", body: { display_name: un.value, email: ue.value, password: up.value, role: ur.value } });
                state.msg = "Staff account created."; await loadSnapshot();
              } catch (e) { state.err = e.message; render(); }
            }
          })
        ]));
      }
      nodes.push(el("div", { className: "split" }, rbacParts));
    } else if (state.tab === "audit" && isStaff) {
      nodes.push(el("div", { className: "card" }, [
        el("h3", { text: "Security & Operations Audit Log" }),
        makeTable(["Actor", "Role", "Action", "Outcome", "Detail"], s.audit_logs.slice(0, 40).map(function(a) {
          return [a.actor_email || "anonymous", a.actor_role || "none", a.action, a.outcome, a.reason || a.target_id || ""];
        }))
      ]));
    }

    document.getElementById("app-root").replaceChildren.apply(document.getElementById("app-root"), nodes);
  }

  function render() {
    var focused = ["shop", "cart", "checkout", "order", "orders", "track"];
    if (!state.token || !state.snapshot) {
      renderAuth();
    } else if (focused.indexOf(state.view) !== -1) {
      renderPortalViewShell(null);
    } else {
      renderWorkspace();
    }
  }

  readUrlParams();
  loadSnapshot();
  loadPublicShop();
  if (state.view === "order" && state.activeOrderId) {
    void loadOrderTracking(state.activeOrderId, { orderToken: state.activeOrderToken, email: state.trackEmail });
  }
})();
</script>
</body>
</html>"##;
