// [LAYER: UI]

import {
  buildCmsCommerceHeaderControls,
  buildCmsContactChatRuntimeSource,
  buildCmsExplorerAndFooterSection,
  buildCmsMobileChromeSection,
} from "./cms-app-chrome.ts";
import {
  buildCmsActiveArticleJsxSource,
  buildCmsAppThemeVisualHelpersSource,
  buildCmsExtendedSectionsJsxSource,
} from "./cms-app-sections-source.ts";
import {
  buildCmsOrderRuntimeSource,
  buildCmsOrderStatusSection,
  buildCmsOrderTypesSource,
  buildCmsQuickCartDrawer,
  buildCmsRecentOrdersSection,
  buildCmsTrackAndOrdersSections,
} from "./cms-order-views-source.ts";
import {
  buildCmsClientPortalSection,
  buildCmsClientPortalTypes,
  buildCmsDedicatedCommerceSections,
  buildCmsPortalRuntimeSource,
  buildCmsSpaLocaleSource,
} from "./cms-portal-source.ts";

/**
 * Generates the modern React + TypeScript client entrypoint (`src/App.tsx`) for created CMS apps.
 * Features hash-synchronized SPA routing, adaptive uncluttered header overflow ("More ▾"),
 * mobile collapsible menu, breadcrumbs, sequential Prev/Next pagination, and a multi-column footer.
 */
export function buildCmsAppTsxSource(): string {
  return `import React, { useEffect, useState } from "react";
import { CMS_PAGES, MICRO_THEME, type CmsPage, type CmsSectionBlock } from "./micro/pages";

function parseHashSlug(): string {
  try {
    const raw = window.location.hash || "";
    if (!raw || raw === "#" || raw === "#/") return "";
    const body = raw.startsWith("#/")
      ? raw.slice(2)
      : raw.startsWith("#page-")
        ? raw.slice(6)
        : raw.slice(1);
    const cleanPath = body.split("?")[0] || "";
    return cleanPath.split("/").map((seg) => decodeURIComponent(seg)).join("/");
  } catch {
    return "";
  }
}

function parseHashToken(): string {
  try {
    const raw = window.location.hash || "";
    const qIdx = raw.indexOf("?");
    if (qIdx === -1) return "";
    const sp = new URLSearchParams(raw.slice(qIdx + 1));
    return (sp.get("token") || "").trim();
  } catch {
    return "";
  }
}

interface NavFooterColumn {
  label: string;
  pages: CmsPage[];
}

${buildCmsClientPortalTypes()}
${buildCmsOrderTypesSource()}
${buildCmsSpaLocaleSource()}

export function App(): React.ReactElement {
  const homeSlug = CMS_PAGES[0]?.slug ?? "home";
  const [activeSlug, setActiveSlug] = useState<string>(() => parseHashSlug() || homeSlug);
  const [activeLocale, setActiveLocale] = useState<string>(() => {
    try {
      const injected = (document.documentElement.getAttribute("data-galxai-preview-locale") || "").trim();
      if (injected) return injected;
      const p = new URLSearchParams(window.location.search).get("lang");
      if (p) return p;
      const saved = localStorage.getItem("galxai_site_locale");
      if (saved) return saved;
    } catch {}
    return MICRO_THEME.defaultLocale || "en";
  });
  const [query, setQuery] = useState<string>("");
  const [activeGroup, setActiveGroup] = useState<string>("all");
  const [moreOpen, setMoreOpen] = useState<boolean>(false);
  const [mobileMenuOpen, setMobileMenuOpen] = useState<boolean>(false);
  const [searchBarOpen, setSearchBarOpen] = useState<boolean>(false);
  const [showAllDirectory, setShowAllDirectory] = useState<boolean>(false);
  const [openFaq, setOpenFaq] = useState<string | null>(null);
  const [billingAnnual, setBillingAnnual] = useState<boolean>(false);
  const [galleryFilter, setGalleryFilter] = useState<string>("all");
  const [expandAllFaq, setExpandAllFaq] = useState<boolean>(false);
  const [ctaClicked, setCtaClicked] = useState<string | null>(null);
  const [shareTarget, setShareTarget] = useState<{ label: string; href: string } | null>(null);
  const [chatMsgs, setChatMsgs] = useState<{ id: string; from: "owner" | "visitor"; text: string }[]>([
    { id: "welcome", from: "owner", text: "Hi there! Pick a topic or send a message — our team will reply right here." },
  ]);
  const [chatDraft, setChatDraft] = useState<string>("");
  const [chatTopic, setChatTopic] = useState<string>("General");
  const liveSlug = (() => {
    try {
      if (window.location.protocol !== "http:" && window.location.protocol !== "https:") return "";
      const m = window.location.pathname.match(new RegExp("/v1/cms/sites/([^/]+)"));
      if (m) return decodeURIComponent(m[1]);
      const attr = (document.documentElement.getAttribute("data-galxai-site-slug") || "").trim();
      return attr;
    } catch { return ""; }
  })();
  const safeHref = (u: string) => {
    const t = String(u || "").trim();
    return /^https?:\\/\\//i.test(t) ? t : "#";
  };
${buildCmsContactChatRuntimeSource()}
${buildCmsPortalRuntimeSource()}
${buildCmsOrderRuntimeSource()}
  const totalCartCount = portalCartItems.reduce((s: number, i: ClientPortalCartItem) => s + i.quantity, 0);

  useEffect(() => {
    const onHashChange = () => {
      const next = parseHashSlug();
      setActiveSlug(next || homeSlug);
      setMoreOpen(false);
      setMobileMenuOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setMoreOpen(false);
        setMobileMenuOpen(false);
        setSearchBarOpen(false);
        setCartDrawerOpen(false);
      }
    };
    window.addEventListener("hashchange", onHashChange);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("hashchange", onHashChange);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [homeSlug]);

  const navigateTo = (slug: string, resetFilters = false) => {
    const qIdx = slug.indexOf("?");
    const rawPath = qIdx === -1 ? slug : slug.slice(0, qIdx);
    const rawQuery = qIdx === -1 ? "" : slug.slice(qIdx);
    const decodedPath = rawPath.split("/").map((seg) => decodeURIComponent(seg)).join("/");
    setActiveSlug(decodedPath);
    setMoreOpen(false);
    setMobileMenuOpen(false);
    setCartDrawerOpen(false);
    if (resetFilters) {
      setQuery("");
      setActiveGroup("all");
    }
    try {
      const encodedPath = decodedPath.split("/").map((seg) => encodeURIComponent(seg)).join("/");
      window.location.hash = "#/" + encodedPath + rawQuery;
      window.scrollTo({ top: 0, behavior: "smooth" });
    } catch {}
  };

  const configuredLocales = MICRO_THEME.enabledLocales || [];
  const enabledLocaleSet =
    configuredLocales.length > 0
      ? SITE_LOCALES.filter((l: SiteLocaleOption) => configuredLocales.includes(l.code))
      : SITE_LOCALES;
  const availableLocales = enabledLocaleSet.length > 0 ? enabledLocaleSet : SITE_LOCALES;
  const isRtlLocale = activeLocale === "ar";
  const uiText = SPA_UI_LABELS[activeLocale] || SPA_UI_LABELS.en;

  const localizedPages: CmsPage[] = CMS_PAGES.map((p: CmsPage) => {
    const tr = p.translations && p.translations[activeLocale];
    if (!tr) return p;
    return {
      ...p,
      title: tr.title && tr.title.trim() ? tr.title : p.title,
      badge: tr.badge && tr.badge.trim() ? tr.badge : p.badge,
      summary: tr.summary && tr.summary.trim() ? tr.summary : p.summary,
      body: tr.body && tr.body.length > 0 ? tr.body : p.body,
    };
  });

  const publicPages = localizedPages.filter((p: CmsPage) => p.nav_placement !== "hidden");
  const headerPinned = publicPages.filter((p: CmsPage) => p.nav_placement === "header");
  const headerAuto = publicPages.filter((p: CmsPage) => !p.nav_placement || p.nav_placement === "auto");
  const headerCandidates = [...headerPinned, ...headerAuto];
  const primaryNavPages = headerCandidates.length <= 5 ? headerCandidates : headerCandidates.slice(0, 4);
  const overflowNavPages = headerCandidates.length <= 5 ? [] : headerCandidates.slice(4);
  const isLegalBarSlug = (slug: string) => {
    const s = slug.toLowerCase();
    return (
      s === "privacy" ||
      s.startsWith("privacy-") ||
      s === "cookies" ||
      s.startsWith("cookie") ||
      s === "terms" ||
      s.startsWith("terms-")
    );
  };
  const compliancePages = publicPages.filter((p: CmsPage) => isLegalBarSlug(p.slug));

  const navGroups: string[] = [];
  publicPages.forEach((p: CmsPage) => {
    const g = p.nav_group ? p.nav_group.trim() : "";
    if (g && !navGroups.includes(g)) navGroups.push(g);
  });

  const rawGroupOrder: string[] = [];
  const rawGroupMap: Record<string, CmsPage[]> = Object.create(null);
  publicPages.forEach((p: CmsPage) => {
    if (isLegalBarSlug(p.slug)) return;
    const inOverflow = overflowNavPages.some((o: CmsPage) => o.slug === p.slug);
    const label = (p.nav_group && p.nav_group.trim()) || (p.nav_placement === "footer" || inOverflow ? "More Pages" : "Explore");
    if (!rawGroupMap[label]) {
      rawGroupOrder.push(label);
      rawGroupMap[label] = [];
    }
    rawGroupMap[label].push(p);
  });

  const footerColumns: NavFooterColumn[] = [];
  rawGroupOrder.forEach((label: string, idx: number) => {
    const groupList = rawGroupMap[label] || [];
    if (idx < 3) {
      footerColumns.push({ label, pages: [...groupList] });
    } else if (footerColumns[2]) {
      footerColumns[2].label = "More & Archive";
      footerColumns[2].pages.push(...groupList);
    }
  });

  const filteredPages = publicPages.filter((p: CmsPage) => {
    const grpOk = activeGroup === "all" || (p.nav_group || "").trim() === activeGroup;
    if (!grpOk) return false;
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return (
      p.title.toLowerCase().includes(q) ||
      p.summary.toLowerCase().includes(q) ||
      p.badge.toLowerCase().includes(q)
    );
  });

  const isExactSlugMatch = localizedPages.some((p: CmsPage) => p.slug === activeSlug);
  const activePage = isExactSlugMatch
    ? localizedPages.find((p: CmsPage) => p.slug === activeSlug)
    : undefined;

  useEffect(() => {
    try {
      document.documentElement.lang = activeLocale;
      document.documentElement.dir = isRtlLocale ? "rtl" : "ltr";
    } catch {}
  }, [activeLocale, isRtlLocale]);

  useEffect(() => {
    try {
      const titleText = activePage
        ? activePage.title + " — " + MICRO_THEME.siteTitle
        : MICRO_THEME.siteTitle;
      const descText = activePage?.summary || MICRO_THEME.subtitle;
      document.title = titleText;
      let metaDesc = document.querySelector('meta[name="description"]');
      if (!metaDesc) {
        metaDesc = document.createElement("meta");
        metaDesc.setAttribute("name", "description");
        document.head.appendChild(metaDesc);
      }
      metaDesc.setAttribute("content", descText);
    } catch {}
  }, [activePage?.slug, activePage?.title, activePage?.summary]);
  const activePos = activePage ? publicPages.findIndex((p: CmsPage) => p.slug === activePage.slug) : -1;
  const prevPage = activePos > 0 ? publicPages[activePos - 1] : null;
  const nextPage = activePos >= 0 && activePos + 1 < publicPages.length ? publicPages[activePos + 1] : null;
  const activeLayout = MICRO_THEME.layout || "showcase";
  const activeInOverflow = Boolean(
    activePage && (overflowNavPages.some((p: CmsPage) => p.slug === activePage.slug) || activePage.nav_placement === "footer"),
  );
  const directoryExpanded = showAllDirectory || Boolean(query.trim()) || activeGroup !== "all" || filteredPages.length <= 6;
  const visibleDirectoryPages = directoryExpanded ? filteredPages : filteredPages.slice(0, 6);
${buildCmsAppThemeVisualHelpersSource()}

${buildCmsActiveArticleJsxSource(buildCmsExtendedSectionsJsxSource())}
          <div className="cms-surface border overflow-hidden mt-4">
            <div className="flex items-center justify-between border-b border-current/10 px-4 py-3">
              <div className="flex items-center gap-2.5">
                <div className="relative flex h-8 w-8 items-center justify-center rounded-full bg-[#0084ff] text-xs font-bold text-white">
                  {MICRO_THEME.siteTitle.slice(0, 2).toUpperCase()}
                  <span className="absolute right-0 bottom-0 h-2.5 w-2.5 rounded-full bg-emerald-500 ring-2 ring-white" />
                </div>
                <div>
                  <div className="text-xs font-bold">{MICRO_THEME.siteTitle}</div>
                  <div className="cms-muted text-[11px]">Active now · Messenger Live Chat</div>
                </div>
              </div>
              <span className="rounded-full bg-[#0084ff]/15 px-2.5 py-0.5 text-[10px] font-semibold text-[#0084ff]">{chatTopic}</span>
            </div>
            <div className="flex flex-wrap items-center gap-1.5 border-b border-current/10 px-4 py-2">
              {["General", "Pricing", "Sales", "Support"].map((topic) => (
                <button
                  key={topic}
                  type="button"
                  onClick={() => setChatTopic(topic)}
                  className={chatTopic === topic ? "rounded-full border border-[#0084ff] bg-[#0084ff]/15 px-2.5 py-0.5 text-[10px] font-semibold text-[#0084ff]" : "rounded-full border border-current/20 px-2.5 py-0.5 text-[10px] opacity-75 hover:opacity-100"}
                >
                  {topic}
                </button>
              ))}
            </div>
            <div className="space-y-2.5 p-4 max-h-64 overflow-y-auto">
              {chatMsgs.map((m) => (
                <div key={m.id} className={m.from === "visitor" ? "flex justify-end" : "flex justify-start"}>
                  <div className={m.from === "visitor" ? "rounded-2xl rounded-br-sm bg-[#0084ff] px-3.5 py-2 text-xs text-white max-w-[80%]" : "rounded-2xl rounded-bl-sm border border-current/15 px-3.5 py-2 text-xs max-w-[80%]"}>
                    {m.text}
                  </div>
                </div>
              ))}
            </div>
            {chatMsgs.length <= 1 && (
              <div className="flex flex-wrap gap-1.5 px-4 pb-2">
                {["Pricing & plans", "Book a demo", "Support"].map((chip) => (
                  <button
                    key={chip}
                    type="button"
                    onClick={() => void sendContactMessage(chip)}
                    className="rounded-full border border-[#0084ff]/40 bg-[#0084ff]/10 px-2.5 py-1 text-[11px] font-medium text-[#0084ff]"
                  >
                    {chip}
                  </button>
                ))}
              </div>
            )}
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const t = chatDraft.trim();
                if (!t) return;
                setChatDraft("");
                void sendContactMessage(t);
              }}
              className="flex items-center gap-2 border-t border-current/10 p-3"
            >
              <input
                type="text"
                value={chatDraft}
                onChange={(e) => setChatDraft(e.target.value)}
                placeholder="Aa · Message site owner..."
                className="flex-1 rounded-full border border-current/20 bg-transparent px-3.5 py-1.5 text-xs outline-none"
              />
              <button
                type="button"
                onClick={() => void sendContactMessage("👍")}
                aria-label="Send thumbs up"
                className="rounded-full bg-[#0084ff]/15 px-2.5 py-1.5 text-xs text-[#0084ff]"
              >
                👍
              </button>
              <button type="submit" className="rounded-full bg-[#0084ff] px-3.5 py-1.5 text-xs font-semibold text-white">
                Send
              </button>
            </form>
          </div>
        )}
        {publicPages.length > 1 && (
          <nav aria-label="Page pagination" className="mt-8 flex flex-wrap items-center justify-between gap-3 border-t border-current/10 pt-5">
            <div>
              {prevPage && (
                <button
                  type="button"
                  onClick={() => navigateTo(prevPage.slug)}
                  className="cms-surface border px-3.5 py-2 text-xs font-medium hover:opacity-80"
                >
                  ← {prevPage.title}
                </button>
              )}
            </div>
            {activePos >= 0 && (
              <span className="cms-muted font-mono text-[11px]">
                Page {activePos + 1} of {publicPages.length}
              </span>
            )}
            <div>
              {nextPage && (
                <button
                  type="button"
                  onClick={() => navigateTo(nextPage.slug)}
                  className="accent-btn px-4 py-2 text-xs font-semibold shadow-xs"
                >
                  Next: {nextPage.title} →
                </button>
              )}
            </div>
          </nav>
        )}
      </section>
    </div>
  ) : (
    <section className="cms-surface border p-8 text-center space-y-3">
      <span className="accent-badge inline-block rounded-full px-2.5 py-0.5 font-mono text-[10px] font-semibold">
        404 · Route Not Found
      </span>
      <h2 className="text-2xl font-bold tracking-tight">/{activeSlug}</h2>
      <p className="cms-muted text-sm">This page route does not exist in {MICRO_THEME.siteTitle}.</p>
      <div>
        <button
          type="button"
          onClick={() => navigateTo(homeSlug)}
          className="accent-btn px-4 py-2 text-xs font-semibold"
        >
          Return to {MICRO_THEME.siteTitle}
        </button>
      </div>
    </section>
  );

  return (
    <div className="cms-shell min-h-screen flex flex-col" dir={isRtlLocale ? "rtl" : "ltr"} data-layout={activeLayout} data-density={MICRO_THEME.density || "comfortable"} data-header-style={activeHeaderStyle} data-footer-style={activeFooterStyle} data-hero-style={activeHeroStyle} data-theme-id={MICRO_THEME.themeId || ""}>
      {isStorefrontHero && (
        <div className="cms-promo-bar">
          ✦ {MICRO_THEME.siteTitle} · New Season Showcase &amp; Instant Storefront Checkout
        </div>
      )}
      <header className="cms-surface cms-header sticky top-0 z-20 border-b px-4 sm:px-6 py-3 backdrop-blur-md">
        <div className="cms-header-inner mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-2 sm:gap-4">
          <button
            type="button"
            onClick={() => navigateTo(homeSlug, true)}
            className="flex items-center gap-2.5 text-left min-w-0 shrink-0"
          >
            <span className="accent-btn flex h-8 w-8 shrink-0 items-center justify-center text-xs font-bold shadow-xs">
              {MICRO_THEME.siteTitle.slice(0, 2).toUpperCase()}
            </span>
            <h1 className="text-sm sm:text-base font-semibold tracking-tight truncate max-w-[180px] sm:max-w-none">
              {MICRO_THEME.siteTitle}
            </h1>
          </button>

          <nav aria-label="Site navigation" className="cms-nav-desktop items-center gap-1 min-w-0">
            {primaryNavPages.map((page: CmsPage) => {
              const isActive = activePage && activePage.slug === page.slug;
              return (
                <button
                  key={page.slug}
                  type="button"
                  title={page.title}
                  aria-current={isActive ? "page" : undefined}
                  onClick={() => navigateTo(page.slug)}
                  className={
                    isActive
                      ? "accent-btn px-2.5 py-1 text-xs font-medium whitespace-nowrap truncate max-w-[140px] shadow-xs"
                      : "cms-muted px-2.5 py-1 text-xs font-medium whitespace-nowrap truncate max-w-[140px] hover:opacity-80"
                  }
                >
                  {page.title}
                </button>
              );
            })}
            {overflowNavPages.length > 0 && (
              <div className="relative shrink-0">
                <button
                  type="button"
                  aria-haspopup="menu"
                  aria-expanded={moreOpen}
                  onClick={() => setMoreOpen(!moreOpen)}
                  className={
                    activeInOverflow
                      ? "accent-badge border px-2.5 py-1 text-xs font-semibold whitespace-nowrap rounded-lg"
                      : "cms-surface cms-muted border px-2.5 py-1 text-xs font-medium whitespace-nowrap hover:opacity-80"
                  }
                >
                  {uiText.more} ({overflowNavPages.length}) ▾
                </button>
                {moreOpen && (
                  <div
                    role="menu"
                    aria-label="More pages"
                    className="cms-dropdown absolute right-0 top-full mt-2 w-64 border p-2 z-30 max-h-72 overflow-y-auto space-y-1"
                  >
                    {overflowNavPages.map((page: CmsPage) => {
                      const isActive = activePage && activePage.slug === page.slug;
                      return (
                        <button
                          key={page.slug}
                          type="button"
                          role="menuitem"
                          onClick={() => navigateTo(page.slug)}
                          className={
                            isActive
                              ? "accent-btn flex w-full items-center justify-between gap-2 px-2.5 py-1.5 text-left text-xs font-medium"
                              : "flex w-full items-center justify-between gap-2 px-2.5 py-1.5 text-left text-xs hover:opacity-80"
                          }
                        >
                          <span className="truncate">{page.title}</span>
                          {page.nav_group && (
                            <span className="cms-muted font-mono text-[10px] shrink-0">
                              {page.nav_group}
                            </span>
                          )}
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>
            )}
          </nav>

          <div className="flex items-center gap-2 shrink-0">
            {availableLocales.length > 1 && (
              <select
                aria-label="Language"
                value={activeLocale}
                onChange={(e: React.ChangeEvent<HTMLSelectElement>) => {
                  const next = e.target.value;
                  setActiveLocale(next);
                  try {
                    localStorage.setItem("galxai_site_locale", next);
                  } catch {}
                }}
                className="cms-surface border px-2 py-1 text-xs font-medium focus:outline-none"
              >
                {availableLocales.map((loc: SiteLocaleOption) => (
                  <option key={loc.code} value={loc.code}>
                    {loc.label}
                  </option>
                ))}
              </select>
            )}
            <div className="cms-search-desktop items-center gap-1">
              <input
                type="text"
                value={query}
                onChange={(e: React.ChangeEvent<HTMLInputElement>) => setQuery(e.target.value)}
                placeholder={uiText.search}
                aria-label="Search published pages"
                className="cms-surface border px-3 py-1.5 text-xs w-40 focus:outline-none"
              />
              {query && (
                <button
                  type="button"
                  aria-label="Clear page search"
                  onClick={() => setQuery("")}
                  className="cms-muted px-2 py-1 text-xs hover:opacity-80"
                >
                  ×
                </button>
              )}
            </div>
            ${buildCmsCommerceHeaderControls()}
            <button
              type="button"
              aria-expanded={searchBarOpen}
              aria-label="Toggle search bar"
              onClick={() => setSearchBarOpen(!searchBarOpen)}
              className="cms-surface cms-search-toggle border px-2.5 py-1 text-xs font-medium"
            >
              {searchBarOpen ? uiText.close : uiText.find}
            </button>
            <button
              type="button"
              aria-expanded={mobileMenuOpen}
              aria-label="Toggle site menu"
              onClick={() => setMobileMenuOpen(!mobileMenuOpen)}
              className="cms-surface cms-mobile-toggle border px-3 py-1.5 text-xs font-medium"
            >
              {mobileMenuOpen ? uiText.close + " ×" : uiText.menu + " ▾"}
            </button>
          </div>
        </div>
        ${buildCmsMobileChromeSection()}
      </header>

      <main className="cms-main w-full flex-1">
        {activeSlug === "portal" ? (
          ${buildCmsClientPortalSection()}
        ) : activeSlug === "shop" || activeSlug === "cart" || activeSlug === "checkout" ? (
          ${buildCmsDedicatedCommerceSections()}
        ) : activeSlug === "orders" ? (
          ${buildCmsRecentOrdersSection()}
        ) : activeSlug === "track" ? (
          ${buildCmsTrackAndOrdersSections()}
        ) : activeSlug.startsWith("orders/") ? (
          ${buildCmsOrderStatusSection()}
        ) : activeLayout === "docs" ? (
          <div className="cms-docs-grid">
            <aside className="cms-surface border p-4 space-y-2">
              <div className="cms-muted text-[10px] font-semibold uppercase tracking-wider">
                Documentation ({filteredPages.length})
              </div>
              <div className="flex flex-col gap-1">
                {filteredPages.map((page: CmsPage) => {
                  const isActive = activePage && activePage.slug === page.slug;
                  return (
                    <button
                      key={page.slug}
                      type="button"
                      onClick={() => navigateTo(page.slug)}
                      className={
                        isActive
                          ? "accent-btn px-2.5 py-1.5 text-left text-xs font-medium"
                          : "cms-muted px-2.5 py-1.5 text-left text-xs hover:opacity-80"
                      }
                    >
                      {page.title}
                    </button>
                  );
                })}
              </div>
            </aside>
            <div className="min-w-0">{activeArticle}</div>
          </div>
        ) : (
          activeArticle
        )}
        ${buildCmsExplorerAndFooterSection()}
        ${buildCmsQuickCartDrawer()}
    </div>
  );
}`;
}
