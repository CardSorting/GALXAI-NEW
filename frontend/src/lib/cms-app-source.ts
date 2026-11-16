// [LAYER: UI]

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
    if (raw.startsWith("#/")) return decodeURIComponent(raw.slice(2));
    if (raw.startsWith("#page-")) return decodeURIComponent(raw.slice(6));
    return decodeURIComponent(raw.slice(1));
  } catch {
    return "";
  }
}

interface NavFooterColumn {
  label: string;
  pages: CmsPage[];
}

export function App(): React.ReactElement {
  const homeSlug = CMS_PAGES[0]?.slug ?? "home";
  const [activeSlug, setActiveSlug] = useState<string>(() => parseHashSlug() || homeSlug);
  const [query, setQuery] = useState<string>("");
  const [activeGroup, setActiveGroup] = useState<string>("all");
  const [moreOpen, setMoreOpen] = useState<boolean>(false);
  const [mobileMenuOpen, setMobileMenuOpen] = useState<boolean>(false);
  const [searchBarOpen, setSearchBarOpen] = useState<boolean>(false);
  const [showAllDirectory, setShowAllDirectory] = useState<boolean>(false);
  const [openFaq, setOpenFaq] = useState<string | null>(null);
  const [ctaClicked, setCtaClicked] = useState<string | null>(null);
  const [shareTarget, setShareTarget] = useState<{ label: string; href: string } | null>(null);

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
    setActiveSlug(slug);
    setMoreOpen(false);
    setMobileMenuOpen(false);
    if (resetFilters) {
      setQuery("");
      setActiveGroup("all");
    }
    try {
      window.location.hash = "#/" + encodeURIComponent(slug);
      window.scrollTo({ top: 0, behavior: "smooth" });
    } catch {}
  };

  const publicPages = CMS_PAGES.filter((p: CmsPage) => p.nav_placement !== "hidden");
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
  const rawGroupMap: Record<string, CmsPage[]> = {};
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

  const isExactSlugMatch = CMS_PAGES.some((p: CmsPage) => p.slug === activeSlug);
  const activePage = isExactSlugMatch
    ? CMS_PAGES.find((p: CmsPage) => p.slug === activeSlug)
    : undefined;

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

  const activeArticle = activePage ? (
    <div className="space-y-3">
      {activePage.slug !== homeSlug && (
        <nav aria-label="Breadcrumb" className="cms-muted flex flex-wrap items-center gap-1.5 text-xs">
          <button type="button" onClick={() => navigateTo(homeSlug)} className="hover:opacity-80 font-medium">
            {MICRO_THEME.siteTitle}
          </button>
          {activePage.nav_group && (
            <>
              <span className="opacity-70">/</span>
              <span>{activePage.nav_group}</span>
            </>
          )}
          <span className="opacity-70">/</span>
          <span className="font-semibold">{activePage.title}</span>
        </nav>
      )}
      <section className="cms-surface border p-6 sm:p-8 shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-2 pb-4">
          <span className="accent-badge rounded-full px-2.5 py-0.5 text-[11px] font-semibold">
            {activePage.badge}
          </span>
          <span className="cms-muted font-mono text-[11px]">
            /{activePage.slug}
          </span>
        </div>
        <h2 className="text-3xl font-bold tracking-tight sm:text-4xl">
          {activePage.title}
        </h2>
        <p className="cms-muted mt-3 max-w-3xl text-base leading-relaxed">
          {activePage.summary}
        </p>
        <div className="mt-6 grid gap-4 border-t border-current/10 pt-6 text-sm leading-relaxed">
          {activePage.body.map((para: string, idx: number) => (
            <p key={idx} className="leading-7">
              {para}
            </p>
          ))}
        </div>
        {(activePage.sections ?? []).map((sec: CmsSectionBlock) => (
          <div key={sec.id} className="mt-8 border-t border-current/10 pt-6 space-y-3">
            <h3 className="text-sm font-semibold tracking-tight">{sec.heading}</h3>
            {sec.type === "stats" && (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                {sec.items.map((item, idx) => (
                  <div key={idx} className="cms-surface border p-4">
                    <div className="cms-muted text-[11px] font-medium">{item.label}</div>
                    <div className="mt-1 text-xl font-bold tracking-tight">{item.value}</div>
                  </div>
                ))}
              </div>
            )}
            {sec.type === "cards" && (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                {sec.items.map((item, idx) => (
                  <div key={idx} className="cms-surface border p-4 space-y-1.5">
                    <span className="accent-badge inline-block rounded-full px-2 py-0.5 text-[10px] font-semibold">
                      {item.tag}
                    </span>
                    <div className="text-sm font-semibold">{item.title}</div>
                    <p className="cms-muted text-xs leading-relaxed">{item.description}</p>
                  </div>
                ))}
              </div>
            )}
            {sec.type === "faq" && (
              <div className="space-y-2">
                {sec.items.map((item, idx) => {
                  const faqKey = sec.id + "_" + idx;
                  const isOpen = openFaq === faqKey;
                  return (
                    <div key={idx} className="cms-surface border p-3.5">
                      <button
                        type="button"
                        aria-expanded={isOpen}
                        onClick={() => setOpenFaq(isOpen ? null : faqKey)}
                        className="flex w-full items-center justify-between text-left text-xs font-semibold"
                      >
                        <span>{item.question}</span>
                        <span className="cms-muted font-mono">{isOpen ? "−" : "+"}</span>
                      </button>
                      {isOpen && (
                        <p className="cms-muted mt-2 text-xs leading-relaxed">{item.answer}</p>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
            {sec.type === "cta" && (
              <div className="cms-surface border p-5 flex flex-wrap items-center justify-between gap-4">
                <div>
                  <div className="text-sm font-semibold">{sec.heading}</div>
                  <p className="cms-muted mt-0.5 text-xs">{sec.subtext}</p>
                </div>
                <button
                  type="button"
                  onClick={() => setCtaClicked(sec.id)}
                  className="accent-btn px-4 py-2 text-xs font-semibold shadow-xs"
                >
                  {ctaClicked === sec.id ? "Ready to Publish ✓" : sec.buttonLabel}
                </button>
              </div>
            )}
            {sec.type === "links" && (
              <div className="mx-auto max-w-md space-y-4 text-center py-2">
                <div className="mx-auto flex h-16 w-16 items-center justify-center rounded-full text-lg font-bold text-white shadow-sm accent-btn">
                  {(sec.heading || MICRO_THEME.siteTitle).slice(0, 2).toUpperCase()}
                </div>
                <div>
                  <h3 className="text-base font-bold">{sec.heading}</h3>
                  {sec.handle && <div className="text-xs font-semibold opacity-80">{sec.handle}</div>}
                  {sec.bio && <p className="cms-muted mt-1 text-xs">{sec.bio}</p>}
                </div>
                <div className="space-y-2.5 text-left">
                  {(sec.items || []).map((link: any) => (
                    <div key={link.id} className="flex items-stretch gap-2">
                      <a
                        href={link.href}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="cms-surface flex flex-1 min-w-0 items-center justify-between gap-3 border px-4 py-3 text-sm font-medium transition hover:opacity-90"
                      >
                        <span className="truncate">{link.label}</span>
                        <span className="cms-badge shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase">
                          {link.platform} ↗
                        </span>
                      </a>
                      <button
                        type="button"
                        aria-label={"Share QR / NFC for " + link.label}
                        onClick={() => setShareTarget({ label: link.label, href: link.href })}
                        className="cms-surface border px-3 text-[11px] font-bold uppercase tracking-wide hover:opacity-80"
                      >
                        QR
                      </button>
                    </div>
                  ))}
                  {shareTarget && (
                    <div className="cms-surface border p-4 text-center space-y-2">
                      <div className="flex items-center justify-between text-xs font-semibold">
                        <span>{shareTarget.label}</span>
                        <button type="button" onClick={() => setShareTarget(null)} className="opacity-70 hover:opacity-100">✕</button>
                      </div>
                      <p className="cms-muted break-all text-[11px]">{shareTarget.href}</p>
                      <div className="flex justify-center gap-2">
                        <button
                          type="button"
                          onClick={() => { try { navigator.clipboard?.writeText(shareTarget.href); } catch {} }}
                          className="accent-btn px-3 py-1 text-[11px] font-semibold"
                        >
                          Copy URL
                        </button>
                      </div>
                    </div>
                  )}
                  {(!sec.items || sec.items.length === 0) && (
                    <p className="cms-muted text-center text-xs">
                      Chat with the builder to add your social accounts (e.g. "add instagram @handle").
                    </p>
                  )}
                </div>
              </div>
            )}
          </div>
        ))}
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
    <div className="cms-shell min-h-screen flex flex-col" data-layout={activeLayout} data-density={MICRO_THEME.density || "comfortable"}>
      <header className="cms-surface cms-header sticky top-0 z-20 border-b px-6 py-3 backdrop-blur-md">
        <div className="mx-auto flex max-w-6xl items-center justify-between gap-4">
          <button
            type="button"
            onClick={() => navigateTo(homeSlug, true)}
            className="flex items-center gap-2.5 text-left min-w-0"
          >
            <span className="accent-btn flex h-8 w-8 shrink-0 items-center justify-center text-xs font-bold shadow-xs">
              {MICRO_THEME.siteTitle.slice(0, 2).toUpperCase()}
            </span>
            <h1 className="text-sm sm:text-base font-semibold tracking-tight truncate">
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
                  More ({overflowNavPages.length}) ▾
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
            <div className="cms-search-desktop items-center gap-1">
              <input
                type="text"
                value={query}
                onChange={(e: React.ChangeEvent<HTMLInputElement>) => setQuery(e.target.value)}
                placeholder="Search pages..."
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
            <button
              type="button"
              aria-expanded={searchBarOpen}
              aria-label="Toggle search bar"
              onClick={() => setSearchBarOpen(!searchBarOpen)}
              className="cms-surface cms-search-toggle border px-2.5 py-1 text-xs font-medium"
            >
              {searchBarOpen ? "Close" : "Find"}
            </button>
            <button
              type="button"
              aria-expanded={mobileMenuOpen}
              aria-label="Toggle site menu"
              onClick={() => setMobileMenuOpen(!mobileMenuOpen)}
              className="cms-surface cms-mobile-toggle border px-3 py-1.5 text-xs font-medium"
            >
              {mobileMenuOpen ? "Close ×" : "Menu ▾"}
            </button>
          </div>
        </div>

        {searchBarOpen && (
          <div className="md:hidden border-t border-current/10 mt-2.5 pt-2.5 flex items-center gap-2">
            <input
              type="text"
              value={query}
              onChange={(e: React.ChangeEvent<HTMLInputElement>) => setQuery(e.target.value)}
              placeholder="Search pages..."
              aria-label="Search compact pages"
              className="cms-surface border w-full px-3 py-1.5 text-xs focus:outline-none"
            />
            {query && (
              <button
                type="button"
                aria-label="Clear compact page search"
                onClick={() => setQuery("")}
                className="cms-muted px-2 py-1 text-xs"
              >
                ×
              </button>
            )}
          </div>
        )}

        {mobileMenuOpen && (
          <div className="cms-mobile-toggle flex-col w-full border-t border-current/10 mt-3 pt-3 space-y-2">
            <input
              type="text"
              value={query}
              onChange={(e: React.ChangeEvent<HTMLInputElement>) => setQuery(e.target.value)}
              placeholder="Search pages..."
              aria-label="Search site pages"
              className="cms-surface border w-full px-3 py-1.5 text-xs focus:outline-none"
            />
            <div className="grid grid-cols-1 gap-1 max-h-72 overflow-y-auto">
              {publicPages.map((page: CmsPage) => {
                const isActive = activePage && activePage.slug === page.slug;
                return (
                  <button
                    key={page.slug}
                    type="button"
                    onClick={() => navigateTo(page.slug)}
                    className={
                      isActive
                        ? "accent-btn px-3 py-1.5 text-left text-xs font-medium"
                        : "cms-muted px-3 py-1.5 text-left text-xs"
                    }
                  >
                    {page.title}
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </header>

      <main className="cms-main w-full flex-1">
        {activeLayout === "docs" ? (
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

        <section className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="cms-muted text-xs font-semibold uppercase tracking-wider">
              Explore Pages ({filteredPages.length})
            </h3>
            {navGroups.length > 0 && (
              <div className="flex flex-wrap items-center gap-1">
                <button
                  type="button"
                  onClick={() => setActiveGroup("all")}
                  className={
                    activeGroup === "all"
                      ? "accent-badge rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
                      : "cms-muted px-2.5 py-0.5 text-[10px] font-medium hover:opacity-80"
                  }
                >
                  All
                </button>
                {navGroups.map((grp: string) => (
                  <button
                    key={grp}
                    type="button"
                    onClick={() => setActiveGroup(grp)}
                    className={
                      activeGroup === grp
                        ? "accent-badge rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
                        : "cms-muted px-2.5 py-0.5 text-[10px] font-medium hover:opacity-80"
                    }
                  >
                    {grp}
                  </button>
                ))}
              </div>
            )}
          </div>
          {filteredPages.length === 0 ? (
            <div className="cms-surface border p-6 text-center space-y-2">
              <p className="cms-muted text-xs">No pages match &ldquo;{query}&rdquo;.</p>
              <button
                type="button"
                onClick={() => {
                  setQuery("");
                  setActiveGroup("all");
                }}
                className="accent-badge rounded-full px-3 py-1 text-xs font-semibold"
              >
                Reset filters
              </button>
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {visibleDirectoryPages.map((page: CmsPage) => {
                const isActive = activePage && activePage.slug === page.slug;
                return (
                  <button
                    key={page.slug}
                    type="button"
                    onClick={() => navigateTo(page.slug)}
                    className={
                      isActive
                        ? "cms-surface border-2 p-5 text-left shadow-sm"
                        : "cms-surface border p-5 text-left transition-transform hover:-translate-y-0.5"
                    }
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="accent-badge rounded-full px-2 py-0.5 text-[10px] font-semibold">
                        {page.badge}
                      </span>
                      <span className="cms-muted font-mono text-[10px]">/{page.slug}</span>
                    </div>
                    <div className="mt-3 text-sm font-semibold">{page.title}</div>
                    <p className="cms-muted mt-1.5 line-clamp-2 text-xs leading-relaxed">
                      {page.summary}
                    </p>
                  </button>
                );
              })}
            </div>
          )}
          {filteredPages.length > 6 && !query.trim() && activeGroup === "all" && (
            <div className="text-center pt-2">
              <button
                type="button"
                onClick={() => setShowAllDirectory(!showAllDirectory)}
                className="cms-surface border px-4 py-1.5 text-xs font-medium hover:opacity-80"
              >
                {showAllDirectory
                  ? "Show fewer pages"
                  : "Show all " + filteredPages.length + " pages"}
              </button>
            </div>
          )}
        </section>
      </main>

      <footer className="cms-surface cms-footer mt-auto border-t px-6 py-8">
        <div className="mx-auto max-w-6xl grid grid-cols-1 md:grid-cols-4 gap-8 text-xs">
          <div className="space-y-2">
            <div className="text-sm font-semibold tracking-tight">{MICRO_THEME.siteTitle}</div>
            <p className="cms-muted leading-relaxed">{MICRO_THEME.subtitle}</p>
            <div className="cms-muted font-mono text-[10px]">
              Core: HEAV3NS-PRESS (CAS + WAL) · HEAV3NS-MICRO
            </div>
          </div>
          {footerColumns.map((col) => (
            <div key={col.label} className="space-y-2">
              <div className="text-[11px] font-semibold uppercase tracking-wider">{col.label}</div>
              <div className="flex flex-col gap-1.5">
                {col.pages.map((p: CmsPage) => (
                  <button
                    key={p.slug}
                    type="button"
                    onClick={() => navigateTo(p.slug)}
                    className="cms-muted text-left hover:opacity-80"
                  >
                    {p.title}
                  </button>
                ))}
              </div>
            </div>
          ))}
          <div className="space-y-2">
            <div className="text-[11px] font-semibold uppercase tracking-wider">Discovery &amp; Feeds</div>
            <div className="cms-muted flex flex-col gap-1.5 font-mono text-[11px]">
              <button type="button" onClick={() => navigateTo(homeSlug, true)} className="text-left hover:opacity-80 font-sans font-medium">
                Site Overview
              </button>
              <span>/sitemap.xml</span>
              <span>/robots.txt</span>
              <span>/atom.xml</span>
              <span>/rss.xml</span>
              <span>/llms.txt</span>
            </div>
          </div>
        </div>
        <div className="mx-auto max-w-6xl mt-6 pt-5 border-t border-current/10 flex flex-wrap items-center justify-between gap-3 text-[11px]">
          <span className="cms-muted">
            © {MICRO_THEME.siteTitle} · Built on HEAV3NS-PRESS + HEAV3NS-MICRO
          </span>
          <div className="flex flex-wrap items-center gap-3">
            {compliancePages.map((p: CmsPage) => (
              <button
                key={p.slug}
                type="button"
                onClick={() => navigateTo(p.slug)}
                className="cms-muted hover:opacity-80"
              >
                {p.title}
              </button>
            ))}
            <button
              type="button"
              onClick={() => {
                try { window.scrollTo({ top: 0, behavior: "smooth" }); } catch {}
              }}
              className="cms-muted hover:opacity-80"
            >
              Back to top ↑
            </button>
          </div>
        </div>
      </footer>
    </div>
  );
}`;
}
