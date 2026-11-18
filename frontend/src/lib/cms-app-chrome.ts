// [LAYER: UI]
//! Reusable JSX chrome fragments (mobile nav drawer, filterable page explorer, and multi-column footer)
//! embedded into generated CMS React SPAs to keep `cms-app-source.ts` small and modular.

export function buildCmsCommerceHeaderControls(): string {
  return `
            <button
              type="button"
              onClick={() => navigateTo("shop", true)}
              className={activeSlug === "shop" ? "cms-search-desktop accent-btn px-2.5 py-1 text-xs font-semibold whitespace-nowrap" : "cms-search-desktop cms-surface border px-2.5 py-1 text-xs font-medium whitespace-nowrap"}
            >
              Shop
            </button>
            <button
              type="button"
              onClick={() => navigateTo("track", true)}
              className={activeSlug === "track" || activeSlug === "orders" || activeSlug.startsWith("orders/") ? "cms-search-desktop accent-btn px-2.5 py-1 text-xs font-semibold whitespace-nowrap" : "cms-search-desktop cms-surface border px-2.5 py-1 text-xs font-medium whitespace-nowrap"}
            >
              Track
            </button>
            <button
              type="button"
              aria-label="Open shopping cart"
              onClick={() => setCartDrawerOpen(true)}
              className={activeSlug === "cart" || activeSlug === "checkout" ? "accent-btn px-2 py-1 text-xs font-semibold whitespace-nowrap" : "cms-surface border px-2 py-1 text-xs font-medium whitespace-nowrap"}
            >
              {"Cart (" + totalCartCount + ")"}
            </button>
            <button
              type="button"
              onClick={() => navigateTo("portal", true)}
              className={activeSlug === "portal" ? "accent-btn px-2.5 py-1 text-xs font-semibold whitespace-nowrap" : "cms-surface border px-2.5 py-1 text-xs font-medium whitespace-nowrap"}
            >
              {portalUser ? portalUser.display_name : "Portal"}
            </button>`;
}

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
              <div className="flex flex-wrap gap-1.5 pb-2 border-b border-current/10">
                <button type="button" onClick={() => navigateTo("shop", true)} className="cms-surface border px-2.5 py-1 text-xs font-medium">Shop</button>
                <button type="button" onClick={() => navigateTo("cart", true)} className="cms-surface border px-2.5 py-1 text-xs font-medium">{"Cart (" + totalCartCount + ")"}</button>
                <button type="button" onClick={() => navigateTo("orders", true)} className="cms-surface border px-2.5 py-1 text-xs font-medium">Orders</button>
                <button type="button" onClick={() => navigateTo("track", true)} className="cms-surface border px-2.5 py-1 text-xs font-medium">Track Order</button>
                <button type="button" onClick={() => navigateTo("portal", true)} className="cms-surface border px-2.5 py-1 text-xs font-medium">Portal</button>
              </div>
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
            <div className="text-[11px] font-semibold uppercase tracking-wider">Commerce &amp; Orders</div>
            <div className="cms-muted flex flex-col gap-1.5 text-[11px]">
              <button type="button" onClick={() => navigateTo("shop", true)} className="text-left hover:opacity-80 font-medium">
                Shop Catalog
              </button>
              <button type="button" onClick={() => navigateTo("cart", true)} className="text-left hover:opacity-80 font-medium">
                Cart &amp; Checkout
              </button>
              <button type="button" onClick={() => navigateTo("track", true)} className="text-left hover:opacity-80 font-medium">
                Track an Order
              </button>
              <button type="button" onClick={() => navigateTo("orders", true)} className="text-left hover:opacity-80 font-medium">
                Recent Orders
              </button>
            </div>
          </div>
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

export function buildCmsContactChatRuntimeSource(): string {
  return `  const [chatThreadId, setChatThreadId] = useState<string>(() => {
    if (!liveSlug) return "";
    try { return sessionStorage.getItem("galxai_chat_tid_" + liveSlug) || ""; } catch { return ""; }
  });
  const [chatVisitorToken, setChatVisitorToken] = useState<string>(() => {
    if (!liveSlug) return "";
    try { return sessionStorage.getItem("galxai_chat_tok_" + liveSlug) || ""; } catch { return ""; }
  });

  useEffect(() => {
    if (!liveSlug || !chatThreadId) return;
    let cancelled = false;
    const base = "/v1/cms/sites/" + encodeURIComponent(liveSlug);
    const qs = chatVisitorToken ? "?visitor_token=" + encodeURIComponent(chatVisitorToken) : "";
    void fetch(base + "/chat/threads/" + encodeURIComponent(chatThreadId) + qs)
      .then((res) => (res.ok ? res.json() : null))
      .then((d) => {
        if (cancelled || !d || !Array.isArray(d.messages)) return;
        const mapped = d.messages
          .filter((m: any) => m && !m.is_internal)
          .map((m: any) => ({
            id: String(m.message_id || ""),
            from: m.sender_role === "owner" ? "owner" : "visitor",
            text: String(m.body || ""),
          }));
        if (mapped.length > 0) setChatMsgs(mapped);
      })
      .catch(() => {});
    if (typeof EventSource === "undefined") {
      return () => { cancelled = true; };
    }
    const esUrl = base + "/chat/events?thread_id=" + encodeURIComponent(chatThreadId) + (chatVisitorToken ? "&visitor_token=" + encodeURIComponent(chatVisitorToken) : "");
    const es = new EventSource(esUrl);
    es.addEventListener("message", (ev: any) => {
      try {
        const m = JSON.parse(String(ev.data || "{}"));
        if (!m || !m.message_id || m.is_internal) return;
        setChatMsgs((prev) =>
          prev.some((x) => x.id === m.message_id)
            ? prev
            : [...prev, { id: String(m.message_id), from: m.sender_role === "owner" ? "owner" : "visitor", text: String(m.body || "") }],
        );
      } catch {}
    });
    return () => {
      cancelled = true;
      try { es.close(); } catch {}
    };
  }, [liveSlug, chatThreadId, chatVisitorToken]);

  const sendContactMessage = async (rawText: string) => {
    const t = rawText.trim();
    if (!t) return;
    const optId = "tmp_" + Date.now() + "_" + Math.random().toString(36).slice(2, 6);
    setChatMsgs((prev) => [...prev, { id: optId, from: "visitor", text: t }]);
    if (!liveSlug) return;
    try {
      const headers: Record<string, string> = { "content-type": "application/json" };
      if (chatVisitorToken) headers["x-visitor-token"] = chatVisitorToken;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/chat/messages", {
        method: "POST",
        headers,
        body: JSON.stringify({
          thread_id: chatThreadId || undefined,
          visitor_token: chatVisitorToken || undefined,
          topic: chatTopic,
          source_page: activePage ? activePage.slug : "contact",
          body: t,
        }),
      });
      if (!res.ok) return;
      const d = await res.json();
      const tid = d && d.thread && d.thread.thread_id ? String(d.thread.thread_id) : "";
      const tok = d && d.visitor_token ? String(d.visitor_token) : chatVisitorToken;
      if (tid) {
        setChatThreadId(tid);
        try { sessionStorage.setItem("galxai_chat_tid_" + liveSlug, tid); } catch {}
      }
      if (tok) {
        setChatVisitorToken(tok);
        try { sessionStorage.setItem("galxai_chat_tok_" + liveSlug, tok); } catch {}
      }
      setChatMsgs((prev) => {
        const next = prev.map((m) =>
          m.id === optId && d && d.message && d.message.message_id
            ? { id: String(d.message.message_id), from: "visitor", text: String(d.message.body || t) }
            : m,
        );
        if (d && d.auto_reply && d.auto_reply.message_id && !next.some((x) => x.id === d.auto_reply.message_id)) {
          next.push({ id: String(d.auto_reply.message_id), from: "owner", text: String(d.auto_reply.body || "") });
        }
        return next;
      });
    } catch {}
  };`;
}

export function buildCmsExtendedSectionRendererSource(): string {
  return `
            {sec.type === "testimonials" && (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {(sec.items || []).map((item: any, idx: number) => (
                  <blockquote key={idx} className="cms-surface border p-4 space-y-2">
                    <p className="text-xs italic leading-relaxed">&ldquo;{item.quote}&rdquo;</p>
                    <footer className="cms-muted text-[11px] font-semibold">
                      {item.author}{item.role ? " · " + item.role : ""}
                    </footer>
                  </blockquote>
                ))}
              </div>
            )}
            {sec.type === "timeline" && (
              <ol className="space-y-3 border-l-2 pl-4" style={{ borderColor: "var(--cms-accent)" }}>
                {(sec.items || []).map((item: any, idx: number) => (
                  <li key={idx} className="space-y-0.5">
                    {item.phase && <div className="font-mono text-[10px] font-bold uppercase opacity-75">{item.phase}</div>}
                    <div className="text-xs font-semibold">{item.title}</div>
                    <p className="cms-muted text-xs">{item.description}</p>
                  </li>
                ))}
              </ol>
            )}
            {sec.type === "gallery" && (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                {(sec.items || []).map((item: any, idx: number) => (
                  <div key={idx} className="cms-surface border overflow-hidden">
                    <div className="h-20 border-b border-current/10 flex items-end justify-end p-2 font-mono text-[10px] cms-muted" style={{ backgroundColor: "var(--cms-accent-soft)" }}>
                      {item.aspect || "16:9"}
                    </div>
                    <div className="p-3">
                      <div className="text-xs font-semibold">{item.title}</div>
                      <p className="cms-muted text-[11px]">{item.caption}</p>
                    </div>
                  </div>
                ))}
              </div>
            )}
            {sec.type === "pricing_tiers" && (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {(sec.items || []).map((tier: any, idx: number) => (
                  <div key={idx} className="cms-surface border p-4 flex flex-col justify-between gap-3">
                    <div className="space-y-2">
                      <div className="flex items-center justify-between gap-2">
                        <strong className="text-sm">{tier.name}</strong>
                        {tier.badge && <span className="accent-badge rounded-full px-2 py-0.5 text-[10px] font-semibold">{tier.badge}</span>}
                      </div>
                      <div className="text-xl font-bold">{tier.price} <span className="cms-muted text-xs font-normal">{tier.period || ""}</span></div>
                      <ul className="cms-muted space-y-1 text-xs">
                        {(tier.features || []).map((f: string, fi: number) => (
                          <li key={fi}>• {f}</li>
                        ))}
                      </ul>
                    </div>
                    <span className="accent-btn inline-block px-3 py-1.5 text-center text-xs font-semibold">{tier.ctaLabel || "Select"}</span>
                  </div>
                ))}
              </div>
            )}
            {sec.type === "feature_split" && (
              <div className="cms-surface border p-4 grid grid-cols-1 sm:grid-cols-2 gap-4 items-start">
                <div className="space-y-1.5">
                  {sec.eyebrow && <div className="font-mono text-[10px] font-bold uppercase tracking-wider opacity-75">{sec.eyebrow}</div>}
                  <div className="text-sm font-semibold">{sec.title}</div>
                  <p className="cms-muted text-xs leading-relaxed">{sec.description}</p>
                </div>
                <ul className="cms-muted space-y-1.5 text-xs">
                  {(sec.bullets || []).map((b: string, bi: number) => (
                    <li key={bi}>✓ {b}</li>
                  ))}
                </ul>
              </div>
            )}`;
}
