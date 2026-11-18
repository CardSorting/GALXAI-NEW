// [LAYER: CORE]
//! Shared serializer producing parity `src/micro/pages.ts` and `src/styles.css` overlay files
//! when themes or token overrides are applied on the backend.

use crate::domain::{
    resolve_tokens_with_overrides, CmsAppFile, CmsFileLayer, CmsPageOverlay, ThemeManifest,
    ThemeUserOverrides,
};

const MICRO_PAGES_TS_HEADER: &str = r#"// HEAV3NS-MICRO Page & Theme Overlay (edits here never mutate HEAV3NS-PRESS core)
export type CmsSectionBlock =
  | { id: string; type: "stats"; heading: string; items: { label: string; value: string }[] }
  | { id: string; type: "cards"; heading: string; items: { title: string; tag: string; description: string }[] }
  | { id: string; type: "faq"; heading: string; items: { question: string; answer: string }[] }
  | { id: string; type: "cta"; heading: string; subtext: string; buttonLabel: string }
  | {
      id: string;
      type: "links";
      heading: string;
      handle?: string;
      bio?: string;
      items: { id: string; platform: string; label: string; handle?: string; href: string }[];
    }
  | { id: string; type: "testimonials"; heading: string; items: { quote: string; author: string; role?: string }[] }
  | { id: string; type: "timeline"; heading: string; items: { phase: string; title: string; description: string }[] }
  | { id: string; type: "gallery"; heading: string; items: { title: string; caption: string; aspect?: string }[] }
  | { id: string; type: "pricing_tiers"; heading: string; items: { name: string; price: string; period?: string; badge?: string; features: string[]; ctaLabel?: string }[] }
  | { id: string; type: "feature_split"; heading: string; eyebrow?: string; title: string; description: string; bullets: string[] };

export interface CmsPageTranslation {
  title: string;
  badge: string;
  summary: string;
  body: string[];
}

export interface CmsPage {
  slug: string;
  title: string;
  badge: string;
  summary: string;
  body: string[];
  sections?: CmsSectionBlock[];
  nav_placement?: "auto" | "header" | "footer" | "hidden";
  nav_group?: string;
  translations?: Record<string, CmsPageTranslation>;
}

export interface MicroTheme {
  siteTitle: string;
  subtitle: string;
  accentClass: string;
  surface: "light" | "paper" | "dark";
  font: "sans" | "serif" | "mono";
  radius: "sharp" | "rounded" | "pill";
  layout?: "showcase" | "editorial" | "docs" | "garden" | "split_hero" | "magazine" | "storefront_grid" | "studio_bento";
  density?: "compact" | "comfortable" | "airy";
  defaultLocale?: string;
  enabledLocales?: string[];
  themeId?: string;
  themeVersion?: string;
  headerStyle?: string;
  footerStyle?: string;
  heroStyle?: string;
  shadowStyle?: string;
  headingFont?: string;
  bodyFont?: string;
  maxWidthPx?: number;
  gridMinColPx?: number;
  radiusCardPx?: number;
  radiusHeroPx?: number;
  radiusButtonPx?: number;
  mobileBpPx?: number;
  tabletBpPx?: number;
  customPalette?: Record<string, string>;
}
"#;

const OVERLAY_BASE_CSS_RULES: &str = r#"body {
  margin: 0;
  background-color: var(--cms-bg);
  color: var(--cms-text);
  font-family: var(--cms-font);
  -webkit-font-smoothing: antialiased;
}
h1, h2, h3 { font-family: var(--cms-font-heading, var(--cms-font)); letter-spacing: -0.02em; }
.cms-shell {
  min-height: 100vh;
  background:
    radial-gradient(920px 360px at 85% -12%, color-mix(in srgb, var(--cms-accent-primary, var(--cms-accent)) 14%, transparent), transparent 65%),
    radial-gradient(720px 320px at 10% 18%, color-mix(in srgb, var(--cms-accent-secondary, var(--cms-accent)) 10%, transparent), transparent 60%),
    var(--cms-bg);
  color: var(--cms-text);
}
.cms-promo-bar {
  background: linear-gradient(90deg, var(--cms-accent), color-mix(in srgb, var(--cms-accent) 78%, var(--cms-accent-secondary, var(--cms-accent))));
  color: #ffffff;
  text-align: center;
  padding: 0.42rem 1rem;
  font-size: 0.75rem;
  font-weight: 600;
  letter-spacing: 0.02em;
}
.cms-main {
  max-width: var(--cms-max-w);
  margin: 0 auto;
  padding: var(--cms-pad);
  display: flex;
  flex-direction: column;
  gap: var(--cms-gap);
}
.cms-docs-grid {
  display: grid;
  grid-template-columns: 220px minmax(0, 1fr);
  gap: var(--cms-gap);
  align-items: start;
}
@media (max-width: 760px) { .cms-docs-grid { grid-template-columns: 1fr; } }
.cms-surface {
  background-color: var(--cms-surface);
  border-color: var(--cms-border);
  border-radius: var(--cms-radius);
}
.cms-header, .cms-footer { border-radius: 0; border-left-width: 0; border-right-width: 0; }
[data-header-style="minimal_border"] .cms-header { position: static; background: transparent; backdrop-filter: none; }
[data-header-style="bold_bar"] .cms-header { border-bottom-width: 2px; border-bottom-color: var(--cms-accent-primary, var(--cms-accent)); background-color: var(--cms-surface); }
[data-header-style="centered_editorial"] .cms-header-inner { flex-direction: column; text-align: center; gap: 0.65rem; }
[data-footer-style="editorial_colophon"] .cms-footer { border-top-width: 3px; border-top-color: var(--cms-text); }
.cms-hero { border-radius: var(--cms-radius-hero, var(--cms-radius)); }
.cms-hero-split { display: grid; grid-template-columns: minmax(0, 1.15fr) minmax(0, 0.85fr); gap: 1.75rem; align-items: center; }
.cms-hero-spotlight { text-align: center; background: radial-gradient(640px 260px at 50% 0%, color-mix(in srgb, var(--cms-accent-primary, var(--cms-accent)) 20%, transparent), transparent 72%), var(--cms-surface); }
.cms-hero-masthead { border-top: 3px solid var(--cms-text); border-bottom: 1px solid var(--cms-border); padding: 1.75rem 0; background: transparent; border-left: 0; border-right: 0; border-radius: 0; }
.cms-hero-specimen { border: 1px solid color-mix(in srgb, var(--cms-accent-primary, var(--cms-accent)) 25%, var(--cms-border)); border-radius: var(--cms-radius-hero, var(--cms-radius)); background: var(--cms-surface-2, var(--cms-surface)); overflow: hidden; box-shadow: 0 22px 48px -18px rgba(0,0,0,0.16); }
@media (max-width: 760px) { .cms-hero-split { grid-template-columns: 1fr; } }
[data-layout="editorial"] .cms-prose p:first-child::first-letter,
[data-layout="magazine"] .cms-prose p:first-child::first-letter { float: left; font-family: var(--cms-font-heading, Georgia, serif); font-size: 3em; line-height: 0.84; padding: 0.08em 0.16em 0 0; font-weight: 700; color: var(--cms-accent); }
.cms-band { padding-top: 1.5rem; border-top: 1px solid color-mix(in srgb, var(--cms-border) 68%, transparent); }
.cms-band-tint { background: color-mix(in srgb, var(--cms-surface) 88%, var(--cms-accent-primary, var(--cms-accent)) 5%); padding: 1.25rem; border-radius: var(--cms-radius); border: 1px solid color-mix(in srgb, var(--cms-border) 75%, transparent); }
.cms-stat-cell { border-left: 2px solid var(--cms-accent); padding: 0.35rem 0 0.35rem 0.85rem; }
.cms-quote { border-left: 3px solid var(--cms-accent); padding: 0.35rem 0 0.35rem 1rem; }
.cms-price-card { background: var(--cms-surface); border: 1px solid var(--cms-border); border-radius: var(--cms-radius); padding: 1.15rem; }
.cms-price-featured { border: 2px solid var(--cms-accent); background: linear-gradient(180deg, color-mix(in srgb, var(--cms-accent) 8%, var(--cms-surface)), var(--cms-surface)); box-shadow: 0 18px 36px -16px color-mix(in srgb, var(--cms-accent) 28%, transparent); }
.cms-gallery-plate { background: var(--cms-surface); border: 1px solid var(--cms-border); border-radius: var(--cms-radius); overflow: hidden; transition: transform 0.16s ease; }
.cms-gallery-plate:hover { transform: translateY(-2px); }
.cms-dropdown {
  background-color: var(--cms-surface);
  border-color: var(--cms-border);
  border-radius: var(--cms-radius);
  box-shadow: 0 14px 34px rgba(0, 0, 0, 0.16);
}
.cms-nav-desktop { display: none; }
.cms-mobile-toggle { display: inline-flex; }
.cms-search-desktop, .cms-search-toggle { display: none; }
@media (min-width: 520px) { .cms-nav-desktop { display: flex; } .cms-mobile-toggle { display: none; } }
@media (min-width: 520px) and (max-width: 767px) { .cms-search-toggle { display: inline-flex; } }
@media (min-width: 768px) { .cms-search-desktop { display: flex; } }
.cms-muted { color: var(--cms-muted); }
.accent-badge { background-color: var(--cms-accent-soft); color: var(--cms-accent-text); }
.accent-btn { background-color: var(--cms-accent); color: #ffffff; border-radius: var(--cms-radius-btn, var(--cms-radius)); }
:focus-visible { outline: 2px solid var(--cms-accent); outline-offset: 2px; }
"#;

pub(crate) fn serialize_theme_overlay_files(
    app_name: &str,
    app_desc: &str,
    manifest: &ThemeManifest,
    overrides: &ThemeUserOverrides,
    pages: &[CmsPageOverlay],
) -> Vec<CmsAppFile> {
    let (pal, typ, vis) = resolve_tokens_with_overrides(manifest, overrides);
    let site_title = overrides
        .site_title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(app_name);
    let subtitle = overrides
        .subtitle
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(app_desc);

    let mut theme_obj = serde_json::json!({
        "siteTitle": site_title,
        "subtitle": subtitle,
        "accentClass": pal.accent_key,
        "surface": pal.surface_mode,
        "font": typ.font_preset,
        "radius": vis.radius_preset,
        "layout": vis.layout_mode,
        "density": vis.density,
        "headerStyle": vis.header_style,
        "footerStyle": vis.footer_style,
        "heroStyle": vis.hero_style,
        "shadowStyle": vis.shadow_style,
        "maxWidthPx": vis.max_width_px,
        "gridMinColPx": vis.grid_min_col_px,
        "radiusCardPx": vis.radius_card_px,
        "radiusHeroPx": vis.radius_hero_px,
        "radiusButtonPx": vis.radius_button_px,
        "mobileBpPx": vis.mobile_bp_px,
        "tabletBpPx": vis.tablet_bp_px,
        "headingFont": typ.heading_font,
        "bodyFont": typ.body_font,
        "themeId": manifest.theme_id,
        "themeVersion": manifest.version,
        "customPalette": {
            "bg": pal.bg,
            "surface": pal.surface,
            "surface2": pal.surface_2,
            "border": pal.border,
            "text": pal.text,
            "muted": pal.muted,
            "accent": pal.accent_solid,
            "accentPrimary": pal.accent,
            "accentSecondary": pal.accent_secondary,
            "accentSoft": pal.surface_2,
            "accentText": pal.accent_solid,
            "heroTitleStart": pal.hero_title_start,
            "heroTitleEnd": pal.hero_title_end
        }
    });
    if let Some(ref loc) = overrides.default_locale {
        theme_obj["defaultLocale"] = serde_json::json!(loc);
    }
    if let Some(ref locs) = overrides.enabled_locales {
        theme_obj["enabledLocales"] = serde_json::json!(locs);
    }

    let pages_json = serde_json::to_string_pretty(pages).unwrap_or_else(|_| "[]".to_string());
    let theme_json = serde_json::to_string_pretty(&theme_obj).unwrap_or_else(|_| "{}".to_string());
    let pages_ts = format!(
        "{MICRO_PAGES_TS_HEADER}\nexport const MICRO_THEME: MicroTheme = {theme_json};\n\nexport const CMS_PAGES: CmsPage[] = {pages_json};\n"
    );

    let (pad, gap) = match vis.density.as_str() {
        "compact" => ("1.15rem", "0.9rem"),
        "airy" => ("2.1rem", "1.65rem"),
        _ => ("1.6rem", "1.25rem"),
    };
    let styles_css = format!(
        "/* HEAV3NS-MICRO Theme Variables ({id} v{ver}) */\n:root {{\n  --cms-bg: {bg};\n  --cms-surface: {surface};\n  --cms-surface-2: {soft};\n  --cms-border: {border};\n  --cms-text: {text};\n  --cms-muted: {muted};\n  --cms-accent: {accent};\n  --cms-accent-primary: {accent_primary};\n  --cms-accent-secondary: {accent_secondary};\n  --cms-accent-soft: {soft};\n  --cms-accent-text: {accent};\n  --cms-hero-start: {hstart};\n  --cms-hero-end: {hend};\n  --cms-radius: {radius}px;\n  --cms-radius-hero: {rhero}px;\n  --cms-radius-btn: {rbtn}px;\n  --cms-font: {font};\n  --cms-font-heading: {hfont};\n  --cms-pad: {pad};\n  --cms-gap: {gap};\n  --cms-max-w: {max_w}px;\n}}\n\n{OVERLAY_BASE_CSS_RULES}",
        id = manifest.theme_id,
        ver = manifest.version,
        bg = pal.bg,
        surface = pal.surface,
        soft = pal.surface_2,
        border = pal.border,
        text = pal.text,
        muted = pal.muted,
        accent = pal.accent_solid,
        accent_primary = pal.accent,
        accent_secondary = pal.accent_secondary,
        hstart = pal.hero_title_start,
        hend = pal.hero_title_end,
        radius = vis.radius_card_px,
        rhero = vis.radius_hero_px,
        rbtn = vis.radius_button_px,
        font = typ.body_font,
        hfont = typ.heading_font,
        max_w = vis.max_width_px,
    );

    vec![
        CmsAppFile {
            path: "src/micro/pages.ts".to_string(),
            content: pages_ts,
            language: "tsx".to_string(),
            read_only: false,
            layer: CmsFileLayer::MicroOverlay,
        },
        CmsAppFile {
            path: "src/styles.css".to_string(),
            content: styles_css,
            language: "css".to_string(),
            read_only: false,
            layer: CmsFileLayer::ReactClient,
        },
    ]
}
