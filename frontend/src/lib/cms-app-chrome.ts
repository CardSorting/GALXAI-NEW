// [LAYER: UI]
//! Reusable JSX chrome fragments (mobile nav drawer, filterable page explorer, and multi-column footer)
//! embedded into generated CMS React SPAs to keep `cms-app-source.ts` small and modular.

export function buildCmsMobileChromeSection(): string {
  return `
        {searchBarOpen && (
          <div className="md:hidden border-t border-current/10 mt-2.5 pt-2.5 flex items-center gap-2">
            <input
              type="text"
              value={query}
              onChange={(e: React.ChangeEvent<HTMLInputElement>) => setQuery(e.target.value)}
              placeholder={uiText.search}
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
              placeholder={uiText.search}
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
        )}`;
}

export function buildCmsExplorerAndFooterSection(): string {
  return `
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
              <button type="button" onClick={() => navigateTo("portal", true)} className="text-left hover:opacity-80 font-sans font-medium">
                Portal &amp; Admin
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
      </footer>`;
}
