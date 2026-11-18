// [LAYER: UI]
import type { CmsThemeManifest, ThemePageTemplate } from "./cms-theme-catalog-types.ts";

function esc(raw: unknown): string {
  return String(raw ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function renderSectionHtml(sec: Record<string, unknown>): string {
  const kind = String(sec.type ?? "");
  const heading = sec.heading ? `<h3>${esc(sec.heading)}</h3>` : "";
  if (kind === "feature_split") {
    const bullets = Array.isArray(sec.bullets) ? sec.bullets : [];
    return `<section class="card split">${heading}<div class="split-grid"><div>${
      sec.eyebrow ? `<div class="eyebrow">${esc(sec.eyebrow)}</div>` : ""
    }<h4>${esc(sec.title)}</h4><p>${esc(sec.description)}</p></div><ul class="list">${bullets
      .map((b) => `<li>${esc(b)}</li>`)
      .join("")}</ul></div></section>`;
  }
  if (kind === "stats" && Array.isArray(sec.items)) {
    return `<section class="card">${heading}<div class="grid-3">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<div class="stat"><div class="stat-val">${esc(it.value)}</div><div class="stat-lbl">${esc(it.label)}</div></div>`,
      )
      .join("")}</div></section>`;
  }
  if (kind === "timeline" && Array.isArray(sec.items)) {
    return `<section class="card">${heading}<div class="timeline">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<div class="tl-item"><span class="pill">${esc(it.phase)}</span><div><strong>${esc(it.title)}</strong><p>${esc(it.description)}</p></div></div>`,
      )
      .join("")}</div></section>`;
  }
  if (kind === "gallery" && Array.isArray(sec.items)) {
    return `<section class="card">${heading}<div class="grid-2">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<div class="plate"><div class="plate-art">${esc(it.aspect ?? "16:9")}</div><strong>${esc(it.title)}</strong><div class="muted">${esc(it.caption)}</div></div>`,
      )
      .join("")}</div></section>`;
  }
  if (kind === "pricing_tiers" && Array.isArray(sec.items)) {
    return `<section class="card">${heading}<div class="grid-2">${sec.items
      .map((it: Record<string, unknown>) => {
        const feats = Array.isArray(it.features) ? it.features : [];
        return `<div class="price-card"><div class="price-head"><strong>${esc(it.name)}</strong><span class="price">${esc(it.price)}</span></div><p class="muted">${esc(it.description)}</p><ul class="list">${feats
          .map((f) => `<li>${esc(f)}</li>`)
          .join("")}</ul><button type="button" class="btn">${esc(it.ctaLabel ?? "Select")}</button></div>`;
      })
      .join("")}</div></section>`;
  }
  if (kind === "faq" && Array.isArray(sec.items)) {
    return `<section class="card">${heading}${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<details open class="faq"><summary>${esc(it.question)}</summary><p>${esc(it.answer)}</p></details>`,
      )
      .join("")}</section>`;
  }
  if (kind === "testimonials" && Array.isArray(sec.items)) {
    return `<section class="card">${heading}<div class="grid-2">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<blockquote class="quote"><p>“${esc(it.quote)}”</p><footer><strong>${esc(it.author)}</strong> · ${esc(it.role)}</footer></blockquote>`,
      )
      .join("")}</div></section>`;
  }
  if (kind === "cta") {
    return `<section class="card cta-band">${heading}<p>${esc(sec.subtext)}</p><span class="btn">${esc(sec.buttonLabel ?? "Get Started")}</span></section>`;
  }
  if (Array.isArray(sec.items)) {
    return `<section class="card">${heading}<div class="grid-2">${sec.items
      .map(
        (it: Record<string, unknown>) =>
          `<div class="plate"><strong>${esc(it.title ?? it.label ?? "Item")}</strong><p class="muted">${esc(it.description ?? it.tag ?? "")}</p></div>`,
      )
      .join("")}</div></section>`;
  }
  return "";
}

/**
 * Generates a self-contained, CSP-safe sandboxed HTML preview document for a theme's starter pages.
 * Used as fallback or interactive page switcher when live container backend isn't reachable.
 */
export function buildSimulatedThemePreviewHtml(
  manifest: CmsThemeManifest,
  requestedSlug?: string,
): string {
  const activePage: ThemePageTemplate =
    manifest.templates.find((p) => p.slug === requestedSlug) ?? manifest.templates[0];
  const p = manifest.palette;
  const ty = manifest.typography;
  const v = manifest.visual;

  const navLinks = manifest.templates
    .map(
      (t) =>
        `<button type="button" class="nav-btn ${t.slug === activePage.slug ? "active" : ""}" onclick="window.parent.postMessage({type:'galxai-preview-page',slug:'${esc(t.slug)}'},'*')">${esc(t.badge || t.title)}</button>`,
    )
    .join("");

  const sectionsHtml = (activePage.sections ?? [])
    .filter((s): s is Record<string, unknown> => Boolean(s && typeof s === "object"))
    .map((s) => renderSectionHtml(s))
    .join("");

  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>${esc(manifest.name)} — ${esc(activePage.title)}</title>
<style>
  :root {
    --bg: ${p.bg}; --surface: ${p.surface}; --surface2: ${p.surface_2};
    --border: ${p.border}; --text: ${p.text}; --muted: ${p.muted};
    --accent: ${p.accent}; --accent2: ${p.accent_secondary}; --accentSolid: ${p.accent_solid};
    --rCard: ${v.radius_card_px}px; --rBtn: ${v.radius_button_px}px; --maxW: ${v.max_width_px}px;
  }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--bg); color: var(--text); font-family: ${ty.body_font}; font-size: ${ty.base_size_px}px; line-height: ${(ty.line_height_milli / 1000).toFixed(2)}; }
  h1,h2,h3,h4 { font-family: ${ty.heading_font}; font-weight: ${ty.heading_weight}; margin: 0 0 .5rem; }
  .shell { max-width: var(--maxW); margin: 0 auto; padding: 1.5rem 1.25rem 3.5rem; }
  header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 1rem; padding-bottom: 1rem; margin-bottom: 2rem; border-bottom: 1px solid var(--border); }
  .brand { font-weight: 700; font-size: 1.05rem; letter-spacing: -0.01em; }
  nav { display: flex; flex-wrap: wrap; gap: .5rem; }
  .nav-btn { cursor: pointer; background: transparent; color: var(--muted); border: 1px solid transparent; padding: .4rem .75rem; border-radius: var(--rBtn); font: inherit; font-size: .85rem; }
  .nav-btn.active, .nav-btn:hover { background: var(--surface); color: var(--text); border-color: var(--border); }
  .hero { padding: 2.25rem; border-radius: ${v.radius_hero_px}px; background: var(--surface); border: 1px solid var(--border); margin-bottom: 1.5rem; }
  .eyebrow { display: inline-block; font-size: .75rem; font-weight: 600; text-transform: uppercase; letter-spacing: .08em; color: var(--accent); margin-bottom: .5rem; }
  .hero h1 { font-size: clamp(1.75rem, 3.6vw, 2.65rem); line-height: 1.12; }
  .hero p.lead { color: var(--muted); font-size: 1.05rem; max-width: 62ch; margin: .75rem 0 1.25rem; }
  .btn { display: inline-block; padding: .55rem 1rem; border-radius: var(--rBtn); background: var(--accentSolid); color: #fff; font-weight: 600; font-size: .875rem; border: none; cursor: pointer; }
  .card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--rCard); padding: 1.4rem; margin-top: 1.25rem; }
  .grid-2 { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1rem; margin-top: .75rem; }
  .grid-3 { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: .85rem; margin-top: .75rem; }
  .split-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1.25rem; align-items: start; }
  .stat { padding: .85rem; border-radius: var(--rCard); background: var(--surface2); border: 1px solid var(--border); }
  .stat-val { font-size: 1.35rem; font-weight: 700; color: var(--accent); }
  .stat-lbl, .muted { color: var(--muted); font-size: .85rem; }
  .plate, .price-card, .quote { padding: 1rem; border-radius: var(--rCard); background: var(--surface2); border: 1px solid var(--border); margin: 0; }
  .plate-art { height: 76px; border-radius: calc(var(--rCard) / 2); background: linear-gradient(135deg, var(--accent), var(--accent2)); opacity: .25; display:flex; align-items:center; justify-content:center; font-size:.75rem; font-weight:600; margin-bottom:.65rem; }
  .price-head { display:flex; justify-content:space-between; align-items:baseline; margin-bottom:.4rem; }
  .price { font-size: 1.2rem; font-weight: 700; color: var(--accent); }
  .timeline { display: flex; flex-direction: column; gap: .85rem; margin-top: .75rem; }
  .tl-item { display: flex; gap: .85rem; align-items: flex-start; padding-bottom: .65rem; border-bottom: 1px solid var(--border); }
  .pill { font-size: .72rem; font-weight: 600; padding: .2rem .55rem; border-radius: 999px; background: var(--surface2); border: 1px solid var(--border); color: var(--accent); white-space: nowrap; }
  .faq { padding: .65rem 0; border-bottom: 1px solid var(--border); }
  .faq summary { cursor: pointer; font-weight: 600; }
  .list { margin: .5rem 0 0; padding-left: 1.15rem; color: var(--muted); }
  footer.colophon { margin-top: 2.5rem; padding-top: 1.25rem; border-top: 1px solid var(--border); display:flex; flex-wrap:wrap; justify-content:space-between; gap:1rem; font-size:.82rem; color:var(--muted); }
</style>
</head>
<body>
  <div class="shell">
    <header>
      <div class="brand">${esc(manifest.name)}</div>
      <nav>${navLinks}</nav>
    </header>
    <main>
      <section class="hero">
        <span class="eyebrow">${esc(activePage.badge || manifest.marketplace.genre.replaceAll("_", " "))}</span>
        <h1>${esc(activePage.title)}</h1>
        <p class="lead">${esc(activePage.summary)}</p>
        ${(activePage.body ?? []).map((para) => `<p>${esc(para)}</p>`).join("")}
        <div style="margin-top:1rem;"><span class="btn">${esc(manifest.marketplace.use_cases[0] ?? "Explore")}</span></div>
      </section>
      ${sectionsHtml}
    </main>
    <footer class="colophon">
      <span>${esc(manifest.name)} · ${esc(manifest.tagline)}</span>
      <span>${manifest.templates.length} starter pages · ${(manifest.marketplace.contrast_ratio_milli / 1000).toFixed(1)}:1 WCAG Contrast</span>
    </footer>
  </div>
</body>
</html>`;
}
