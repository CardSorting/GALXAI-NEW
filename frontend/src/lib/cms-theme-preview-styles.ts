// [LAYER: UI]
import type { CmsThemeManifest } from "./cms-theme-catalog-types.ts";

/**
 * Generates archetype-aware preview CSS eliminating flat uniform borders in favor of
 * layered surfaces, typographic contrast, editorial drop caps, and specimen depth.
 */
export function buildThemePreviewCss(manifest: CmsThemeManifest): string {
  const p = manifest.palette;
  const ty = manifest.typography;
  const v = manifest.visual;
  const isEditorial = v.layout_mode === "editorial" || v.layout_mode === "magazine";

  return `<style>
  :root {
    --bg: ${p.bg}; --surface: ${p.surface}; --surface2: ${p.surface_2};
    --border: ${p.border}; --text: ${p.text}; --muted: ${p.muted};
    --accent: ${p.accent}; --accent2: ${p.accent_secondary}; --accentSolid: ${p.accent_solid};
    --hStart: ${p.hero_title_start}; --hEnd: ${p.hero_title_end};
    --rCard: ${v.radius_card_px}px; --rHero: ${v.radius_hero_px}px; --rBtn: ${v.radius_button_px}px; --maxW: ${v.max_width_px}px;
  }
  * { box-sizing: border-box; }
  html { scroll-behavior: smooth; }
  body {
    margin: 0;
    background:
      radial-gradient(920px 360px at 85% -12%, color-mix(in srgb, var(--accent) 12%, transparent), transparent 65%),
      radial-gradient(720px 320px at 10% 18%, color-mix(in srgb, var(--accent2) 9%, transparent), transparent 60%),
      var(--bg);
    color: var(--text);
    font-family: ${ty.body_font};
    font-size: ${ty.base_size_px}px;
    line-height: ${(ty.line_height_milli / 1000).toFixed(2)};
    -webkit-font-smoothing: antialiased;
  }
  h1,h2,h3,h4 {
    font-family: ${ty.heading_font};
    font-weight: ${ty.heading_weight};
    margin: 0 0 .55rem;
    letter-spacing: -0.025em;
  }
  .promo-bar {
    background: linear-gradient(90deg, var(--accentSolid), color-mix(in srgb, var(--accentSolid) 80%, var(--accent2)));
    color: #fff;
    text-align: center;
    padding: .45rem 1rem;
    font-size: .78rem;
    font-weight: 600;
    letter-spacing: .015em;
  }
  header.topbar {
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface2) 86%, transparent);
    backdrop-filter: blur(14px);
    position: sticky;
    top: 0;
    z-index: 30;
  }
  header.header-minimal_border { position: static; background: transparent; backdrop-filter: none; }
  header.header-bold_bar { border-bottom: 2px solid var(--accent); background: var(--surface); }
  header.header-centered_editorial .topbar-inner { flex-direction: column; text-align: center; padding: 1.15rem 1.25rem; }
  .topbar-inner {
    max-width: var(--maxW);
    margin: 0 auto;
    padding: .82rem 1.35rem;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: .9rem;
  }
  .brand {
    font-family: ${ty.heading_font};
    font-weight: 700;
    font-size: 1.05rem;
    display: inline-flex;
    align-items: center;
    gap: .55rem;
    letter-spacing: -0.02em;
  }
  .brand-mark { display: inline-flex; align-items: center; justify-content: center; width: 28px; height: 28px; border-radius: 7px; background: color-mix(in srgb, var(--accent) 12%, var(--surface)); border: 1px solid color-mix(in srgb, var(--accent) 28%, var(--border)); }
  nav.main-nav { display: flex; flex-wrap: wrap; gap: .3rem; align-items: center; }
  .nav-btn {
    cursor: pointer;
    background: transparent;
    color: var(--muted);
    border: 1px solid transparent;
    padding: .38rem .75rem;
    border-radius: var(--rBtn);
    font: inherit;
    font-size: .83rem;
    font-weight: 500;
    transition: color .15s, background-color .15s, border-color .15s;
  }
  .nav-btn:hover { color: var(--text); background: color-mix(in srgb, var(--surface) 75%, transparent); }
  .nav-btn.active { background: var(--surface); color: var(--text); border-color: var(--border); box-shadow: 0 2px 8px rgba(0,0,0,0.04); }

  .shell { max-width: var(--maxW); margin: 0 auto; padding: 2.25rem 1.35rem 4.25rem; }
  .docs-layout { display: grid; grid-template-columns: 235px minmax(0, 1fr); gap: 2.25rem; align-items: start; }
  .docs-rail { position: sticky; top: 4.5rem; display: flex; flex-direction: column; gap: 1.15rem; }
  .rail-box { border-left: 2px solid var(--border); padding: .25rem 0 .25rem .9rem; display: flex; flex-direction: column; gap: .3rem; }
  .rail-title { font-size: .7rem; font-weight: 700; text-transform: uppercase; letter-spacing: .09em; color: var(--muted); margin-bottom: .3rem; }
  .rail-link, .rail-anchor { text-align: left; background: transparent; border: none; padding: .34rem .55rem; border-radius: 6px; font: inherit; font-size: .82rem; color: var(--muted); text-decoration: none; cursor: pointer; transition: color .15s, background-color .15s; }
  .rail-link.active { background: color-mix(in srgb, var(--accent) 12%, var(--surface)); color: var(--accent); font-weight: 600; }
  .rail-anchor:hover, .rail-link:hover { color: var(--text); }

  .hero { margin-bottom: 3rem; }
  .hero h1 {
    font-size: clamp(2.1rem, 4.4vw, 3.35rem);
    line-height: 1.07;
    margin-bottom: .85rem;
    background: linear-gradient(125deg, var(--hStart) 10%, var(--hEnd) 95%);
    -webkit-background-clip: text;
    background-clip: text;
    color: var(--text);
  }
  .hero p.lead { color: var(--muted); font-size: 1.1rem; max-width: 58ch; margin: 0 0 1.05rem; }
  .hero p.lead.centered { margin-left: auto; margin-right: auto; }
  .hero .body-p { color: var(--text); opacity: .88; max-width: 60ch; margin: 0 0 .9rem; }
  ${isEditorial ? `.hero .body-p:first-of-type::first-letter { float: left; font-family: ${ty.heading_font}; font-size: 3.1em; line-height: .82; padding: .08em .18em 0 0; font-weight: 700; color: var(--accent); }` : ""}

  .hero-split { display: grid; grid-template-columns: minmax(0, 1.05fr) minmax(0, 0.95fr); gap: 2.35rem; align-items: center; }
  .hero-specimen {
    position: relative;
    border: 1px solid color-mix(in srgb, var(--accent) 22%, var(--border));
    border-radius: var(--rHero);
    background: var(--surface);
    overflow: hidden;
    box-shadow: 0 26px 60px -18px rgba(0,0,0,0.16), 0 8px 20px -10px color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .spec-head { padding: .7rem 1rem; border-bottom: 1px solid var(--border); display: flex; align-items: center; justify-content: space-between; font-size: .76rem; font-weight: 600; background: var(--surface2); gap: .5rem; }
  .spec-tabs { display: inline-flex; gap: .25rem; }
  .spec-tab { cursor: pointer; border: none; background: transparent; color: var(--muted); padding: .22rem .55rem; border-radius: 999px; font: inherit; font-size: .72rem; font-weight: 600; }
  .spec-tab.active { background: var(--surface); color: var(--text); box-shadow: 0 1px 4px rgba(0,0,0,0.08); }
  .spec-art-wrap { width: 100%; height: 225px; overflow: hidden; border-bottom: 1px solid var(--border); background: var(--bg); }
  .spec-art-wrap svg { display: block; width: 100%; height: 100%; object-fit: cover; }
  .spec-body { padding: 1rem; display: flex; flex-direction: column; gap: .7rem; }
  .spec-pane { display: none; }
  .spec-pane.active { display: block; }
  .spec-mini-grid { display: grid; grid-template-columns: 1fr 1fr; gap: .5rem; }
  .spec-link { text-align: left; cursor: pointer; border: 1px solid var(--border); border-radius: calc(var(--rCard) * .72); background: var(--bg); color: var(--text); padding: .55rem .7rem; display: flex; flex-direction: column; gap: .15rem; font: inherit; font-size: .76rem; transition: border-color .15s, transform .15s; }
  .spec-link:hover { border-color: var(--accent); transform: translateY(-1px); }
  .spec-link.active { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, var(--surface)); }
  .spec-link small { color: var(--muted); font-size: .7rem; }

  .hero-spotlight {
    text-align: center;
    position: relative;
    padding: 3rem 1.75rem 2rem;
    border-radius: var(--rHero);
    background:
      radial-gradient(640px 260px at 50% 0%, color-mix(in srgb, var(--accent) 22%, transparent), transparent 72%),
      var(--surface);
    border: 1px solid color-mix(in srgb, var(--accent) 20%, var(--border));
    box-shadow: 0 24px 54px -20px rgba(0,0,0,0.14);
    overflow: hidden;
  }
  .hero-spotlight .hero-ctas { justify-content: center; }
  .spotlight-stage-art { max-width: 680px; height: 210px; margin: 1.75rem auto 0; border-radius: var(--rCard); border: 1px solid var(--border); overflow: hidden; box-shadow: 0 18px 36px -14px rgba(0,0,0,0.16); background: var(--bg); }
  .eyebrow-pill { display: inline-flex; align-items: center; gap: .35rem; border: 1px solid color-mix(in srgb, var(--accent) 30%, var(--border)); background: color-mix(in srgb, var(--accent) 10%, var(--surface2)); padding: .26rem .8rem; border-radius: 999px; font-size: .74rem; font-weight: 600; color: var(--accent); margin-bottom: .95rem; }
  .stage-frame { margin-top: 1.5rem; display: grid; grid-template-columns: repeat(3, 1fr); gap: .85rem; text-align: left; max-width: 780px; margin-left: auto; margin-right: auto; }
  .stage-cell { padding: .85rem 1rem; border-radius: calc(var(--rCard) * .8); background: color-mix(in srgb, var(--bg) 82%, transparent); border: 1px solid var(--border); display: flex; flex-direction: column; gap: .25rem; font-size: .84rem; }

  .hero-masthead { border-top: 3px solid var(--text); border-bottom: 1px solid var(--border); padding: 2rem 0 2.25rem; display: grid; grid-template-columns: minmax(0, 1.35fr) minmax(0, 0.85fr); gap: 2rem; align-items: center; }
  .masthead-bar { grid-column: 1 / -1; display: flex; justify-content: space-between; font-size: .76rem; font-weight: 700; text-transform: uppercase; letter-spacing: .09em; color: var(--accent); padding-bottom: .75rem; border-bottom: 1px solid var(--border); }
  .masthead-art { border-radius: var(--rCard); overflow: hidden; border: 1px solid var(--border); height: 220px; background: var(--surface); }
  .masthead-foot { grid-column: 1 / -1; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 1rem; padding-top: 1rem; border-top: 1px solid var(--border); }
  .hero-elevated { padding: 2.35rem; border-radius: var(--rHero); background: var(--surface); border: 1px solid var(--border); display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(0, .8fr); gap: 2rem; align-items: center; }
  .hero-ctas { display: flex; flex-wrap: wrap; gap: .7rem; margin-top: 1.25rem; }
  .trust-row { display: flex; flex-wrap: wrap; gap: .9rem; margin-top: 1.15rem; font-size: .79rem; color: var(--muted); }
  .eyebrow { display: inline-block; font-size: .72rem; font-weight: 700; text-transform: uppercase; letter-spacing: .09em; color: var(--accent); margin-bottom: .45rem; }
  .btn { display: inline-flex; align-items: center; justify-content: center; gap: .4rem; padding: .58rem 1.15rem; border-radius: var(--rBtn); font: inherit; font-weight: 600; font-size: .85rem; cursor: pointer; border: 1px solid transparent; text-decoration: none; transition: transform .15s, box-shadow .15s, background-color .15s; }
  .btn:hover { transform: translateY(-1px); }
  .btn-primary { background: var(--accentSolid); color: #fff; box-shadow: 0 6px 16px -6px color-mix(in srgb, var(--accentSolid) 65%, transparent); }
  .btn-outline, .btn-ghost { background: var(--surface); color: var(--text); border-color: var(--border); }
  .btn.full { width: 100%; margin-top: auto; }

  .band { padding: 2.75rem 0; border-top: 1px solid color-mix(in srgb, var(--border) 65%, transparent); }
  .band-tint {
    background: color-mix(in srgb, var(--surface) 88%, var(--accent) 4%);
    margin: .75rem -1.25rem;
    padding: 2.5rem 1.25rem;
    border-radius: var(--rHero);
    border: 1px solid color-mix(in srgb, var(--border) 70%, transparent);
  }
  .sec-head-row { display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: 1rem; margin-bottom: 1.35rem; }
  .sec-h { font-size: clamp(1.35rem, 2.4vw, 1.7rem); margin-bottom: .35rem; }
  .sec-sub { color: var(--muted); font-size: .96rem; max-width: 60ch; margin: 0; }
  .filter-pills, .billing-toggle { display: inline-flex; align-items: center; gap: .25rem; padding: .22rem; border-radius: 999px; background: var(--surface); border: 1px solid var(--border); }
  .filter-pill, .bill-opt { cursor: pointer; border: none; background: transparent; color: var(--muted); padding: .3rem .75rem; border-radius: 999px; font: inherit; font-size: .76rem; font-weight: 600; transition: background-color .15s, color .15s; }
  .filter-pill.active, .bill-opt.active { background: var(--accentSolid); color: #fff; }

  .stats-strip { display: grid; grid-template-columns: repeat(auto-fit, minmax(165px, 1fr)); gap: 1.5rem; padding: 1.25rem 0; }
  .stat-cell { border-left: 2px solid var(--accent); padding-left: 1rem; }
  .stat-val { font-size: 1.65rem; font-weight: 700; letter-spacing: -0.03em; color: var(--text); }
  .stat-lbl, .muted { color: var(--muted); font-size: .84rem; }

  .band-split { display: grid; grid-template-columns: repeat(auto-fit, minmax(275px, 1fr)); gap: 2.5rem; align-items: center; }
  .band-split.split-reverse .split-copy { order: 2; }
  .check-list { list-style: none; padding: 0; margin: 1rem 0 0; display: flex; flex-direction: column; gap: .55rem; font-size: .92rem; }
  .check-list.compact { font-size: .83rem; margin: .65rem 0 1.15rem; }
  .check-list li { display: flex; gap: .55rem; align-items: flex-start; }
  .chk { color: var(--accent); font-weight: 700; }
  .visual-frame { border: 1px solid var(--border); border-radius: var(--rHero); background: var(--surface); overflow: hidden; box-shadow: 0 20px 44px -18px rgba(0,0,0,0.12); }
  .vf-top { display: flex; justify-content: space-between; align-items: center; padding: .6rem .95rem; font-size: .72rem; color: var(--muted); border-bottom: 1px solid var(--border); background: var(--surface2); text-transform: uppercase; letter-spacing: .06em; }
  .vf-svg-stage { height: 205px; width: 100%; background: var(--bg); border-bottom: 1px solid var(--border); }
  .vf-caption { padding: .85rem 1rem; display: flex; justify-content: space-between; align-items: center; gap: .75rem; font-size: .82rem; }

  .gallery-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 1.25rem; }
  .plate { border-radius: var(--rCard); background: var(--surface); border: 1px solid var(--border); overflow: hidden; transition: transform .2s, box-shadow .2s; }
  .plate:hover { transform: translateY(-3px); box-shadow: 0 16px 34px -14px rgba(0,0,0,0.14); }
  .plate[hidden] { display: none; }
  .plate-art { position: relative; height: 155px; overflow: hidden; border-bottom: 1px solid var(--border); background: var(--bg); }
  .plate-art svg { width: 100%; height: 100%; display: block; }
  .plate-ratio { position: absolute; right: .65rem; bottom: .6rem; font-size: .68rem; font-weight: 700; background: color-mix(in srgb, var(--surface) 88%, transparent); backdrop-filter: blur(6px); color: var(--text); padding: .18rem .5rem; border-radius: 999px; border: 1px solid var(--border); }
  .plate-meta { padding: .95rem 1.05rem; }

  .cards-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 1.5rem 2rem; }
  .mini-card { padding: .25rem 0 0 .85rem; border-left: 2px solid color-mix(in srgb, var(--accent) 45%, var(--border)); }
  .mini-top { display: flex; justify-content: space-between; align-items: center; margin-bottom: .45rem; }
  .num { font-size: .74rem; font-weight: 700; letter-spacing: .06em; color: var(--accent); }

  .pricing-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(245px, 1fr)); gap: 1.25rem; align-items: stretch; }
  .price-card { border: 1px solid var(--border); border-radius: var(--rHero); background: var(--surface); padding: 1.5rem; display: flex; flex-direction: column; position: relative; transition: transform .18s; }
  .price-featured { border: 2px solid var(--accent); background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 7%, var(--surface)), var(--surface)); box-shadow: 0 22px 44px -18px color-mix(in srgb, var(--accent) 32%, transparent); transform: translateY(-4px); }
  .tier-badge { align-self: flex-start; font-size: .68rem; font-weight: 700; text-transform: uppercase; letter-spacing: .06em; padding: .2rem .6rem; border-radius: 999px; background: var(--accentSolid); color: #fff; margin-bottom: .65rem; }
  .price-head { display: flex; justify-content: space-between; align-items: baseline; margin-bottom: .45rem; gap: .5rem; }
  .price { font-size: 1.55rem; font-weight: 700; letter-spacing: -0.02em; color: var(--accent); }

  .quotes-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(250px, 1fr)); gap: 1.5rem; }
  .quote { margin: 0; padding: .25rem 0 .25rem 1.15rem; border-left: 3px solid var(--accent); }
  .q-mark { font-size: 2.1rem; line-height: .9; color: var(--accent); display: block; font-family: Georgia, serif; }
  .q-text { margin: .35rem 0 .75rem; font-size: 1rem; line-height: 1.55; }

  .timeline { list-style: none; padding: 0 0 0 1.4rem; margin: 0; border-left: 2px solid color-mix(in srgb, var(--accent) 55%, var(--border)); display: flex; flex-direction: column; gap: 1.35rem; }
  .tl-item { position: relative; }
  .tl-dot { position: absolute; left: -1.78rem; top: .32rem; width: 11px; height: 11px; border-radius: 999px; background: var(--accent); box-shadow: 0 0 0 4px var(--bg); }
  .tl-card { display: flex; flex-direction: column; gap: .28rem; }
  .pill { align-self: flex-start; font-size: .7rem; font-weight: 600; padding: .16rem .55rem; border-radius: 999px; background: color-mix(in srgb, var(--accent) 10%, var(--surface)); border: 1px solid color-mix(in srgb, var(--accent) 26%, var(--border)); color: var(--accent); }

  .faq-list { display: flex; flex-direction: column; }
  .faq { border-top: 1px solid var(--border); padding: .95rem 0; }
  .faq:last-child { border-bottom: 1px solid var(--border); }
  .faq summary { cursor: pointer; font-weight: 600; list-style: none; display: flex; justify-content: space-between; align-items: center; gap: 1rem; }
  .faq summary::after { content: "+"; font-size: 1.1rem; color: var(--accent); font-weight: 500; }
  .faq[open] summary::after { content: "−"; }
  .faq p { margin: .6rem 0 0; color: var(--muted); font-size: .92rem; max-width: 68ch; }

  .links-grid { display: flex; flex-direction: column; gap: .6rem; }
  .link-row { border: 1px solid var(--border); border-radius: var(--rCard); background: var(--surface); padding: .85rem 1.05rem; display: flex; justify-content: space-between; align-items: center; gap: .5rem; }

  .cta-banner {
    margin: 2.75rem 0 1rem;
    padding: 2.35rem;
    border-radius: var(--rHero);
    background: linear-gradient(135deg, color-mix(in srgb, var(--accent) 14%, var(--surface)), color-mix(in srgb, var(--accent2) 10%, var(--surface)));
    border: 1px solid color-mix(in srgb, var(--accent) 42%, var(--border));
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 1.5rem;
  }
  .cta-banner p { margin: 0; color: var(--muted); max-width: 52ch; }
  .page-flow-pager { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: .75rem; margin-top: 2.25rem; padding-top: 1.35rem; border-top: 1px solid var(--border); }
  footer.site-footer { border-top: 1px solid var(--border); background: var(--surface); padding: 2.5rem 1.35rem; font-size: .84rem; color: var(--muted); }
  .footer-inner { max-width: var(--maxW); margin: 0 auto; display: grid; grid-template-columns: 1.4fr 1fr 1fr; gap: 1.75rem; }
  footer.footer-minimal .footer-inner { grid-template-columns: 1fr; text-align: center; }
  footer.footer-editorial_colophon { border-top: 3px solid var(--text); }
  .footer-links { display: flex; flex-direction: column; gap: .38rem; margin-top: .5rem; }
  .f-link { background: transparent; border: none; padding: 0; text-align: left; color: var(--muted); cursor: pointer; font: inherit; font-size: .82rem; }
  .f-link:hover { color: var(--accent); }
  .preview-toast { position: fixed; right: 1rem; bottom: 1rem; z-index: 60; border-radius: 999px; background: var(--text); color: var(--bg); padding: .5rem 1rem; font-size: .78rem; font-weight: 600; box-shadow: 0 12px 28px rgba(0,0,0,0.24); opacity: 0; transform: translateY(8px); pointer-events: none; transition: opacity .18s, transform .18s; }
  .preview-toast.show { opacity: 1; transform: translateY(0); }

  @media (max-width: 780px) {
    .hero-split, .hero-masthead, .hero-elevated, .docs-layout, .footer-inner, .stage-grid { grid-template-columns: 1fr; }
    .docs-rail { position: static; }
    .band-split.split-reverse .split-copy { order: 0; }
    .price-featured { transform: none; }
  }
  @media (max-width: 520px) {
    .topbar-inner { flex-direction: column; align-items: flex-start; }
    .hero h1 { font-size: 1.85rem; }
  }
</style>`;
}

/**
 * Tiny client-side micro-interaction script embedded ONLY in the sandboxed UI live demo preview.
 */
export const PREVIEW_MICRO_INTERACTION_SCRIPT = `<script>
(function(){
  var toastEl = document.getElementById('preview-toast');
  var toastTimer = null;
  function notify(msg){
    if(!toastEl) return;
    toastEl.textContent = msg;
    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function(){ toastEl.classList.remove('show'); }, 2200);
  }
  document.addEventListener('click', function(ev){
    var specBtn = ev.target.closest('[data-spec-tab]');
    if(specBtn){
      var box = specBtn.closest('.hero-specimen');
      if(box){
        var target = specBtn.getAttribute('data-spec-tab');
        box.querySelectorAll('[data-spec-tab]').forEach(function(b){ b.classList.toggle('active', b === specBtn); });
        box.querySelectorAll('[data-spec-pane]').forEach(function(p){ p.classList.toggle('active', p.getAttribute('data-spec-pane') === target); });
      }
      return;
    }
    var billBtn = ev.target.closest('[data-bill-mode]');
    if(billBtn){
      var sec = billBtn.closest('section');
      if(sec){
        var mode = billBtn.getAttribute('data-bill-mode');
        sec.querySelectorAll('[data-bill-mode]').forEach(function(b){ b.classList.toggle('active', b === billBtn); });
        sec.querySelectorAll('[data-price-monthly]').forEach(function(el){
          el.textContent = mode === 'annual' ? el.getAttribute('data-price-annual') : el.getAttribute('data-price-monthly');
        });
        notify(mode === 'annual' ? 'Switched to Annual billing (20% savings)' : 'Switched to Monthly billing');
      }
      return;
    }
    var galBtn = ev.target.closest('[data-gal-filter]');
    if(galBtn){
      var gSec = galBtn.closest('section');
      if(gSec){
        var tone = galBtn.getAttribute('data-gal-filter');
        gSec.querySelectorAll('[data-gal-filter]').forEach(function(b){ b.classList.toggle('active', b === galBtn); });
        gSec.querySelectorAll('[data-plate-series]').forEach(function(pl){
          pl.hidden = tone !== 'all' && pl.getAttribute('data-plate-series') !== tone;
        });
      }
      return;
    }
    var faqAllBtn = ev.target.closest('[data-faq-toggle]');
    if(faqAllBtn){
      var fSec = faqAllBtn.closest('section');
      if(fSec){
        var openAll = faqAllBtn.getAttribute('data-faq-toggle') === 'open';
        fSec.querySelectorAll('details.faq').forEach(function(d){ d.open = openAll; });
        faqAllBtn.setAttribute('data-faq-toggle', openAll ? 'close' : 'open');
        faqAllBtn.textContent = openAll ? 'Collapse All' : 'Expand All';
      }
    }
  });
})();
</script>`;
