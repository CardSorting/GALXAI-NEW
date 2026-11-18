// [LAYER: UI]
//! Reusable archetype-aware Hero, Inline SVG Specimen, and Interactive Section JSX generators
//! embedded into generated CMS React SPAs (`src/App.tsx`), keeping `cms-app-source.ts` concise.

/**
 * Generates helper functions inside generated `src/App.tsx` for SVG motif selection
 * and dynamic billing cadence price calculations.
 */
export function buildCmsAppThemeVisualHelpersSource(): string {
  return `  const activeHeroStyle = MICRO_THEME.heroStyle || (activeLayout === "editorial" || activeLayout === "magazine" ? "masthead_rule" : activeLayout === "showcase" ? "aurora_spotlight" : "split_asymmetric");
  const activeHeaderStyle = MICRO_THEME.headerStyle || "floating_glass";
  const activeFooterStyle = MICRO_THEME.footerStyle || "columns";
  const isStorefrontHero = activeLayout === "storefront_grid";

  const computeAnnualPriceLabel = (rawPrice: string) => {
    const clean = String(rawPrice || "").trim();
    const match = clean.match(/^([^0-9]*)(\\d+(?:\\.\\d+)?)(.*)$/);
    if (!match) return clean;
    const num = Number(match[2]);
    if (!Number.isFinite(num) || num <= 0) return clean;
    return match[1] + Math.max(1, Math.round(num * 0.8)) + match[3];
  };

  const resolveAppSvgArchetype = () => {
    const tid = String(MICRO_THEME.themeId || "").toLowerCase();
    if (tid.includes("monolith") || tid.includes("forma") || tid.includes("atelier") || tid.includes("realty") || activeLayout === "studio_bento") return "architecture";
    if (tid.includes("bistro") || tid.includes("botan") || tid.includes("solstice") || tid.includes("roast") || activeLayout === "garden") return "botanical";
    if (tid.includes("circuit") || tid.includes("synth") || tid.includes("vetro") || tid.includes("cine")) return "hardware";
    if (tid.includes("kinto") || tid.includes("chronos") || tid.includes("mercantile") || activeLayout === "storefront_grid") return "lookbook";
    if (activeLayout === "editorial" || activeLayout === "magazine" || tid.includes("gazette") || tid.includes("scriptum")) return "editorial";
    return "telemetry";
  };

  const renderThemeSpecimenSvg = (variantSeed = 0) => {
    const kind = resolveAppSvgArchetype();
    if (kind === "architecture") {
      return (
        <svg viewBox="0 0 360 180" className="w-full h-full block" fill="none" aria-hidden="true">
          <rect width="360" height="180" fill="var(--cms-bg)" />
          <polygon points="56,144 134,94 134,34 56,82" fill="var(--cms-surface)" stroke="var(--cms-text)" stroke-opacity="0.55" stroke-width="1.3" />
          <polygon points="134,94 232,130 232,62 134,34" fill="var(--cms-accent)" fill-opacity="0.2" stroke="var(--cms-accent)" stroke-width="1.5" />
          <polygon points="56,82 134,34 232,62 154,108" fill="var(--cms-accent-secondary, var(--cms-accent))" fill-opacity="0.24" stroke="var(--cms-text)" stroke-opacity="0.65" stroke-width="1.1" />
          <circle cx="294" cy="64" r="24" stroke="var(--cms-accent)" stroke-dasharray="4 3" stroke-width="1.2" />
          <circle cx="294" cy="64" r="5" fill="var(--cms-accent)" />
        </svg>
      );
    }
    if (kind === "botanical") {
      return (
        <svg viewBox="0 0 360 180" className="w-full h-full block" fill="none" aria-hidden="true">
          <rect width="360" height="180" fill="var(--cms-bg)" />
          <circle cx="240" cy="88" r="58" fill="var(--cms-accent)" fill-opacity="0.14" stroke="var(--cms-accent)" stroke-opacity="0.4" />
          <path d="M188 156C198 106 224 68 274 34" stroke="var(--cms-accent)" stroke-width="2" stroke-linecap="round" />
          <path d="M210 118C178 108 168 86 172 64C198 72 210 92 210 118Z" fill="var(--cms-accent)" fill-opacity="0.24" stroke="var(--cms-accent)" stroke-width="1.3" />
          <path d="M236 86C266 76 280 94 276 118C250 116 236 104 236 86Z" fill="var(--cms-accent-secondary, var(--cms-accent))" fill-opacity="0.26" stroke="var(--cms-accent-secondary, var(--cms-accent))" stroke-width="1.3" />
          <rect x="42" y="48" width="104" height="86" rx="10" fill="var(--cms-surface)" stroke="var(--cms-border)" />
          <path d="M58 76H122M58 92H132M58 108H106" stroke="var(--cms-muted)" stroke-width="2" stroke-linecap="round" />
        </svg>
      );
    }
    if (kind === "hardware") {
      return (
        <svg viewBox="0 0 360 180" className="w-full h-full block" fill="none" aria-hidden="true">
          <rect width="360" height="180" fill="var(--cms-surface)" />
          <circle cx="90" cy="60" r="24" fill="var(--cms-bg)" stroke="var(--cms-border)" stroke-width="1.4" />
          <circle cx="90" cy="60" r="16" stroke="var(--cms-accent)" stroke-width="2" stroke-dasharray="68 34" />
          <line x1="90" y1="60" x2="104" y2="46" stroke="var(--cms-accent)" stroke-width="2.2" stroke-linecap="round" />
          <circle cx="164" cy="60" r="24" fill="var(--cms-bg)" stroke="var(--cms-border)" stroke-width="1.4" />
          <line x1="164" y1="60" x2="176" y2="70" stroke="var(--cms-text)" stroke-width="2" stroke-linecap="round" />
          <path d="M28 134Q68 88 108 134T188 128T268 112T332 96" stroke="var(--cms-accent)" stroke-width="2.4" stroke-linecap="round" />
        </svg>
      );
    }
    if (kind === "lookbook") {
      return (
        <svg viewBox="0 0 360 180" className="w-full h-full block" fill="none" aria-hidden="true">
          <rect width="360" height="180" fill="var(--cms-bg)" />
          <rect x="44" y="24" width="124" height="132" rx="12" fill="var(--cms-surface)" stroke="var(--cms-border)" />
          <rect x="58" y="38" width="96" height="72" rx="8" fill="var(--cms-accent)" fill-opacity="0.2" />
          <circle cx="106" cy="74" r="20" fill="var(--cms-accent)" fill-opacity="0.82" />
          <rect x="188" y="42" width="128" height="96" rx="12" fill="var(--cms-surface)" stroke="var(--cms-accent)" stroke-opacity="0.45" />
          <circle cx="222" cy="74" r="10" fill="var(--cms-accent)" />
          <circle cx="250" cy="74" r="10" fill="var(--cms-accent-secondary, var(--cms-accent))" />
          <rect x="208" y="102" width="84" height="16" rx="8" fill="var(--cms-accent)" />
        </svg>
      );
    }
    if (kind === "editorial") {
      return (
        <svg viewBox="0 0 360 180" className="w-full h-full block" fill="none" aria-hidden="true">
          <rect width="360" height="180" fill="var(--cms-surface)" />
          <line x1="24" y1="30" x2="336" y2="30" stroke="var(--cms-text)" stroke-opacity="0.7" stroke-width="2" />
          <circle cx="268" cy="100" r="38" stroke="var(--cms-accent)" stroke-width="1.5" />
          <ellipse cx="268" cy="100" rx="18" ry="38" stroke="var(--cms-accent-secondary, var(--cms-accent))" stroke-width="1.2" />
          <path d="M28 58H198M28 78H176M28 98H190M28 118H160M28 138H188" stroke="var(--cms-text)" stroke-opacity="0.58" stroke-width="2" stroke-linecap="round" />
        </svg>
      );
    }
    if (variantSeed % 2 === 1) {
      return (
        <svg viewBox="0 0 360 180" className="w-full h-full block" fill="none" aria-hidden="true">
          <rect width="360" height="180" fill="var(--cms-surface)" />
          <path d="M24 136Q104 42 184 102T336 46" stroke="var(--cms-accent)" stroke-width="2.4" stroke-linecap="round" />
          <path d="M24 148Q114 78 192 120T336 86" stroke="var(--cms-accent-secondary, var(--cms-accent))" stroke-opacity="0.5" stroke-width="1.6" stroke-dasharray="4 4" />
        </svg>
      );
    }
    return (
      <svg viewBox="0 0 360 180" className="w-full h-full block" fill="none" aria-hidden="true">
        <rect width="360" height="180" fill="var(--cms-surface)" />
        <path d="M24 142L84 110L138 122L202 68L264 84L334 38V154H24Z" fill="var(--cms-accent)" fill-opacity="0.16" />
        <path d="M24 142L84 110L138 122L202 68L264 84L334 38" stroke="var(--cms-accent)" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
        <circle cx="202" cy="68" r="5" fill="var(--cms-accent)" />
        <circle cx="334" cy="38" r="5" fill="var(--cms-accent-secondary, var(--cms-accent))" />
      </svg>
    );
  };`;
}

/**
 * Emits the extended section renderers (`testimonials`, `timeline`, `gallery`, `pricing_tiers`, `feature_split`)
 * with live Monthly/Annual pricing toggle, gallery filtering, and inline SVG artwork.
 */
export function buildCmsExtendedSectionsJsxSource(): string {
  return `
            {sec.type === "testimonials" && (
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                {(sec.items || []).map((item: any, idx: number) => (
                  <blockquote key={idx} className="cms-quote space-y-2">
                    <p className="text-sm leading-relaxed">&ldquo;{item.quote}&rdquo;</p>
                    <footer className="cms-muted text-xs font-semibold">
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
              <div className="space-y-3">
                <div className="flex flex-wrap items-center justify-end gap-1.5">
                  {["all", "featured", "studies"].map((fKey) => (
                    <button
                      key={fKey}
                      type="button"
                      onClick={() => setGalleryFilter(fKey)}
                      className={galleryFilter === fKey ? "accent-btn px-2.5 py-0.5 text-[11px] font-semibold capitalize" : "cms-surface border px-2.5 py-0.5 text-[11px] font-medium capitalize"}
                    >
                      {fKey === "all" ? "All Plates" : fKey}
                    </button>
                  ))}
                </div>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                  {(sec.items || [])
                    .filter((_: any, idx: number) =>
                      galleryFilter === "all" ||
                      (galleryFilter === "featured" && idx % 2 === 0) ||
                      (galleryFilter === "studies" && idx % 2 === 1),
                    )
                    .map((item: any, idx: number) => (
                      <div key={idx} className="cms-gallery-plate">
                        <div className="relative h-28 border-b border-current/10 overflow-hidden">
                          {renderThemeSpecimenSvg(idx)}
                          <span className="cms-surface border absolute right-2 bottom-2 px-1.5 py-0.5 font-mono text-[10px] font-semibold">
                            {item.aspect || "16:9"}
                          </span>
                        </div>
                        <div className="p-3">
                          <div className="text-xs font-semibold">{item.title}</div>
                          <p className="cms-muted text-[11px]">{item.caption}</p>
                        </div>
                      </div>
                    ))}
                </div>
              </div>
            )}
            {sec.type === "pricing_tiers" && (
              <div className="space-y-3">
                <div className="flex items-center justify-end gap-1">
                  <button
                    type="button"
                    onClick={() => setBillingAnnual(false)}
                    className={!billingAnnual ? "accent-btn px-2.5 py-1 text-[11px] font-semibold" : "cms-surface border px-2.5 py-1 text-[11px] font-medium"}
                  >
                    Monthly
                  </button>
                  <button
                    type="button"
                    onClick={() => setBillingAnnual(true)}
                    className={billingAnnual ? "accent-btn px-2.5 py-1 text-[11px] font-semibold" : "cms-surface border px-2.5 py-1 text-[11px] font-medium"}
                  >
                    Annual · Save 20%
                  </button>
                </div>
                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                  {(sec.items || []).map((tier: any, idx: number) => {
                    const isFeatured = idx === 1 || (sec.items || []).length === 1;
                    const priceText = billingAnnual ? computeAnnualPriceLabel(tier.price) : tier.price;
                    return (
                      <div key={idx} className={isFeatured ? "cms-price-card cms-price-featured flex flex-col justify-between gap-3" : "cms-price-card flex flex-col justify-between gap-3"}>
                        <div className="space-y-2">
                          {isFeatured && (
                            <span className="accent-btn inline-block px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider">
                              Recommended
                            </span>
                          )}
                          <div className="flex items-center justify-between gap-2">
                            <strong className="text-sm">{tier.name}</strong>
                            {tier.badge && <span className="accent-badge rounded-full px-2 py-0.5 text-[10px] font-semibold">{tier.badge}</span>}
                          </div>
                          <div className="text-2xl font-bold">{priceText} <span className="cms-muted text-xs font-normal">{tier.period || ""}</span></div>
                          <ul className="cms-muted space-y-1 text-xs">
                            {(tier.features || []).map((f: string, fi: number) => (
                              <li key={fi}>✓ {f}</li>
                            ))}
                          </ul>
                        </div>
                        <button
                          type="button"
                          onClick={() => navigateTo(nextPage ? nextPage.slug : "shop")}
                          className="accent-btn w-full px-3 py-2 text-center text-xs font-semibold"
                        >
                          {tier.ctaLabel || "Select"}
                        </button>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
            {sec.type === "feature_split" && (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-6 items-center">
                <div className="space-y-2.5">
                  {sec.eyebrow && <div className="font-mono text-[10px] font-bold uppercase tracking-wider opacity-75">{sec.eyebrow}</div>}
                  <div className="text-base font-bold">{sec.title}</div>
                  <p className="cms-muted text-xs leading-relaxed">{sec.description}</p>
                  <ul className="space-y-1.5 text-xs pt-1">
                    {(sec.bullets || []).map((b: string, bi: number) => (
                      <li key={bi}>✓ {b}</li>
                    ))}
                  </ul>
                </div>
                <div className="cms-hero-specimen h-44 overflow-hidden">
                  {renderThemeSpecimenSvg(1)}
                </div>
              </div>
            )}`;
}

/**
 * Generates the archetype-adapted activePage Hero + Prose + Interactive Sections JSX expression.
 */
export function buildCmsActiveArticleJsxSource(
  extendedSectionsSource: string,
): string {
  return `  const primaryHeroCtaSlug = nextPage ? nextPage.slug : homeSlug;
  const secondaryHeroCtaSlug = publicPages.length > 2 ? publicPages[publicPages.length - 1].slug : primaryHeroCtaSlug;

  const activeHeroBlock = activePage ? (
    activeHeroStyle === "masthead_rule" || activeLayout === "editorial" || activeLayout === "magazine" ? (
      <section className="cms-hero cms-hero-masthead space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2 pb-2 border-b border-current/10 text-[11px] font-mono uppercase tracking-wider cms-muted">
          <span>{activePage.badge || "Edition"}</span>
          <span>{MICRO_THEME.siteTitle} · /{activePage.slug}</span>
        </div>
        <div className="grid grid-cols-1 md:grid-cols-12 gap-6 items-center">
          <div className="md:col-span-7 space-y-3">
            <h2 className="text-3xl font-bold tracking-tight sm:text-4xl">{activePage.title}</h2>
            <p className="cms-muted text-base leading-relaxed">{activePage.summary}</p>
            <div className="flex flex-wrap gap-2 pt-1">
              <button type="button" onClick={() => navigateTo(primaryHeroCtaSlug)} className="accent-btn px-4 py-2 text-xs font-semibold">
                {nextPage ? "Read " + nextPage.title : "Explore"} →
              </button>
              <button type="button" onClick={() => navigateTo(secondaryHeroCtaSlug)} className="cms-surface border px-3.5 py-2 text-xs font-medium">
                Archive &amp; Contact
              </button>
            </div>
          </div>
          <div className="md:col-span-5 cms-hero-specimen h-44 overflow-hidden">
            {renderThemeSpecimenSvg(0)}
          </div>
        </div>
      </section>
    ) : activeHeroStyle === "aurora_spotlight" || activeLayout === "showcase" ? (
      <section className="cms-hero cms-surface cms-hero-spotlight border p-6 sm:p-8 space-y-4">
        <span className="accent-badge inline-block rounded-full px-3 py-0.5 text-[11px] font-semibold">
          {activePage.badge} · /{activePage.slug}
        </span>
        <h2 className="text-3xl font-bold tracking-tight sm:text-4xl">{activePage.title}</h2>
        <p className="cms-muted mx-auto max-w-2xl text-base leading-relaxed">{activePage.summary}</p>
        <div className="flex flex-wrap justify-center gap-2.5">
          <button type="button" onClick={() => navigateTo(primaryHeroCtaSlug)} className="accent-btn px-4 py-2 text-xs font-semibold shadow-xs">
            Explore {nextPage ? nextPage.title : "Pages"} →
          </button>
          <button type="button" onClick={() => navigateTo("shop", true)} className="cms-surface border px-4 py-2 text-xs font-medium">
            Open Storefront
          </button>
        </div>
        <div className="cms-hero-specimen mx-auto max-w-2xl h-44 overflow-hidden mt-4">
          {renderThemeSpecimenSvg(0)}
        </div>
      </section>
    ) : (
      <section className="cms-hero cms-hero-split py-2">
        <div className="space-y-3.5">
          <span className="accent-badge inline-block rounded-full px-2.5 py-0.5 text-[11px] font-semibold">
            {activePage.badge || activeLayout}
          </span>
          <h2 className="text-3xl font-bold tracking-tight sm:text-4xl">{activePage.title}</h2>
          <p className="cms-muted text-base leading-relaxed">{activePage.summary}</p>
          <div className="flex flex-wrap gap-2.5 pt-1">
            <button type="button" onClick={() => navigateTo(primaryHeroCtaSlug)} className="accent-btn px-4 py-2 text-xs font-semibold shadow-xs">
              {nextPage ? "Next: " + nextPage.title : "Get Started"} →
            </button>
            <button type="button" onClick={() => navigateTo(secondaryHeroCtaSlug)} className="cms-surface border px-4 py-2 text-xs font-medium">
              Overview
            </button>
          </div>
        </div>
        <aside className="cms-hero-specimen">
          <div className="flex items-center justify-between px-3 py-2 border-b border-current/10 text-[10px] font-mono cms-muted">
            <span>{MICRO_THEME.siteTitle}</span>
            <span>/{activePage.slug}</span>
          </div>
          <div className="h-40 overflow-hidden border-b border-current/10">
            {renderThemeSpecimenSvg(0)}
          </div>
          <div className="p-2.5 grid grid-cols-2 gap-1.5">
            {publicPages.slice(0, 4).map((pg: CmsPage) => (
              <button
                key={pg.slug}
                type="button"
                onClick={() => navigateTo(pg.slug)}
                className={pg.slug === activePage.slug ? "accent-badge rounded px-2 py-1 text-left text-[10px] font-semibold truncate" : "cms-muted rounded border border-current/10 px-2 py-1 text-left text-[10px] truncate hover:opacity-80"}
              >
                /{pg.slug}
              </button>
            ))}
          </div>
        </aside>
      </section>
    )
  ) : null;

  const activeArticle = activePage ? (
    <div className="space-y-5">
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
      {activeHeroBlock}
      <section className="cms-surface border p-6 sm:p-8 shadow-sm">
        <div className="cms-prose grid gap-4 text-sm leading-relaxed">
          {activePage.body.map((para: string, idx: number) => (
            <p key={idx} className="leading-7">
              {para}
            </p>
          ))}
        </div>
        {(activePage.sections ?? []).map((sec: CmsSectionBlock, sIdx: number) => (
          <div key={sec.id} className={sIdx % 2 === 1 ? "cms-band cms-band-tint mt-8 space-y-3" : "cms-band mt-8 space-y-3"}>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-sm font-semibold tracking-tight">{sec.heading}</h3>
              {sec.type === "faq" && (
                <button
                  type="button"
                  onClick={() => setExpandAllFaq(!expandAllFaq)}
                  className="cms-surface border px-2.5 py-0.5 text-[10px] font-medium"
                >
                  {expandAllFaq ? "Collapse All" : "Expand All"}
                </button>
              )}
            </div>
            {sec.type === "stats" && (
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
                {sec.items.map((item, idx) => (
                  <div key={idx} className="cms-stat-cell">
                    <div className="cms-muted text-[11px] font-medium">{item.label}</div>
                    <div className="mt-1 text-xl font-bold tracking-tight">{item.value}</div>
                  </div>
                ))}
              </div>
            )}
            {sec.type === "cards" && (
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
                {sec.items.map((item, idx) => (
                  <div key={idx} className="cms-stat-cell space-y-1">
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
              <div className="divide-y divide-current/10">
                {sec.items.map((item, idx) => {
                  const faqKey = sec.id + "_" + idx;
                  const isOpen = expandAllFaq || openFaq === faqKey;
                  return (
                    <div key={idx} className="py-3">
                      <button
                        type="button"
                        aria-expanded={isOpen}
                        onClick={() => setOpenFaq(openFaq === faqKey ? null : faqKey)}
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
              <div className="cms-band-tint flex flex-wrap items-center justify-between gap-4">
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
                  {(sec.items || []).map((link: any) => {
                    const cleanHref = safeHref(link.href);
                    return (
                    <div key={link.id} className="flex items-stretch gap-2">
                      <a
                        href={cleanHref}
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
                        onClick={() => setShareTarget({ label: link.label, href: cleanHref })}
                        className="cms-surface border px-3 text-[11px] font-bold uppercase tracking-wide hover:opacity-80"
                      >
                        QR
                      </button>
                    </div>
                  );})}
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
            ${extendedSectionsSource}
          </div>
        ))}
        {activePage && (activePage.slug === "contact" || activePage.slug.startsWith("contact-")) && (`;
}
