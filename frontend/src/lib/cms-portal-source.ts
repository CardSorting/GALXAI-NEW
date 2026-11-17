// [LAYER: UI]
//! Reusable JSX fragment generator embedding Customer Auth & Staff RBAC Portal into every created CMS app.

import {
  buildCmsCartAndCheckoutJsx,
  buildCmsRecentOrdersSection,
} from "./cms-order-views-source.ts";
import { buildCmsCartSyncSource } from "./cms-cart-sync-source.ts";

export function buildCmsSpaLocaleSource(): string {
  return `interface SiteLocaleOption {
  code: string;
  label: string;
  rtl?: boolean;
}

interface SpaUiLabels {
  search: string;
  find: string;
  close: string;
  more: string;
  menu: string;
  overview: string;
}

const SPA_UI_LABELS: Record<string, SpaUiLabels> = {
  en: { search: "Search pages...", find: "Find", close: "Close", more: "More", menu: "Menu", overview: "Overview" },
  "zh-CN": { search: "搜索页面...", find: "查找", close: "关闭", more: "更多", menu: "菜单", overview: "概览" },
  "ja-JP": { search: "ページを検索...", find: "検索", close: "閉じる", more: "その他", menu: "メニュー", overview: "概要" },
  vi: { search: "Tìm trang...", find: "Tìm", close: "Đóng", more: "Thêm", menu: "Menu", overview: "Tổng quan" },
  id: { search: "Cari halaman...", find: "Cari", close: "Tutup", more: "Lainnya", menu: "Menu", overview: "Ringkasan" },
  "ko-KR": { search: "페이지 검색...", find: "찾기", close: "닫기", more: "더보기", menu: "메뉴", overview: "개요" },
  "es-419": { search: "Buscar páginas...", find: "Buscar", close: "Cerrar", more: "Más", menu: "Menú", overview: "Resumen" },
  "pt-BR": { search: "Buscar páginas...", find: "Buscar", close: "Fechar", more: "Mais", menu: "Menu", overview: "Visão geral" },
  ru: { search: "Поиск страниц...", find: "Найти", close: "Закрыть", more: "Ещё", menu: "Меню", overview: "Обзор" },
  uk: { search: "Пошук сторінок...", find: "Знайти", close: "Закрити", more: "Більше", menu: "Меню", overview: "Огляд" },
  fr: { search: "Rechercher...", find: "Trouver", close: "Fermer", more: "Plus", menu: "Menu", overview: "Aperçu" },
  de: { search: "Seiten suchen...", find: "Suchen", close: "Schließen", more: "Mehr", menu: "Menü", overview: "Übersicht" },
  "zh-TW": { search: "搜尋頁面...", find: "尋找", close: "關閉", more: "更多", menu: "選單", overview: "概覽" },
  hi: { search: "पेज खोजें...", find: "खोजें", close: "बंद करें", more: "अधिक", menu: "मेनू", overview: "अवलोकन" },
  tr: { search: "Sayfalarda ara...", find: "Bul", close: "Kapat", more: "Diğer", menu: "Menü", overview: "Genel Bakış" },
  it: { search: "Cerca pagine...", find: "Cerca", close: "Chiudi", more: "Altro", menu: "Menu", overview: "Panoramica" },
  pl: { search: "Szukaj stron...", find: "Szukaj", close: "Zamknij", more: "Więcej", menu: "Menu", overview: "Przegląd" },
  ar: { search: "ابحث في الصفحات...", find: "بحث", close: "إغلاق", more: "المزيد", menu: "القائمة", overview: "نظرة عامة" },
  ca: { search: "Cerca pàgines...", find: "Cerca", close: "Tanca", more: "Més", menu: "Menú", overview: "Resum" },
};

const SITE_LOCALES: SiteLocaleOption[] = [
  { code: "en", label: "English" },
  { code: "zh-CN", label: "简体中文" },
  { code: "ja-JP", label: "日本語" },
  { code: "vi", label: "Tiếng Việt" },
  { code: "id", label: "Bahasa Indonesia" },
  { code: "ko-KR", label: "한국어" },
  { code: "es-419", label: "Español" },
  { code: "pt-BR", label: "Português" },
  { code: "ru", label: "Русский" },
  { code: "uk", label: "Українська" },
  { code: "fr", label: "Français" },
  { code: "de", label: "Deutsch" },
  { code: "zh-TW", label: "繁體中文" },
  { code: "hi", label: "हिन्दी" },
  { code: "tr", label: "Türkçe" },
  { code: "it", label: "Italiano" },
  { code: "pl", label: "Polski" },
  { code: "ar", label: "العربية", rtl: true },
  { code: "ca", label: "Català" },
];`;
}

export function buildCmsClientPortalTypes(): string {
  return `interface ClientPortalUser {
  email: string;
  display_name: string;
  account_kind: string;
  role: string;
}

interface ClientPortalVariant {
  variant_id: string;
  sku: string;
  label?: string;
  title?: string;
  price_cents: number;
  retired?: boolean;
  stock_qty?: number;
}

interface ClientPortalProduct {
  product_id: string;
  sku: string;
  title: string;
  price_cents: number;
  variants?: ClientPortalVariant[];
}

interface ClientPortalCartItem {
  product_id: string;
  variant_id?: string | null;
  sku: string;
  title: string;
  quantity: number;
  unit_price_cents: number;
}

interface ClientPortalVariantMap {
  [productId: string]: string;
}

interface ClientPortalOrder {
  order_id: string;
  total_cents: number;
  status: string;
  created_at: string;
}
`;
}

export function buildCmsClientPortalSection(): string {
  return `
          <section className="cms-surface border p-6 space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-base font-bold tracking-tight">Account &amp; RBAC Portal</h2>
                <p className="cms-muted text-xs mt-0.5">
                  Customer storefront accounts are isolated from Staff Admin roles. Sign in below or use dedicated Shop, Cart, Track Order, and Recent Orders routes.
                </p>
              </div>
              <div className="flex flex-wrap gap-1.5">
                <button type="button" onClick={() => navigateTo("shop")} className="cms-surface border px-2.5 py-1 text-xs">Shop Catalog</button>
                <button type="button" onClick={() => navigateTo("track")} className="cms-surface border px-2.5 py-1 text-xs">Track Order</button>
                <button type="button" onClick={() => navigateTo("orders")} className="cms-surface border px-2.5 py-1 text-xs">Orders</button>
                {liveSlug && (
                  <a
                    href={"/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/portal"}
                    target="_blank"
                    rel="noreferrer"
                    className="accent-badge rounded-full px-3 py-1 text-xs font-semibold no-underline"
                  >
                    Open Live Admin Portal ↗
                  </a>
                )}
              </div>
            </div>

            {!portalUser ? (
              <div className="space-y-3 max-w-md">
                <div className="flex flex-wrap gap-1.5">
                  <button
                    type="button"
                    onClick={() => { setPortalAuthMode("customer_in"); setPortalErr(""); }}
                    className={portalAuthMode === "customer_in" ? "accent-btn px-3 py-1 text-xs font-semibold" : "cms-surface border px-3 py-1 text-xs"}
                  >
                    Customer Sign In
                  </button>
                  <button
                    type="button"
                    onClick={() => { setPortalAuthMode("customer_up"); setPortalErr(""); }}
                    className={portalAuthMode === "customer_up" ? "accent-btn px-3 py-1 text-xs font-semibold" : "cms-surface border px-3 py-1 text-xs"}
                  >
                    Customer Sign Up
                  </button>
                  <button
                    type="button"
                    onClick={() => { setPortalAuthMode("admin_in"); setPortalErr(""); }}
                    className={portalAuthMode === "admin_in" ? "accent-btn px-3 py-1 text-xs font-semibold" : "cms-surface border px-3 py-1 text-xs"}
                  >
                    Staff / Admin RBAC
                  </button>
                </div>
                {portalAuthMode === "customer_up" && (
                  <input
                    type="text"
                    value={portalName}
                    onChange={(e: React.ChangeEvent<HTMLInputElement>) => setPortalName(e.target.value)}
                    placeholder="Full name"
                    className="cms-surface w-full border px-3 py-2 text-xs"
                  />
                )}
                <input
                  type="email"
                  value={portalEmail}
                  onChange={(e: React.ChangeEvent<HTMLInputElement>) => setPortalEmail(e.target.value)}
                  placeholder="Email address"
                  className="cms-surface w-full border px-3 py-2 text-xs"
                />
                <input
                  type="password"
                  value={portalPass}
                  onChange={(e: React.ChangeEvent<HTMLInputElement>) => setPortalPass(e.target.value)}
                  placeholder="Password (min 8 chars)"
                  className="cms-surface w-full border px-3 py-2 text-xs"
                />
                <button
                  type="button"
                  onClick={() => void submitPortalAuth()}
                  className="accent-btn px-4 py-2 text-xs font-semibold"
                >
                  {portalAuthMode === "customer_up"
                    ? "Create Customer Account"
                    : portalAuthMode === "admin_in"
                      ? "Sign In to Staff Portal"
                      : "Sign In as Customer"}
                </button>
              </div>
            ) : (
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-current/10 pb-3">
                <div className="space-y-0.5">
                  <div className="text-sm font-semibold">{portalUser.display_name} ({portalUser.email})</div>
                  <div className="flex items-center gap-2 text-xs">
                    <span className="accent-badge rounded-full px-2 py-0.5 text-[10px] font-semibold">
                      {portalUser.account_kind === "staff" ? "Staff Admin RBAC" : "Customer Member"} · {portalUser.role}
                    </span>
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => void signOutPortal()}
                  className="cms-surface border px-3 py-1 text-xs"
                >
                  Sign Out
                </button>
              </div>
            )}

            <div className="space-y-4">
              {(portalErr || portalMsg) && (
                <div className="flex flex-wrap items-center justify-between gap-2">
                  {portalErr && <p role="alert" className="text-xs text-rose-500 font-medium">{portalErr}</p>}
                  {portalMsg && <p role="status" className="text-xs text-emerald-600 dark:text-emerald-400 font-medium">{portalMsg}</p>}
                </div>
              )}

              <div className="space-y-2">
                <div className="text-xs font-semibold uppercase tracking-wider cms-muted">Storefront Catalog</div>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  {portalProducts.map((prod: ClientPortalProduct) => {
                    const variants = Array.isArray(prod.variants) ? prod.variants.filter((v: ClientPortalVariant) => !v.retired) : [];
                    const selectedVarId = portalSelectedVariants[prod.product_id] || "";
                    const activeVar = variants.find((v: ClientPortalVariant) => v.variant_id === selectedVarId) || null;
                    const displayPrice = activeVar ? activeVar.price_cents : prod.price_cents;
                    const displaySku = activeVar ? activeVar.sku : prod.sku;
                    return (
                      <div key={prod.product_id} className="cms-surface border p-3 flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                        <div className="space-y-1">
                          <div className="text-xs font-semibold">{prod.title}</div>
                          <div className="cms-muted font-mono text-[10px]">{displaySku} · {"$" + (displayPrice / 100).toFixed(2)}</div>
                          {variants.length > 0 && (
                            <select
                              aria-label={"Variant for " + prod.title}
                              value={selectedVarId}
                              onChange={(e: React.ChangeEvent<HTMLSelectElement>) =>
                                setPortalSelectedVariants((prev: ClientPortalVariantMap) => ({ ...prev, [prod.product_id]: e.target.value }))
                              }
                              className="cms-surface border px-2 py-1 text-[11px]"
                            >
                              <option value="">Default ({"$" + (prod.price_cents / 100).toFixed(2)})</option>
                              {variants.map((v: ClientPortalVariant) => (
                                <option key={v.variant_id} value={v.variant_id}>
                                  {(v.label || v.title || v.sku)} · {"$" + (v.price_cents / 100).toFixed(2)}
                                </option>
                              ))}
                            </select>
                          )}
                        </div>
                        <div className="flex gap-1.5 shrink-0">
                          <button
                            type="button"
                            onClick={() => void addToPortalCart(prod)}
                            className="cms-surface border px-2.5 py-1 text-[11px] font-medium"
                          >
                            + Cart
                          </button>
                          {portalUser && (
                            <button
                              type="button"
                              onClick={() => void placePortalOrder(prod)}
                              className="accent-btn px-2.5 py-1 text-[11px] font-semibold"
                            >
                              Order
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>

              ${buildCmsCartAndCheckoutJsx(true)}

              {mergedOrdersList.length > 0 && (
                ${buildCmsRecentOrdersSection()}
              )}

              {portalUser && portalUser.account_kind === "staff" && (
                <div className="cms-surface border p-3 text-xs space-y-1">
                  <div className="font-semibold">Staff Admin Privileges Active</div>
                  <p className="cms-muted">
                    {"Signed in with staff role (" + portalUser.role + "). " + (liveSlug ? "Use Open Live Admin Portal above for full Customer, Inventory, Shipment, Support, Refund & RBAC controls." : "Publish this site to connect live multi-tenant RBAC persistence.")}
                  </p>
                </div>
              )}
            </div>
          </section>`;
}

export function buildCmsDedicatedCommerceSections(): string {
  return `
          <section className="cms-surface border p-6 space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-lg font-bold tracking-tight">
                  {activeSlug === "checkout" ? "Checkout" : activeSlug === "cart" ? "Shopping Cart" : "Storefront Catalog"}
                </h2>
                <p className="cms-muted text-xs">
                  {activeSlug === "checkout" ? "Confirm delivery speed, payment method, and order totals." : "Browse products, manage cart items, and checkout in seconds."}
                </p>
              </div>
              <div className="flex flex-wrap gap-2">
                <button type="button" onClick={() => navigateTo("shop")} className={activeSlug === "shop" ? "accent-btn px-3 py-1 text-xs font-semibold" : "cms-surface border px-3 py-1 text-xs"}>Catalog</button>
                <button type="button" onClick={() => navigateTo("cart")} className={activeSlug === "cart" ? "accent-btn px-3 py-1 text-xs font-semibold" : "cms-surface border px-3 py-1 text-xs"}>{"Cart (" + totalCartCount + ")"}</button>
                <button type="button" onClick={() => navigateTo("checkout")} className={activeSlug === "checkout" ? "accent-btn px-3 py-1 text-xs font-semibold" : "cms-surface border px-3 py-1 text-xs"}>Checkout</button>
                <button type="button" onClick={() => navigateTo("track")} className="cms-surface border px-3 py-1 text-xs">Track Order</button>
              </div>
            </div>
            {(portalErr || portalMsg) && (
              <div className="space-y-1">
                {portalErr && <p role="alert" className="text-xs text-rose-500 font-medium">{portalErr}</p>}
                {portalMsg && <p role="status" className="text-xs text-emerald-600 dark:text-emerald-400 font-medium">{portalMsg}</p>}
              </div>
            )}
            {activeSlug === "shop" && (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {portalProducts.map((prod: ClientPortalProduct) => {
                  const variants = Array.isArray(prod.variants) ? prod.variants.filter((v: ClientPortalVariant) => !v.retired) : [];
                  const selectedVarId = portalSelectedVariants[prod.product_id] || "";
                  const activeVar = variants.find((v: ClientPortalVariant) => v.variant_id === selectedVarId) || null;
                  const displayPrice = activeVar ? activeVar.price_cents : prod.price_cents;
                  const displaySku = activeVar ? activeVar.sku : prod.sku;
                  return (
                    <div key={prod.product_id} className="cms-surface border p-3.5 flex items-center justify-between gap-2">
                      <div>
                        <div className="text-xs font-semibold">{prod.title}</div>
                        <div className="cms-muted font-mono text-[10px]">{displaySku + " · $" + (displayPrice / 100).toFixed(2)}</div>
                      </div>
                      <button type="button" onClick={() => void addToPortalCart(prod)} className="accent-btn px-3 py-1 text-[11px] font-semibold">+ Cart</button>
                    </div>
                  );
                })}
              </div>
            )}
            {portalCartItems.length === 0 && (
              <div className="cms-surface border p-5 text-xs space-y-2">
                <p className="cms-muted">Your cart is currently empty.</p>
                <div className="flex gap-2">
                  <button type="button" onClick={() => navigateTo("shop")} className="accent-btn px-3 py-1.5 text-xs font-semibold">Browse Products</button>
                  <button type="button" onClick={() => navigateTo("orders")} className="cms-surface border px-3 py-1.5 text-xs">Recent Orders</button>
                </div>
              </div>
            )}
            ${buildCmsCartAndCheckoutJsx(true)}
          </section>`;
}

export function buildCmsPortalRuntimeSource(): string {
  return `  const portalTokenKey = "galxai_client_portal_tok_" + (liveSlug || "preview");
  const [portalToken, setPortalToken] = useState<string>(() => {
    try { return localStorage.getItem(portalTokenKey) || ""; } catch { return ""; }
  });
  const [portalUser, setPortalUser] = useState<ClientPortalUser | null>(null);
  const [portalAuthMode, setPortalAuthMode] = useState<string>("customer_in");
  const [portalName, setPortalName] = useState<string>("");
  const [portalEmail, setPortalEmail] = useState<string>("");
  const [portalPass, setPortalPass] = useState<string>("");
  const [portalErr, setPortalErr] = useState<string>("");
  const [portalMsg, setPortalMsg] = useState<string>("");
  const [portalProducts, setPortalProducts] = useState<ClientPortalProduct[]>([
    { product_id: "prod_core_pro", sku: "ZN-PRO-01", title: "Pro Workspace License", price_cents: 4900 },
    { product_id: "prod_hardware_key", sku: "ZN-KEY-02", title: "NFC Titanium Pass", price_cents: 7900 },
  ]);
  const [portalOrders, setPortalOrders] = useState<ClientPortalOrder[]>([]);
  const [portalCartItems, setPortalCartItems] = useState<ClientPortalCartItem[]>([]);
  const [portalSelectedVariants, setPortalSelectedVariants] = useState<ClientPortalVariantMap>({});
  const [portalPromoCode, setPortalPromoCode] = useState<string>("");
  const [portalPromoNote, setPortalPromoNote] = useState<string>("");
  const [portalPromoDiscountCents, setPortalPromoDiscountCents] = useState<number>(0);
  const [portalGuestEmail, setPortalGuestEmail] = useState<string>("");
  const portalCartKey = "galxai_client_cart_tok_" + (liveSlug || "preview");
  const [guestCartId] = useState<string>(() => {
    try {
      const existing = localStorage.getItem(portalCartKey);
      if (existing) return existing;
      const fresh = "guest_" + (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
        ? crypto.randomUUID().replace(/-/g, "")
        : Date.now().toString(36) + Math.random().toString(36).slice(2, 10));
      localStorage.setItem(portalCartKey, fresh);
      return fresh;
    } catch {
      return "guest_" + Date.now().toString(36);
    }
  });
${buildCmsCartSyncSource()}

  const hydratePortalCart = async (tokOverride: string) => {
    if (!liveSlug) return;
    try {
      const tok = tokOverride || "";
      const headers: Record<string, string> = { "x-cart-token": guestCartId };
      if (tok) headers["x-portal-token"] = tok;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/cart", { headers });
      if (!res.ok) return;
      const data = await res.json();
      if (data && Array.isArray(data.items)) {
        if (data.items.length === 0) {
          const restored = await syncLocalCartBackupIfEmpty(tok);
          if (restored && restored.length > 0) { setPortalCartItems(restored); return; }
        }
        setPortalCartItems(data.items);
        saveLocalCartBackup(data.items, portalPromoCode);
      }
    } catch {}
  };

  const hydratePortalOverview = async (tok: string) => {
    if (!liveSlug || !tok) return;
    try {
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/overview", {
        headers: { "x-portal-token": tok },
      });
      if (res.status === 401 || res.status === 403) {
        setPortalToken("");
        setPortalUser(null);
        setPortalOrders([]);
        try { localStorage.removeItem(portalTokenKey); } catch {}
        return;
      }
      if (!res.ok) return;
      const snap = await res.json();
      if (snap && snap.viewer) setPortalUser(snap.viewer);
      if (snap && Array.isArray(snap.products) && snap.products.length > 0) setPortalProducts(snap.products);
      if (snap && Array.isArray(snap.orders)) setPortalOrders(snap.orders);
    } catch {}
  };

  useEffect(() => {
    if (!liveSlug) return;
    void hydratePortalCart(portalToken);
    if (portalToken && !portalUser) {
      void hydratePortalOverview(portalToken);
      return;
    }
    void fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/catalog")
      .then((r) => (r.ok ? r.json() : null))
      .then((prods) => {
        if (Array.isArray(prods) && prods.length > 0) setPortalProducts(prods);
      })
      .catch(() => {});
  }, [liveSlug, portalToken]);

  const signOutPortal = async () => {
    if (liveSlug && portalToken) {
      await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/auth/logout", {
        method: "POST",
        headers: { "x-portal-token": portalToken },
      }).catch(() => {});
    }
    setPortalUser(null);
    setPortalToken("");
    setPortalOrders([]);
    setPortalCartItems([]);
    saveLocalCartBackup([], "");
    try { localStorage.removeItem(portalTokenKey); } catch {}
    if (liveSlug) void hydratePortalCart("");
  };

  const submitPortalAuth = async () => {
    setPortalErr("");
    if (portalPass.length < 8) {
      setPortalErr("Password must be at least 8 characters.");
      return;
    }
    if (liveSlug) {
      try {
        const ep = portalAuthMode === "customer_up" ? "/auth/register" : "/auth/login";
        const body = portalAuthMode === "customer_up"
          ? { display_name: portalName, email: portalEmail, password: portalPass }
          : { email: portalEmail, password: portalPass, required_portal: portalAuthMode === "admin_in" ? "admin" : "customer" };
        const authHeaders: Record<string, string> = {
          "content-type": "application/json",
          "x-cart-token": guestCartId,
        };
        const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + ep, {
          method: "POST",
          headers: authHeaders,
          body: JSON.stringify(body),
        });
        const data = await res.json();
        if (!res.ok) {
          setPortalErr((data && data.error && data.error.message) || "Authentication failed.");
          return;
        }
        setPortalToken(data.token);
        setPortalUser(data.user);
        try { localStorage.setItem(portalTokenKey, data.token); } catch {}
        void hydratePortalOverview(data.token);
        void hydratePortalCart(data.token);
        return;
      } catch (e) {
        setPortalErr("Network error during authentication.");
        return;
      }
    }
    if (portalAuthMode === "admin_in" && portalEmail.toLowerCase().includes("customer")) {
      setPortalErr("Customer accounts cannot sign in to Staff Admin RBAC.");
      return;
    }
    const mockKind = portalAuthMode === "admin_in" ? "staff" : "customer";
    const mockRole = portalAuthMode === "admin_in" ? "ops_admin" : "customer_standard";
    setPortalUser({ email: portalEmail, display_name: portalName || portalEmail.split("@")[0] || "User", account_kind: mockKind, role: mockRole });
  };

  const addToPortalCart = async (prod: ClientPortalProduct) => {
    setPortalErr("");
    setPortalMsg("");
    const selectedVarId = portalSelectedVariants[prod.product_id] || "";
    const variants = Array.isArray(prod.variants) ? prod.variants.filter((v) => !v.retired) : [];
    const activeVar = variants.find((v) => v.variant_id === selectedVarId) || null;
    const activeVarName = activeVar ? (activeVar.label || activeVar.title || activeVar.sku) : "";
    if (liveSlug) {
      const headers: Record<string, string> = { "content-type": "application/json", "x-cart-token": guestCartId };
      if (portalToken) headers["x-portal-token"] = portalToken;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/cart/items", {
        method: "POST",
        headers,
        body: JSON.stringify({
          product_id: prod.product_id,
          variant_id: selectedVarId || undefined,
          quantity: 1,
        }),
      });
      const cartData = await res.json().catch(() => null);
      if (res.ok && cartData && Array.isArray(cartData.items)) {
        setPortalCartItems(cartData.items);
        saveLocalCartBackup(cartData.items, portalPromoCode);
        setPortalMsg("Added " + (activeVar ? prod.title + " (" + activeVarName + ")" : prod.title) + " to cart.");
        return;
      }
      setPortalErr((cartData && cartData.error && cartData.error.message) || "Unable to add item to cart (" + res.status + ").");
      return;
    }
    const lineTitle = activeVar ? prod.title + " (" + activeVarName + ")" : prod.title;
    const lineSku = activeVar ? activeVar.sku : prod.sku;
    const linePrice = activeVar ? activeVar.price_cents : prod.price_cents;
    setPortalCartItems((prev) => {
      const idx = prev.findIndex((i) => i.product_id === prod.product_id && (i.variant_id || "") === selectedVarId);
      if (idx >= 0) {
        return prev.map((i, k) => (k === idx ? { ...i, quantity: i.quantity + 1 } : i));
      }
      return [...prev, { product_id: prod.product_id, variant_id: selectedVarId || null, sku: lineSku, title: lineTitle, quantity: 1, unit_price_cents: linePrice }];
    });
    setPortalMsg("Added " + lineTitle + " to cart.");
  };

  const updatePortalCartQty = async (item: ClientPortalCartItem, nextQty: number) => {
    setPortalErr("");
    setPortalMsg("");
    setPortalPromoDiscountCents(0);
    setPortalPromoNote("");
    const clamped = Math.max(0, Math.min(999, Math.floor(nextQty)));
    if (clamped === 0) {
      await removeFromPortalCart(item);
      return;
    }
    if (liveSlug) {
      const headers: Record<string, string> = { "content-type": "application/json", "x-cart-token": guestCartId };
      if (portalToken) headers["x-portal-token"] = portalToken;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/cart/items/" + encodeURIComponent(item.product_id), {
        method: "PATCH",
        headers,
        body: JSON.stringify({ variant_id: item.variant_id || undefined, quantity: clamped }),
      });
      const cartData = await res.json().catch(() => null);
      if (res.ok && cartData && Array.isArray(cartData.items)) {
        setPortalCartItems(cartData.items);
        saveLocalCartBackup(cartData.items, portalPromoCode);
        setPortalMsg("Updated quantity for " + item.title + ".");
        return;
      }
      setPortalErr((cartData && cartData.error && cartData.error.message) || "Unable to update quantity (" + res.status + ").");
      return;
    }
    setPortalCartItems((prev) =>
      prev.map((i) =>
        i.product_id === item.product_id && (i.variant_id || "") === (item.variant_id || "")
          ? { ...i, quantity: clamped }
          : i
      )
    );
    setPortalMsg("Updated quantity for " + item.title + ".");
  };

  const removeFromPortalCart = async (item: ClientPortalCartItem) => {
    setPortalErr("");
    setPortalMsg("");
    setPortalPromoDiscountCents(0);
    setPortalPromoNote("");
    if (liveSlug) {
      const headers: Record<string, string> = { "x-cart-token": guestCartId };
      if (portalToken) headers["x-portal-token"] = portalToken;
      const qs = item.variant_id ? ("?variant_id=" + encodeURIComponent(item.variant_id)) : "";
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/cart/items/" + encodeURIComponent(item.product_id) + qs, {
        method: "DELETE",
        headers,
      });
      const cartData = await res.json().catch(() => null);
      if (res.ok && cartData && Array.isArray(cartData.items)) {
        setPortalCartItems(cartData.items);
        saveLocalCartBackup(cartData.items, portalPromoCode);
        setPortalMsg("Removed " + item.title + " from cart.");
        return;
      }
      setPortalErr((cartData && cartData.error && cartData.error.message) || "Unable to remove item (" + res.status + ").");
      return;
    }
    setPortalCartItems((prev) =>
      prev.filter((i) => !(i.product_id === item.product_id && (i.variant_id || "") === (item.variant_id || "")))
    );
    setPortalMsg("Removed " + item.title + " from cart.");
  };

  const validatePortalPromo = async () => {
    setPortalErr("");
    setPortalPromoNote("");
    setPortalPromoDiscountCents(0);
    const code = portalPromoCode.trim();
    if (!code) return;
    const subtotal = portalCartItems.reduce((s, i) => s + i.unit_price_cents * i.quantity, 0);
    if (liveSlug) {
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/promotions/validate", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ code, subtotal_cents: subtotal }),
      });
      const data = await res.json().catch(() => null);
      if (!res.ok) {
        setPortalErr((data && data.error && data.error.message) || "Invalid or inapplicable promo code (" + res.status + ").");
        return;
      }
      if (data && data.valid) {
        const disc = Number(data.discount_cents || 0);
        setPortalPromoDiscountCents(disc);
        setPortalPromoNote("Applied " + code.toUpperCase() + ": -$" + (disc / 100).toFixed(2));
        return;
      }
      setPortalErr((data && data.reason) || "Promo code is not valid for this cart.");
      return;
    }
    const upper = code.toUpperCase();
    if (upper === "WELCOME10") {
      const disc = Math.floor(subtotal * 0.10);
      setPortalPromoDiscountCents(disc);
      setPortalPromoNote("Preview promo WELCOME10 applied: -$" + (disc / 100).toFixed(2));
      return;
    }
    if (upper === "BETA20") {
      if (subtotal < 3000) {
        setPortalErr("BETA20 requires at least $30.00 subtotal.");
        return;
      }
      const disc = Math.floor(subtotal * 0.20);
      setPortalPromoDiscountCents(disc);
      setPortalPromoNote("Preview promo BETA20 applied: -$" + (disc / 100).toFixed(2));
      return;
    }
    setPortalErr("Unrecognized promo code in preview mode (try WELCOME10 or BETA20, or publish site).");
  };

  const checkoutPortalCart = async () => {
    if (portalCartItems.length === 0) return;
    setPortalErr("");
    setPortalMsg("");
    const shipCents = shippingMethod === "express" ? 1200 : 0;
    const hasAddr = Boolean(shippingAddress.line1.trim() || shippingAddress.city.trim());
    const addrPayload = hasAddr ? {
      label: shippingAddress.label.trim() || "Primary",
      line1: shippingAddress.line1.trim() || "Unspecified",
      city: shippingAddress.city.trim() || "Online",
      country: shippingAddress.country.trim() || "US",
      postal_code: shippingAddress.postal_code.trim() || "00000",
    } : undefined;
    if (liveSlug) {
      const headers: Record<string, string> = { "content-type": "application/json", "x-cart-token": guestCartId };
      if (portalToken) headers["x-portal-token"] = portalToken;
      const guestEmail = !portalUser && portalGuestEmail.trim() ? portalGuestEmail.trim() : undefined;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/cart/checkout", {
        method: "POST",
        headers,
        body: JSON.stringify({
          guest_email: guestEmail,
          promo_code: portalPromoCode.trim() || undefined,
          shipping_cents: shipCents,
          payment_method: paymentMethod || "card",
          shipping_address: addrPayload,
          idempotency_key: "chk_" + Date.now().toString(36),
        }),
      });
      const data = await res.json().catch(() => null);
      if (res.ok) {
        const ord = data && (data.order || (data.order_id ? data : null));
        if (ord) {
          setPortalOrders((prev: ClientPortalOrder[]) => [ord, ...prev]);
          rememberRecentOrder(ord);
        }
        setPortalCartItems([]);
        saveLocalCartBackup([], "");
        setPortalPromoCode("");
        setPortalPromoNote("");
        setPortalPromoDiscountCents(0);
        setPortalMsg(ord ? ("Order " + ord.order_id + " confirmed.") : "Order confirmed.");
        if (ord && ord.order_id) {
          navigateTo("orders/" + encodeURIComponent(ord.order_id) + (ord.tracking_token ? ("?token=" + encodeURIComponent(ord.tracking_token)) : ""));
        }
        return;
      }
      setPortalErr((data && data.error && data.error.message) || "Checkout failed (" + res.status + ").");
      return;
    }
    const subtotal = portalCartItems.reduce((s, i) => s + i.unit_price_cents * i.quantity, 0);
    const discount = Math.min(portalPromoDiscountCents, subtotal);
    const netSub = Math.max(0, subtotal - discount);
    const tax = netSub > 0 ? Math.floor((netSub * 825 + 5000) / 10000) : 0;
    const total = netSub + shipCents + tax;
    const mockOrd = {
      order_id: "ord_preview_" + Date.now().toString(36),
      items: portalCartItems.map((i) => ({ ...i, line_total_cents: i.unit_price_cents * i.quantity })),
      subtotal_cents: subtotal,
      discount_cents: discount,
      shipping_cents: shipCents,
      tax_cents: tax,
      total_cents: total,
      shipping_address: addrPayload,
      status: "confirmed",
      created_at: new Date().toISOString(),
    };
    setPortalOrders((prev: ClientPortalOrder[]) => [mockOrd, ...prev]);
    rememberRecentOrder(mockOrd);
    setPortalCartItems([]);
    saveLocalCartBackup([], "");
    setPortalPromoCode("");
    setPortalPromoNote("");
    setPortalPromoDiscountCents(0);
    setPortalMsg("Order " + mockOrd.order_id + " placed in preview.");
    navigateTo("orders/" + encodeURIComponent(mockOrd.order_id));
  };

  const placePortalOrder = async (prod: ClientPortalProduct) => {
    setPortalErr("");
    setPortalMsg("");
    const variants = Array.isArray(prod.variants) ? prod.variants : [];
    const selectedVarId = portalSelectedVariants[prod.product_id] || "";
    const activeVar = variants.find((v: ClientPortalVariant) => v.variant_id === selectedVarId) || null;
    if (liveSlug && portalToken) {
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/orders", {
        method: "POST",
        headers: { "content-type": "application/json", "x-portal-token": portalToken },
        body: JSON.stringify({ items: [{ product_id: prod.product_id, variant_id: selectedVarId || undefined, quantity: 1 }] }),
      });
      const ord = await res.json().catch(() => null);
      if (res.ok && ord) {
        setPortalOrders((prev: ClientPortalOrder[]) => [ord, ...prev]);
        rememberRecentOrder(ord);
        setPortalMsg("Order placed for " + prod.title + ".");
        navigateTo("orders/" + encodeURIComponent(ord.order_id) + (ord.tracking_token ? ("?token=" + encodeURIComponent(ord.tracking_token)) : ""));
        return;
      }
      setPortalErr((ord && ord.error && ord.error.message) || "Order failed.");
      return;
    }
    setPortalOrders((prev: ClientPortalOrder[]) => [
      { order_id: "ord_preview_" + Date.now().toString(36), total_cents: activeVar ? activeVar.price_cents : prod.price_cents, status: "confirmed", created_at: new Date().toISOString() },
      ...prev,
    ]);
    setPortalMsg("Preview order placed for " + prod.title + ".");
  };`;
}
