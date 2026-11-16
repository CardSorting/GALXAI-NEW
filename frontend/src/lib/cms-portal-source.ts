// [LAYER: UI]
//! Reusable JSX fragment generator embedding Customer Auth & Staff RBAC Portal into every created CMS app.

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

interface ClientPortalProduct {
  product_id: string;
  sku: string;
  title: string;
  price_cents: number;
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
                  Customer storefront accounts are isolated from Staff Admin roles. Sign in below or open the full site Portal.
                </p>
              </div>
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
                {portalErr && <p role="alert" className="text-xs text-rose-500 font-medium">{portalErr}</p>}
                {portalMsg && <p role="status" className="text-xs text-emerald-500 font-medium">{portalMsg}</p>}
              </div>
            ) : (
              <div className="space-y-4">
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

                <div className="flex flex-wrap items-center justify-between gap-2">
                  {portalErr && <p role="alert" className="text-xs text-rose-500 font-medium">{portalErr}</p>}
                  {portalMsg && <p role="status" className="text-xs text-emerald-600 dark:text-emerald-400 font-medium">{portalMsg}</p>}
                </div>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  {portalProducts.map((prod: ClientPortalProduct) => (
                    <div key={prod.product_id} className="cms-surface border p-3 flex items-center justify-between gap-2">
                      <div>
                        <div className="text-xs font-semibold">{prod.title}</div>
                        <div className="cms-muted font-mono text-[10px]">{prod.sku} · {"$" + (prod.price_cents / 100).toFixed(2)}</div>
                      </div>
                      <div className="flex gap-1.5">
                        <button
                          type="button"
                          onClick={() => void addToPortalCart(prod)}
                          className="cms-surface border px-2 py-1 text-[11px] font-medium"
                        >
                          + Cart
                        </button>
                        <button
                          type="button"
                          onClick={() => void placePortalOrder(prod)}
                          className="accent-btn px-2.5 py-1 text-[11px] font-semibold"
                        >
                          Order
                        </button>
                      </div>
                    </div>
                  ))}
                </div>

                {portalCartItems.length > 0 && (
                  <div className="cms-surface border p-3 space-y-2 text-xs">
                    <div className="flex items-center justify-between font-semibold">
                      <span>Shopping Cart ({portalCartItems.reduce((s: number, i: { quantity: number }) => s + i.quantity, 0)} items)</span>
                      <span>{"$" + (portalCartItems.reduce((s: number, i: { unit_price_cents: number; quantity: number }) => s + i.unit_price_cents * i.quantity, 0) / 100).toFixed(2)}</span>
                    </div>
                    <div className="flex flex-wrap gap-2">
                      <input
                        type="text"
                        value={portalPromoCode}
                        onChange={(e: React.ChangeEvent<HTMLInputElement>) => setPortalPromoCode(e.target.value)}
                        placeholder="Promo code (e.g. WELCOME10)"
                        className="cms-surface border px-2 py-1 text-xs flex-1 min-w-[140px]"
                      />
                      <button type="button" onClick={() => void validatePortalPromo()} className="cms-surface border px-2.5 py-1 text-xs">
                        Apply Promo
                      </button>
                      <button type="button" onClick={() => void checkoutPortalCart()} className="accent-btn px-3 py-1 text-xs font-semibold">
                        Checkout Cart
                      </button>
                    </div>
                    {portalPromoNote && <div className="cms-muted text-[11px]">{portalPromoNote}</div>}
                  </div>
                )}

                {portalOrders.length > 0 && (
                  <div className="space-y-1.5">
                    <div className="text-xs font-semibold uppercase tracking-wider cms-muted">Recent Orders ({portalOrders.length})</div>
                    {portalOrders.map((ord: ClientPortalOrder) => (
                      <div key={ord.order_id} className="cms-surface border px-3 py-2 flex items-center justify-between text-xs">
                        <span className="font-mono">{ord.order_id.slice(0, 14)}</span>
                        <span>{"$" + (ord.total_cents / 100).toFixed(2)}</span>
                        <span className="accent-badge rounded-full px-2 py-0.5 text-[10px]">{ord.status}</span>
                      </div>
                    ))}
                  </div>
                )}

                {portalUser.account_kind === "staff" && (
                  <div className="cms-surface border p-3 text-xs space-y-1">
                    <div className="font-semibold">Staff Admin Privileges Active</div>
                    <p className="cms-muted">
                      {"Signed in with staff role (" + portalUser.role + "). " + (liveSlug ? "Use Open Live Admin Portal above for full Customer, Inventory, Shipment, Support, Refund & RBAC controls." : "Publish this site to connect live multi-tenant RBAC persistence.")}
                    </p>
                  </div>
                )}
              </div>
            )}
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
  const [portalCartItems, setPortalCartItems] = useState<{ product_id: string; sku: string; title: string; quantity: number; unit_price_cents: number }[]>([]);
  const [portalPromoCode, setPortalPromoCode] = useState<string>("");
  const [portalPromoNote, setPortalPromoNote] = useState<string>("");
  const [guestCartId] = useState<string>(() =>
    "guest_" + (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? crypto.randomUUID().replace(/-/g, "")
      : Date.now().toString(36) + Math.random().toString(36).slice(2, 10))
  );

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
    try { localStorage.removeItem(portalTokenKey); } catch {}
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
        const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + ep, {
          method: "POST",
          headers: { "content-type": "application/json" },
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
    if (liveSlug) {
      const headers: Record<string, string> = { "content-type": "application/json", "x-cart-token": guestCartId };
      if (portalToken) headers["x-portal-token"] = portalToken;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/cart/items", {
        method: "POST",
        headers,
        body: JSON.stringify({ product_id: prod.product_id, quantity: 1 }),
      });
      const cartData = await res.json().catch(() => null);
      if (res.ok && cartData && Array.isArray(cartData.items)) {
        setPortalCartItems(cartData.items);
        setPortalMsg("Added " + prod.title + " to cart.");
        return;
      }
      setPortalErr((cartData && cartData.error && cartData.error.message) || "Unable to add item to cart (" + res.status + ").");
      return;
    }
    setPortalCartItems((prev) => {
      const idx = prev.findIndex((i) => i.product_id === prod.product_id);
      if (idx >= 0) {
        return prev.map((i, k) => (k === idx ? { ...i, quantity: i.quantity + 1 } : i));
      }
      return [...prev, { product_id: prod.product_id, sku: prod.sku, title: prod.title, quantity: 1, unit_price_cents: prod.price_cents }];
    });
    setPortalMsg("Added " + prod.title + " to cart.");
  };

  const validatePortalPromo = async () => {
    setPortalPromoNote("");
    if (!portalPromoCode.trim()) return;
    if (liveSlug) {
      const subtotal = portalCartItems.reduce((s, i) => s + i.unit_price_cents * i.quantity, 0);
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/promotions/validate", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ code: portalPromoCode.trim(), subtotal_cents: subtotal }),
      });
      if (res.ok) {
        const data = await res.json();
        setPortalPromoNote(data.valid ? ("Applied: -$" + ((data.discount_cents || 0) / 100).toFixed(2)) : (data.reason || "Invalid code"));
        return;
      }
    }
    setPortalPromoNote("Promo " + portalPromoCode.trim().toUpperCase() + " ready for checkout");
  };

  const checkoutPortalCart = async () => {
    if (portalCartItems.length === 0) return;
    setPortalErr("");
    setPortalMsg("");
    if (liveSlug) {
      const headers: Record<string, string> = { "content-type": "application/json", "x-cart-token": guestCartId };
      if (portalToken) headers["x-portal-token"] = portalToken;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/cart/checkout", {
        method: "POST",
        headers,
        body: JSON.stringify({
          guest_email: portalUser ? undefined : (portalEmail || "guest@example.com"),
          promo_code: portalPromoCode.trim() || undefined,
          idempotency_key: "chk_" + Date.now().toString(36),
        }),
      });
      const data = await res.json().catch(() => null);
      if (res.ok) {
        const ord = data && (data.order || (data.order_id ? data : null));
        if (ord) setPortalOrders((prev: ClientPortalOrder[]) => [ord, ...prev]);
        setPortalCartItems([]);
        setPortalPromoNote("");
        setPortalMsg(ord ? ("Order " + ord.order_id.slice(0, 14) + " confirmed.") : "Order confirmed.");
        return;
      }
      setPortalErr((data && data.error && data.error.message) || "Checkout failed (" + res.status + ").");
      return;
    }
    const total = portalCartItems.reduce((s, i) => s + i.unit_price_cents * i.quantity, 0);
    const mockOrd = { order_id: "ord_preview_" + Date.now().toString(36), total_cents: total, status: "confirmed", created_at: new Date().toISOString() };
    setPortalOrders((prev: ClientPortalOrder[]) => [mockOrd, ...prev]);
    setPortalCartItems([]);
    setPortalMsg("Order " + mockOrd.order_id + " placed in preview.");
  };

  const placePortalOrder = async (prod: ClientPortalProduct) => {
    setPortalErr("");
    setPortalMsg("");
    if (liveSlug && portalToken) {
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/orders", {
        method: "POST",
        headers: { "content-type": "application/json", "x-portal-token": portalToken },
        body: JSON.stringify({ items: [{ product_id: prod.product_id, quantity: 1 }] }),
      });
      const ord = await res.json().catch(() => null);
      if (res.ok && ord) {
        setPortalOrders((prev: ClientPortalOrder[]) => [ord, ...prev]);
        setPortalMsg("Order placed for " + prod.title + ".");
        return;
      }
      setPortalErr((ord && ord.error && ord.error.message) || "Order failed.");
      return;
    }
    setPortalOrders((prev: ClientPortalOrder[]) => [
      { order_id: "ord_preview_" + Date.now().toString(36), total_cents: prod.price_cents, status: "confirmed", created_at: new Date().toISOString() },
      ...prev,
    ]);
    setPortalMsg("Preview order placed for " + prod.title + ".");
  };`;
}
