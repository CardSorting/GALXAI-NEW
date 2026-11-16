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
                {portalErr && <p className="text-xs text-rose-500 font-medium">{portalErr}</p>}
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

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  {portalProducts.map((prod: ClientPortalProduct) => (
                    <div key={prod.product_id} className="cms-surface border p-3 flex items-center justify-between gap-2">
                      <div>
                        <div className="text-xs font-semibold">{prod.title}</div>
                        <div className="cms-muted font-mono text-[10px]">{prod.sku} · {"$" + (prod.price_cents / 100).toFixed(2)}</div>
                      </div>
                      <button
                        type="button"
                        onClick={() => void placePortalOrder(prod)}
                        className="accent-btn px-2.5 py-1 text-[11px] font-semibold"
                      >
                        Order
                      </button>
                    </div>
                  ))}
                </div>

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
