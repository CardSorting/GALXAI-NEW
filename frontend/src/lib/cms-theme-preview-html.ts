// [LAYER: UI]
import {
  renderThemeGalleryPlateSvg,
  renderThemeHeroSpecimenSvg,
  renderThemeLogoMarkSvg,
} from "./cms-theme-artwork.ts";
import {
  THEME_CATEGORY_LABELS,
  type CmsThemeManifest,
  type ThemePageTemplate,
} from "./cms-theme-catalog-types.ts";
import {
  PREVIEW_MICRO_INTERACTION_SCRIPT,
  buildThemePreviewCss,
} from "./cms-theme-preview-styles.ts";

function esc(raw: unknown): string {
  return String(raw ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function pageClickAttr(slug: string): string {
  return `onclick="window.parent.postMessage({type:'galxai-preview-page',slug:'${esc(slug)}'},'*')"`;
}

function computeAnnualPrice(raw: unknown): string {
  const s = String(raw ?? "").trim();
  const match = s.match(/^([^0-9]*)(\d+(?:\.\d+)?)(.*)$/);
  if (!match) return s;
  const num = Number(match[2]);
  if (!Number.isFinite(num) || num <= 0) return s;
  const discounted = Math.max(1, Math.round(num * 0.8));
  return `${match[1]}${discounted}${match[3]}`;
}

function renderSectionHtml(
  sec: Record<string, unknown>,
  idx: number,
  manifest: CmsThemeManifest,
  nextSlug: string,
): string {
  const kind = String(sec.type ?? "");
  const secId = `sec-${idx}`;
  const bandClass = idx % 2 === 1 ? "band band-tint" : "band";
  const heading = sec.heading ? `<h2 class="sec-h">${esc(sec.heading)}</h2>` : "";
  const subheading = sec.subheading ? `<p class="sec-sub">${esc(sec.subheading)}</p>` : "";

  if (kind === "stats" && Array.isArray(sec.items)) {
    return `<section id="${secId}" class="${bandClass}"><div class="sec-head-row"><div>${heading}${subheading}</div></div><div class="stats-strip">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<div class="stat-cell"><div class="stat-val">${esc(it.value)}</div><div class="stat-lbl">${esc(it.label)}</div></div>`,
      )
      .join("")}</div></section>`;
  }

  if (kind === "feature_split") {
    const bullets = Array.isArray(sec.bullets) ? sec.bullets : [];
    const reverse = idx % 2 === 1 ? "split-reverse" : "";
    const specimenSvg = renderThemeHeroSpecimenSvg(manifest, idx + 1);
    return `<section id="${secId}" class="${bandClass} band-split ${reverse}"><div class="split-copy">${
      sec.eyebrow ? `<div class="eyebrow">${esc(sec.eyebrow)}</div>` : ""
    }<h2 class="sec-h">${esc(sec.title || sec.heading || "Architecture")}</h2><p class="sec-sub">${esc(
      sec.description,
    )}</p><ul class="check-list">${bullets
      .map((b) => `<li><span class="chk" aria-hidden="true">✓</span><span>${esc(b)}</span></li>`)
      .join("")}</ul></div><div class="split-visual"><div class="visual-frame"><div class="vf-top"><span>${esc(
      manifest.visual.layout_mode.replaceAll("_", " "),
    )}</span><span>${esc(manifest.marketplace.genre.replaceAll("_", " "))}</span></div><div class="vf-svg-stage">${specimenSvg}</div><div class="vf-caption"><strong>${esc(
      sec.title || manifest.name,
    )}</strong><span class="pill">${esc(sec.eyebrow || manifest.category)}</span></div></div></div></section>`;
  }

  if (kind === "pricing_tiers" && Array.isArray(sec.items)) {
    return `<section id="${secId}" class="${bandClass}"><div class="sec-head-row"><div>${heading}${subheading}</div><div class="billing-toggle" role="group" aria-label="Billing cadence"><button type="button" class="bill-opt active" data-bill-mode="monthly">Monthly</button><button type="button" class="bill-opt" data-bill-mode="annual">Annual · Save 20%</button></div></div><div class="pricing-grid">${sec.items
      .map((it: Record<string, unknown>, tIdx: number) => {
        const feats = Array.isArray(it.features) ? it.features : [];
        const featured = tIdx === 1 || (sec.items as unknown[]).length === 1;
        const monthlyPrice = esc(it.price);
        const annualPrice = esc(computeAnnualPrice(it.price));
        return `<div class="price-card ${featured ? "price-featured" : ""}">${
          featured ? `<span class="tier-badge">Recommended</span>` : ""
        }<div class="price-head"><strong>${esc(it.name)}</strong><span class="price" data-price-monthly="${monthlyPrice}" data-price-annual="${annualPrice}">${monthlyPrice}</span></div><p class="muted">${esc(
          it.description,
        )}</p><ul class="check-list compact">${feats
          .map((f) => `<li><span class="chk" aria-hidden="true">✓</span><span>${esc(f)}</span></li>`)
          .join("")}</ul><button type="button" ${pageClickAttr(nextSlug)} class="btn ${
          featured ? "btn-primary" : "btn-outline"
        } full">${esc(it.ctaLabel ?? "Select Plan")}</button></div>`;
      })
      .join("")}</div></section>`;
  }

  if (kind === "gallery" && Array.isArray(sec.items)) {
    return `<section id="${secId}" class="${bandClass}"><div class="sec-head-row"><div>${heading}${subheading}</div><div class="filter-pills" role="group" aria-label="Filter gallery series"><button type="button" class="filter-pill active" data-gal-filter="all">All Plates</button><button type="button" class="filter-pill" data-gal-filter="featured">Featured</button><button type="button" class="filter-pill" data-gal-filter="study">Studies</button></div></div><div class="gallery-grid">${sec.items
      .map((it: Record<string, unknown>, pIdx: number) => {
        const series = pIdx % 2 === 0 ? "featured" : "study";
        return `<article class="plate" data-plate-series="${series}"><div class="plate-art">${renderThemeGalleryPlateSvg(
          manifest,
          pIdx,
        )}<span class="plate-ratio">${esc(it.aspect ?? "4:3")}</span></div><div class="plate-meta"><strong>${esc(
          it.title,
        )}</strong><div class="muted">${esc(it.caption)}</div></div></article>`;
      })
      .join("")}</div></section>`;
  }

  if (kind === "timeline" && Array.isArray(sec.items)) {
    return `<section id="${secId}" class="${bandClass}"><div class="sec-head-row"><div>${heading}${subheading}</div></div><ol class="timeline">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<li class="tl-item"><span class="tl-dot" aria-hidden="true"></span><div class="tl-card"><span class="pill">${esc(
            it.phase,
          )}</span><strong>${esc(it.title)}</strong><p class="muted">${esc(it.description)}</p></div></li>`,
      )
      .join("")}</ol></section>`;
  }

  if (kind === "testimonials" && Array.isArray(sec.items)) {
    return `<section id="${secId}" class="band band-tint"><div class="sec-head-row"><div>${heading}${subheading}</div></div><div class="quotes-grid">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<blockquote class="quote"><span class="q-mark" aria-hidden="true">“</span><p class="q-text">${esc(
            it.quote,
          )}</p><footer><strong>${esc(it.author)}</strong> · <span class="muted">${esc(
            it.role,
          )}</span></footer></blockquote>`,
      )
      .join("")}</div></section>`;
  }

  if (kind === "faq" && Array.isArray(sec.items)) {
    return `<section id="${secId}" class="${bandClass}"><div class="sec-head-row"><div>${heading}${subheading}</div><button type="button" class="btn btn-outline" data-faq-toggle="open">Expand All</button></div><div class="faq-list">${sec.items
      .map(
        (it: Record<string, unknown>, fIdx: number) =>
          `<details ${fIdx === 0 ? "open" : ""} class="faq"><summary>${esc(
            it.question,
          )}</summary><p>${esc(it.answer)}</p></details>`,
      )
      .join("")}</div></section>`;
  }

  if (kind === "cta") {
    return `<section id="${secId}" class="cta-banner"><div class="cta-copy"><h2>${esc(
      sec.heading || `Start with ${manifest.name}`,
    )}</h2><p>${esc(sec.subtext)}</p></div><div class="cta-actions"><button type="button" ${pageClickAttr(
      nextSlug,
    )} class="btn btn-primary">${esc(sec.buttonLabel ?? "Get Started")} →</button></div></section>`;
  }

  if (kind === "links" && Array.isArray(sec.items)) {
    return `<section id="${secId}" class="${bandClass}"><div class="sec-head-row"><div>${heading}${subheading}</div></div><div class="links-grid">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<div class="link-row"><span><strong>${esc(it.label)}</strong> <span class="muted">(${esc(
            it.platform ?? "link",
          )})</span></span><span class="pill">${esc(it.href)}</span></div>`,
      )
      .join("")}</div></section>`;
  }

  if (Array.isArray(sec.items)) {
    return `<section id="${secId}" class="${bandClass}"><div class="sec-head-row"><div>${heading}${subheading}</div></div><div class="cards-grid">${sec.items
      .map(
        (it: Record<string, unknown>, cIdx: number) =>
          `<div class="mini-card"><div class="mini-top"><span class="num">0${cIdx + 1}</span>${
            it.tag ? `<span class="pill">${esc(it.tag)}</span>` : ""
          }</div><strong>${esc(it.title ?? it.label ?? "Item")}</strong><p class="muted">${esc(
            it.description ?? "",
          )}</p></div>`,
      )
      .join("")}</div></section>`;
  }

  return "";
}

function renderHeroBlock(
  manifest: CmsThemeManifest,
  activePage: ThemePageTemplate,
  primaryTargetSlug: string,
  secondaryTargetSlug: string,
): string {
  const { hero_style, layout_mode } = manifest.visual;
  const primaryLabel = manifest.marketplace.use_cases[0] || "Explore Features";
  const secondaryLabel =
    manifest.templates.find((t) => t.slug === secondaryTargetSlug)?.badge || "View Guide";
  const heroTitle = esc(activePage.title);
  const heroSummary = esc(activePage.summary);
  const heroBody = (activePage.body ?? [])
    .map((para) => `<p class="body-p">${esc(para)}</p>`)
    .join("");
  const eyebrow = esc(activePage.badge || manifest.marketplace.genre.replaceAll("_", " "));
  const specimenArt = renderThemeHeroSpecimenSvg(manifest, 0);

  const ctas = `<div class="hero-ctas"><button type="button" ${pageClickAttr(
    primaryTargetSlug,
  )} class="btn btn-primary">${esc(primaryLabel)} →</button><button type="button" ${pageClickAttr(
    secondaryTargetSlug,
  )} class="btn btn-ghost">${esc(secondaryLabel)}</button></div>`;

  if (hero_style === "masthead_rule" || layout_mode === "editorial" || layout_mode === "magazine") {
    return `<section class="hero hero-masthead">
      <div class="masthead-bar"><span>${esc(THEME_CATEGORY_LABELS[manifest.category])}</span><span>Edition v${esc(
        manifest.version,
      )} · /${esc(activePage.slug)}</span></div>
      <div>
        <h1>${heroTitle}</h1>
        <p class="lead">${heroSummary}</p>
        ${heroBody}
      </div>
      <div class="masthead-art">${specimenArt}</div>
      <div class="masthead-foot">${ctas}<span class="muted">${(
        manifest.marketplace.contrast_ratio_milli / 1000
      ).toFixed(1)}:1 WCAG · ${esc(manifest.marketplace.ideal_team_size ?? "")}</span></div>
    </section>`;
  }

  if (hero_style === "aurora_spotlight" || layout_mode === "showcase") {
    return `<section class="hero hero-spotlight">
      <span class="eyebrow-pill">${eyebrow} · v${esc(manifest.version)}</span>
      <h1>${heroTitle}</h1>
      <p class="lead centered">${heroSummary}</p>
      ${ctas}
      <div class="spotlight-stage-art">${specimenArt}</div>
      <div class="stage-frame">
        ${manifest.marketplace.use_cases
          .slice(0, 3)
          .map(
            (uc, idx) =>
              `<div class="stage-cell"><span class="eyebrow">0${idx + 1}</span><strong>${esc(uc)}</strong></div>`,
          )
          .join("")}
      </div>
    </section>`;
  }

  if (
    hero_style === "split_asymmetric" ||
    layout_mode === "split_hero" ||
    layout_mode === "storefront_grid" ||
    layout_mode === "studio_bento"
  ) {
    return `<section class="hero hero-split">
      <div class="hero-copy">
        <span class="eyebrow">${eyebrow}</span>
        <h1>${heroTitle}</h1>
        <p class="lead">${heroSummary}</p>
        ${heroBody}
        ${ctas}
        <div class="trust-row">${manifest.marketplace.professions
          .slice(0, 3)
          .map((p) => `<span class="trust-chip">✓ ${esc(p)}</span>`)
          .join("")}</div>
      </div>
      <aside class="hero-specimen" aria-label="Featured layout specimen">
        <div class="spec-head">
          <span>${esc(manifest.name)} · /${esc(activePage.slug)}</span>
          <div class="spec-tabs" role="tablist" aria-label="Specimen views">
            <button type="button" class="spec-tab active" data-spec-tab="visual">Visual</button>
            <button type="button" class="spec-tab" data-spec-tab="pages">Routes (${manifest.templates.length})</button>
          </div>
        </div>
        <div class="spec-pane active" data-spec-pane="visual">
          <div class="spec-art-wrap">${specimenArt}</div>
          <div class="spec-body">
            <strong>${esc(manifest.tagline)}</strong>
            <span class="muted">${esc(manifest.marketplace.ideal_team_size || manifest.author)}</span>
          </div>
        </div>
        <div class="spec-pane" data-spec-pane="pages">
          <div class="spec-body">
            <div class="spec-mini-grid">
              ${manifest.templates
                .slice(0, 4)
                .map(
                  (t) =>
                    `<button type="button" ${pageClickAttr(t.slug)} class="spec-link ${
                      t.slug === activePage.slug ? "active" : ""
                    }"><span>/${esc(t.slug)}</span><small>${esc(t.badge || t.title)}</small></button>`,
                )
                .join("")}
            </div>
          </div>
        </div>
      </aside>
    </section>`;
  }

  return `<section class="hero hero-elevated">
    <div>
      <span class="eyebrow">${eyebrow}</span>
      <h1>${heroTitle}</h1>
      <p class="lead">${heroSummary}</p>
      ${heroBody}
      ${ctas}
    </div>
    <div class="masthead-art">${specimenArt}</div>
  </section>`;
}

/**
 * Generates a self-contained, CSP-safe multi-section interactive HTML site preview faithful to
 * the theme's layout_mode, hero_style, header_style, footer_style, and domain visual craft.
 */
export function buildSimulatedThemePreviewHtml(
  manifest: CmsThemeManifest,
  requestedSlug?: string,
): string {
  const templates = manifest.templates;
  const activeIdx = Math.max(
    0,
    templates.findIndex((p) => p.slug === requestedSlug),
  );
  const activePage = templates[activeIdx] ?? templates[0];
  const nextPage = templates[(activeIdx + 1) % templates.length] ?? activePage;
  const prevPage = templates[(activeIdx - 1 + templates.length) % templates.length] ?? activePage;
  const v = manifest.visual;

  const showPromoBar = v.layout_mode === "storefront_grid" || manifest.category === "product_landing";
  const ctaSlug = templates[templates.length - 1]?.slug ?? activePage.slug;
  const sections = (activePage.sections ?? []).filter(
    (s): s is Record<string, unknown> => Boolean(s && typeof s === "object"),
  );
  const sectionsHtml = sections.map((s, idx) => renderSectionHtml(s, idx, manifest, nextPage.slug)).join("");
  const heroHtml = renderHeroBlock(manifest, activePage, nextPage.slug, ctaSlug);
  const brandLogoSvg = renderThemeLogoMarkSvg(manifest);

  const navButtons = templates
    .map(
      (t) =>
        `<button type="button" class="nav-btn ${t.slug === activePage.slug ? "active" : ""}" ${pageClickAttr(
          t.slug,
        )}>${esc(t.badge || t.title)}</button>`,
    )
    .join("");

  const docsSidebarHtml =
    v.layout_mode === "docs"
      ? `<aside class="docs-rail">
          <div class="rail-box">
            <div class="rail-title">Documentation</div>
            ${templates
              .map(
                (t) =>
                  `<button type="button" class="rail-link ${
                    t.slug === activePage.slug ? "active" : ""
                  }" ${pageClickAttr(t.slug)}>${esc(t.title)}</button>`,
              )
              .join("")}
          </div>
          <div class="rail-box">
            <div class="rail-title">On This Page</div>
            ${sections
              .map(
                (s, i) =>
                  `<a class="rail-anchor" href="#sec-${i}">${esc(s.heading || s.title || s.type)}</a>`,
              )
              .join("")}
          </div>
        </aside>`
      : "";

  const pagerHtml =
    templates.length > 1
      ? `<nav class="page-flow-pager" aria-label="Page sequence">
          <button type="button" class="btn btn-outline" ${pageClickAttr(prevPage.slug)}>← ${esc(
            prevPage.title,
          )}</button>
          <span class="muted">Page ${activeIdx + 1} of ${templates.length}</span>
          <button type="button" class="btn btn-primary" ${pageClickAttr(nextPage.slug)}>Next: ${esc(
            nextPage.title,
          )} →</button>
        </nav>`
      : "";

  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>${esc(manifest.name)} — ${esc(activePage.title)}</title>
${buildThemePreviewCss(manifest)}
</head>
<body>
  ${showPromoBar ? `<div class="promo-bar">✦ ${esc(manifest.name)} · ${esc(manifest.marketplace.use_cases[0] ?? "Flagship Edition")} — Now Available</div>` : ""}
  <header class="topbar header-${esc(v.header_style)}">
    <div class="topbar-inner">
      <div class="brand"><span class="brand-mark">${brandLogoSvg}</span><span>${esc(manifest.name)}</span></div>
      <nav class="main-nav">${navButtons}</nav>
      <button type="button" ${pageClickAttr(ctaSlug)} class="btn btn-primary">${esc(
        manifest.marketplace.use_cases[0] ?? "Get Started",
      )}</button>
    </div>
  </header>
  <div class="shell">
    <div class="${v.layout_mode === "docs" ? "docs-layout" : ""}">
      ${docsSidebarHtml}
      <main>
        ${heroHtml}
        ${sectionsHtml}
        ${pagerHtml}
      </main>
    </div>
  </div>
  <footer class="site-footer footer-${esc(v.footer_style)}">
    <div class="footer-inner">
      <div><strong style="color:var(--text)">${esc(manifest.name)}</strong><p style="margin:.4rem 0 0">${esc(
        manifest.tagline,
      )}</p></div>
      <div><strong style="color:var(--text);font-size:.75rem;text-transform:uppercase">Starter Pages</strong><div class="footer-links">${templates
        .map((t) => `<button type="button" class="f-link" ${pageClickAttr(t.slug)}>${esc(t.title)}</button>`)
        .join("")}</div></div>
      <div><strong style="color:var(--text);font-size:.75rem;text-transform:uppercase">Highlights</strong><div class="footer-links">${manifest.marketplace.use_cases
        .map((u) => `<span>${esc(u)}</span>`)
        .join("")}</div></div>
    </div>
  </footer>
  <div id="preview-toast" class="preview-toast" role="status" aria-live="polite"></div>
  ${PREVIEW_MICRO_INTERACTION_SCRIPT}
</body>
</html>`;
}
