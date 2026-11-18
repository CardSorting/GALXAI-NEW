// [LAYER: UI]
//! Resolved theme CSS custom properties, responsive layouts, and component stylesheets
//! for published multi-tenant `HEAV3NS-PRESS` + `HEAV3NS-MICRO` sites.

use crate::domain::cms::{
    builtin_theme_catalog, resolve_tokens_with_overrides, validate_css_token_value, CmsAppRecord,
    ThemeColorPalette, ThemeTypography, ThemeUserOverrides, ThemeVisualTokens,
};
use crate::ui::cms_renderer_sections::{extract_micro_theme, MicroSiteTheme};

/// Resolved visual configuration used consistently across main site SSR, `/bio`, and `/portal`.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedSiteAppearance {
    pub(crate) theme_id: String,
    pub(crate) theme_version: String,
    pub(crate) site_title: Option<String>,
    pub(crate) subtitle: Option<String>,
    pub(crate) palette: ThemeColorPalette,
    pub(crate) typography: ThemeTypography,
    pub(crate) visual: ThemeVisualTokens,
    pub(crate) default_locale: Option<String>,
    pub(crate) enabled_locales: Vec<String>,
}

fn sanitize_css_or<'a>(raw: Option<&'a str>, fallback: &'a str) -> &'a str {
    match raw {
        Some(v) if validate_css_token_value("css", v).is_ok() => v.trim(),
        _ => fallback,
    }
}

pub(crate) fn resolve_site_appearance(app: &CmsAppRecord) -> ResolvedSiteAppearance {
    let micro = extract_micro_theme(app);
    if let Some(ref binding) = app.theme_binding {
        if let Some(builtin) = builtin_theme_catalog()
            .into_iter()
            .find(|t| t.theme_id == binding.theme_id)
        {
            let (pal, typ, vis) = resolve_tokens_with_overrides(&builtin, &binding.overrides);
            return ResolvedSiteAppearance {
                theme_id: binding.theme_id.clone(),
                theme_version: binding.theme_version.clone(),
                site_title: binding
                    .overrides
                    .site_title
                    .clone()
                    .or(micro.site_title.clone()),
                subtitle: binding
                    .overrides
                    .subtitle
                    .clone()
                    .or(micro.subtitle.clone()),
                palette: pal,
                typography: typ,
                visual: vis,
                default_locale: binding
                    .overrides
                    .default_locale
                    .clone()
                    .or(micro.default_locale.clone()),
                enabled_locales: binding
                    .overrides
                    .enabled_locales
                    .clone()
                    .unwrap_or_else(|| micro.enabled_locales.clone()),
            };
        }
        let mut pal = palette_from_legacy(&micro);
        apply_custom_palette_from_micro(&mut pal, &micro);
        let mut typ = typography_from_legacy(&micro);
        if let Some(ref h) = micro.heading_font {
            typ.heading_font = sanitize_css_or(Some(h.as_str()), &typ.heading_font).to_string();
        }
        if let Some(ref b) = micro.body_font {
            typ.body_font = sanitize_css_or(Some(b.as_str()), &typ.body_font).to_string();
        }
        let vis = visual_from_legacy(&micro);
        let (pal2, typ2, vis2) = apply_overrides_to_legacy(pal, typ, vis, &binding.overrides);
        return ResolvedSiteAppearance {
            theme_id: binding.theme_id.clone(),
            theme_version: binding.theme_version.clone(),
            site_title: binding.overrides.site_title.clone().or(micro.site_title),
            subtitle: binding.overrides.subtitle.clone().or(micro.subtitle),
            palette: pal2,
            typography: typ2,
            visual: vis2,
            default_locale: binding
                .overrides
                .default_locale
                .clone()
                .or(micro.default_locale),
            enabled_locales: binding
                .overrides
                .enabled_locales
                .clone()
                .unwrap_or(micro.enabled_locales),
        };
    }

    let mut pal = palette_from_legacy(&micro);
    apply_custom_palette_from_micro(&mut pal, &micro);
    let mut typ = typography_from_legacy(&micro);
    if let Some(ref h) = micro.heading_font {
        typ.heading_font = sanitize_css_or(Some(h.as_str()), &typ.heading_font).to_string();
    }
    if let Some(ref b) = micro.body_font {
        typ.body_font = sanitize_css_or(Some(b.as_str()), &typ.body_font).to_string();
    }
    let vis = visual_from_legacy(&micro);
    ResolvedSiteAppearance {
        theme_id: micro.theme_id.unwrap_or_else(|| "legacy-micro".to_string()),
        theme_version: micro.theme_version.unwrap_or_else(|| "1.0.0".to_string()),
        site_title: micro.site_title,
        subtitle: micro.subtitle,
        palette: pal,
        typography: typ,
        visual: vis,
        default_locale: micro.default_locale,
        enabled_locales: micro.enabled_locales,
    }
}

fn apply_overrides_to_legacy(
    mut pal: ThemeColorPalette,
    mut typ: ThemeTypography,
    mut vis: ThemeVisualTokens,
    ov: &ThemeUserOverrides,
) -> (ThemeColorPalette, ThemeTypography, ThemeVisualTokens) {
    if let Some(ref v) = ov.bg {
        pal.bg = v.clone();
    }
    if let Some(ref v) = ov.surface {
        pal.surface = v.clone();
    }
    if let Some(ref v) = ov.text {
        pal.text = v.clone();
    }
    if let Some(ref v) = ov.muted {
        pal.muted = v.clone();
    }
    if let Some(ref v) = ov.accent {
        pal.accent = v.clone();
    }
    if let Some(ref v) = ov.accent_secondary {
        pal.accent_secondary = v.clone();
    }
    if let Some(ref v) = ov.accent_solid {
        pal.accent_solid = v.clone();
    }
    if let Some(ref v) = ov.layout_mode {
        vis.layout_mode = v.clone();
    }
    if let Some(ref v) = ov.header_style {
        vis.header_style = v.clone();
    }
    if let Some(ref v) = ov.footer_style {
        vis.footer_style = v.clone();
    }
    if let Some(ref v) = ov.density {
        vis.density = v.clone();
    }
    if let Some(ref v) = ov.font_preset {
        typ.font_preset = v.clone();
    }
    (pal, typ, vis)
}

fn palette_from_legacy(theme: &MicroSiteTheme) -> ThemeColorPalette {
    let (accent_primary, accent_secondary, accent_solid) = match theme.accent_class.as_str() {
        "emerald" => ("#10b981", "#059669", "#047857"),
        "rose" => ("#f43f5e", "#e11d48", "#be123c"),
        "amber" => ("#f59e0b", "#d97706", "#b45309"),
        "violet" => ("#a78bfa", "#7c3aed", "#6d28d9"),
        _ => ("#38bdf8", "#818cf8", "#4f46e5"),
    };
    let (bg, surface, surface_2, border, text, muted, t1, t2) = match theme.surface.as_str() {
        "paper" => (
            "#fbf9f5",
            "#ffffff",
            "rgba(251,249,245,0.92)",
            "rgba(120,113,108,0.18)",
            "#1c1917",
            "#57534e",
            "#1c1917",
            "#44403c",
        ),
        "light" => (
            "#f8fafc",
            "#ffffff",
            "rgba(241,245,249,0.9)",
            "rgba(15,23,42,0.12)",
            "#0f172a",
            "#475569",
            "#0f172a",
            "#334155",
        ),
        _ => (
            "#080c14",
            "#101726",
            "rgba(15,23,42,0.78)",
            "rgba(148,163,184,0.18)",
            "#f1f5f9",
            "#94a3b8",
            "#ffffff",
            "#cbd5e1",
        ),
    };
    let (alt_bg, alt_surface, alt_surface_2, alt_border, alt_text, alt_muted) =
        if theme.surface == "dark" {
            (
                "#f8fafc",
                "#ffffff",
                "rgba(241,245,249,0.9)",
                "rgba(15,23,42,0.12)",
                "#0f172a",
                "#475569",
            )
        } else {
            (
                "#080c14",
                "#101726",
                "rgba(15,23,42,0.78)",
                "rgba(148,163,184,0.18)",
                "#f1f5f9",
                "#94a3b8",
            )
        };
    ThemeColorPalette {
        bg: bg.to_string(),
        surface: surface.to_string(),
        surface_2: surface_2.to_string(),
        border: border.to_string(),
        text: text.to_string(),
        muted: muted.to_string(),
        accent: accent_primary.to_string(),
        accent_secondary: accent_secondary.to_string(),
        accent_solid: accent_solid.to_string(),
        hero_title_start: t1.to_string(),
        hero_title_end: t2.to_string(),
        alt_bg: alt_bg.to_string(),
        alt_surface: alt_surface.to_string(),
        alt_surface_2: alt_surface_2.to_string(),
        alt_border: alt_border.to_string(),
        alt_text: alt_text.to_string(),
        alt_muted: alt_muted.to_string(),
        surface_mode: theme.surface.clone(),
        accent_key: theme.accent_class.clone(),
    }
}

fn apply_custom_palette_from_micro(pal: &mut ThemeColorPalette, micro: &MicroSiteTheme) {
    let Some(ref cp) = micro.custom_palette else {
        return;
    };
    let pick = |k: &str, cur: &mut String| {
        if let Some(s) = cp.get(k).and_then(|v| v.as_str()) {
            if validate_css_token_value(k, s).is_ok() {
                *cur = s.trim().to_string();
            }
        }
    };
    pick("bg", &mut pal.bg);
    pick("surface", &mut pal.surface);
    pick("surface2", &mut pal.surface_2);
    pick("border", &mut pal.border);
    pick("text", &mut pal.text);
    pick("muted", &mut pal.muted);
    pick("accentPrimary", &mut pal.accent);
    pick("accentSecondary", &mut pal.accent_secondary);
    pick("accent", &mut pal.accent_solid);
    pick("heroTitleStart", &mut pal.hero_title_start);
    pick("heroTitleEnd", &mut pal.hero_title_end);
}

fn typography_from_legacy(theme: &MicroSiteTheme) -> ThemeTypography {
    let stack = match theme.font.as_str() {
        "serif" => "Georgia, Cambria, \"Times New Roman\", serif",
        "mono" => "ui-monospace, SFMono-Regular, Menlo, Monaco, monospace",
        _ => "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif",
    };
    ThemeTypography {
        heading_font: stack.to_string(),
        body_font: stack.to_string(),
        font_preset: theme.font.clone(),
        ..ThemeTypography::default()
    }
}

fn visual_from_legacy(theme: &MicroSiteTheme) -> ThemeVisualTokens {
    let (rc, rh, rb) = match theme.radius.as_str() {
        "sharp" => (4, 6, 4),
        "pill" => (22, 26, 999),
        _ => (14, 18, 10),
    };
    let layout_mode = match theme.layout.as_str() {
        "editorial" | "docs" | "garden" | "showcase" | "split_hero" | "magazine"
        | "storefront_grid" | "studio_bento" => theme.layout.as_str(),
        _ => "showcase",
    };
    ThemeVisualTokens {
        layout_mode: layout_mode.to_string(),
        header_style: theme
            .header_style
            .clone()
            .unwrap_or_else(|| "sticky_glass".to_string()),
        footer_style: theme
            .footer_style
            .clone()
            .unwrap_or_else(|| "columns".to_string()),
        hero_style: theme
            .hero_style
            .clone()
            .unwrap_or_else(|| "card_elevated".to_string()),
        density: theme.density.clone(),
        radius_preset: theme.radius.clone(),
        radius_card_px: theme.radius_card_px.unwrap_or(rc),
        radius_hero_px: theme.radius_hero_px.unwrap_or(rh),
        radius_button_px: theme.radius_button_px.unwrap_or(rb),
        shadow_style: theme
            .shadow_style
            .clone()
            .unwrap_or_else(|| "soft".to_string()),
        max_width_px: theme.max_width_px.unwrap_or(1080),
        grid_min_col_px: theme.grid_min_col_px.unwrap_or(290),
        mobile_bp_px: theme.mobile_bp_px.unwrap_or(520),
        tablet_bp_px: theme.tablet_bp_px.unwrap_or(780),
        ..ThemeVisualTokens::default()
    }
}

pub(crate) fn render_theme_vars_css(app: &ResolvedSiteAppearance) -> String {
    let p = &app.palette;
    let t = &app.typography;
    let v = &app.visual;
    let (space_card, space_grid, space_hero) = match v.density.as_str() {
        "compact" => ("1.1rem", "0.9rem", "1.5rem"),
        "airy" => ("1.95rem", "1.65rem", "2.85rem"),
        _ => ("1.5rem", "1.25rem", "2.25rem"),
    };
    let (alt_title_start, alt_title_end) = if p.surface_mode == "dark" {
        ("#0f172a", "#334155")
    } else {
        ("#ffffff", "#cbd5e1")
    };
    let card_shadow = match v.shadow_style.as_str() {
        "none" => "none",
        "crisp_offset" => "4px 4px 0 color-mix(in srgb, var(--accent) 45%, transparent)",
        "deep_glow" => "0 20px 50px rgba(0,0,0,0.35), 0 0 28px color-mix(in srgb, var(--accent) 12%, transparent)",
        _ => "0 16px 40px rgba(0,0,0,0.12)",
    };
    let body_lh = format!("{:.2}", f64::from(t.line_height_milli) / 1000.0);
    format!(
        ":root {{ color-scheme: dark light; --bg: {bg}; --surface: {surface}; --surface-2: {surface_2}; --border: {border}; --text: {text}; --muted: {muted}; --accent: {accent}; --accent2: {accent2}; --accent-solid: {accent_solid}; --hero-title-start: {hts}; --hero-title-end: {hte}; --font-heading: {hfont}; --font-body: {bfont}; --font-mono: {mfont}; --body-size: {bsize}px; --body-lh: {body_lh}; --heading-weight: {hw}; --radius-card: {rc}px; --radius-hero: {rh}px; --radius-btn: {rb}px; --border-w: {bw}px; --shadow-hero: {card_shadow}; --max-w: {maxw}px; --grid-min-col: {gmin}px; --pad-card: {space_card}; --gap-grid: {space_grid}; --pad-hero: {space_hero}; }}\n:root:has(#theme-toggle:checked) {{ --bg: {abg}; --surface: {asurf}; --surface-2: {asurf2}; --border: {abord}; --text: {atext}; --muted: {amuted}; --hero-title-start: {alt_title_start}; --hero-title-end: {alt_title_end}; }}\n@media (max-width: {tbp}px) {{ .nav-desktop {{ display: none; }} .mobile-nav {{ display: block; }} .nav-wrap {{ flex-wrap: wrap; justify-content: flex-end; gap: 0.45rem; }} .nav-commerce {{ flex-wrap: wrap; }} .docs-shell {{ grid-template-columns: 1fr; }} .docs-nav {{ position: static; }} .footer-grid {{ grid-template-columns: 1fr; }} .footer-bottom {{ flex-direction: column; align-items: flex-start; }} .hero-split-grid, .feature-split {{ grid-template-columns: 1fr; }} }}\n@media (max-width: {mbp}px) {{ main {{ padding: 1.4rem 1rem 3rem; }} .grid {{ grid-template-columns: 1fr; }} }}\n",
        bg = p.bg,
        surface = p.surface,
        surface_2 = p.surface_2,
        border = p.border,
        text = p.text,
        muted = p.muted,
        accent = p.accent,
        accent2 = p.accent_secondary,
        accent_solid = p.accent_solid,
        hts = p.hero_title_start,
        hte = p.hero_title_end,
        hfont = t.heading_font,
        bfont = t.body_font,
        mfont = t.mono_font,
        bsize = t.base_size_px,
        hw = t.heading_weight,
        rc = v.radius_card_px,
        rh = v.radius_hero_px,
        rb = v.radius_button_px,
        bw = v.border_width_px,
        maxw = v.max_width_px,
        gmin = v.grid_min_col_px,
        abg = p.alt_bg,
        asurf = p.alt_surface,
        asurf2 = p.alt_surface_2,
        abord = p.alt_border,
        atext = p.alt_text,
        amuted = p.alt_muted,
        tbp = v.tablet_bp_px,
        mbp = v.mobile_bp_px,
    )
}

pub(crate) const BASE_SITE_CSS: &str = r#"
.theme-input { position: absolute; opacity: 0; width: 1px; height: 1px; }
* { box-sizing: border-box; }
html { scroll-behavior: smooth; font-size: var(--body-size); }
body { margin: 0; font-family: var(--font-body); background: radial-gradient(1200px 600px at 15% -10%, color-mix(in srgb, var(--accent) 16%, transparent), transparent 60%), radial-gradient(900px 500px at 90% 0%, color-mix(in srgb, var(--accent2) 14%, transparent), transparent 55%), var(--bg); color: var(--text); line-height: var(--body-lh); }
.skip-link { position: absolute; left: -9999px; top: 0.5rem; z-index: 100; padding: 0.5rem 0.9rem; border-radius: 8px; background: var(--accent-solid); color: #ffffff; font-weight: 600; text-decoration: none; }
.skip-link:focus { left: 0.75rem; }
[dir="rtl"] .skip-link { left: auto; right: -9999px; }
[dir="rtl"] .skip-link:focus { left: auto; right: 0.75rem; }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: 6px; }
.topbar { position: sticky; top: 0; backdrop-filter: blur(12px); background: var(--surface-2); border-bottom: var(--border-w) solid var(--border); z-index: 10; }
body[data-header-style="minimal_border"] .topbar { position: static; backdrop-filter: none; background: transparent; }
body[data-header-style="centered_editorial"] .topbar-inner { flex-direction: column; align-items: center; text-align: center; gap: 0.65rem; padding: 1.15rem 1.5rem; }
body[data-header-style="bold_bar"] .topbar { border-bottom-width: 2px; border-bottom-color: var(--accent); background: var(--surface); }
.topbar-inner { max-width: var(--max-w); margin: 0 auto; padding: 0.85rem 1.5rem; display: flex; align-items: center; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
.brand { display: inline-flex; align-items: center; gap: 0.65rem; font-family: var(--font-heading); font-weight: var(--heading-weight); letter-spacing: -0.01em; color: var(--text); text-decoration: none; }
.brand-dot { width: 10px; height: 10px; border-radius: 999px; background: linear-gradient(135deg, var(--accent), var(--accent2)); box-shadow: 0 0 12px color-mix(in srgb, var(--accent) 55%, transparent); flex-shrink: 0; }
.nav-wrap { display: flex; align-items: center; gap: 0.75rem; flex-wrap: nowrap; }
.nav { display: flex; align-items: center; gap: 0.35rem; flex-wrap: nowrap; }
.nav-link { color: var(--muted); text-decoration: none; font-size: 0.85rem; font-weight: 500; padding: 0.32rem 0.62rem; border-radius: var(--radius-btn); white-space: nowrap; transition: color 0.15s ease, background 0.15s ease; }
.nav-link:hover { color: var(--text); background: color-mix(in srgb, var(--text) 6%, transparent); }
.nav-link-active { color: #ffffff !important; background: var(--accent-solid); }
.nav-more, .mobile-nav { position: relative; }
.nav-more > summary, .mobile-nav > summary { list-style: none; }
.nav-more > summary::-webkit-details-marker, .mobile-nav > summary::-webkit-details-marker { display: none; }
.nav-more-btn { border: var(--border-w) solid var(--border); background: var(--surface); color: var(--text); border-radius: var(--radius-btn); padding: 0.32rem 0.65rem; font-size: 0.82rem; font-weight: 500; cursor: pointer; white-space: nowrap; }
.nav-more-panel, .mobile-nav-panel { position: absolute; right: 0; top: calc(100% + 0.45rem); min-width: 220px; max-height: 70vh; overflow-y: auto; padding: 0.45rem; border-radius: var(--radius-card); background: var(--surface); border: var(--border-w) solid var(--border); box-shadow: 0 14px 36px rgba(0,0,0,0.22); z-index: 40; display: flex; flex-direction: column; gap: 0.2rem; }
[dir="rtl"] .nav-more-panel, [dir="rtl"] .mobile-nav-panel { right: auto; left: 0; }
.lang-picker .nav-more-panel { min-width: 196px; }
.nav-more-link, .mobile-nav-link { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; padding: 0.42rem 0.6rem; border-radius: 6px; color: var(--text); text-decoration: none; font-size: 0.84rem; }
.nav-more-link:hover, .mobile-nav-link:hover { background: color-mix(in srgb, var(--accent) 10%, transparent); }
.nav-more-link-active { background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--accent); font-weight: 600; }
.nav-more-group { font-size: 0.68rem; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }
.nav-commerce { display: flex; align-items: center; gap: 0.35rem; flex-wrap: nowrap; }
.commerce-link { border: var(--border-w) solid var(--border); background: var(--surface); color: var(--text); text-decoration: none; font-size: 0.78rem; font-weight: 600; padding: 0.3rem 0.58rem; border-radius: var(--radius-btn); white-space: nowrap; transition: border-color 0.15s ease, color 0.15s ease; }
.commerce-link:hover { border-color: var(--accent); color: var(--accent); }
.commerce-link-primary { background: color-mix(in srgb, var(--accent) 14%, transparent); border-color: color-mix(in srgb, var(--accent) 36%, transparent); color: var(--accent); }
.hero-actions { display: flex; flex-wrap: wrap; gap: 0.65rem; margin-top: 1.05rem; margin-bottom: 0; }
.mobile-nav { display: none; }
.mobile-nav-group { padding: 0.35rem 0; border-top: 1px solid var(--border); }
.mobile-nav-group:first-child { border-top: 0; }
.mobile-nav-label { font-size: 0.68rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); padding: 0.15rem 0.55rem; }
.theme-btn { border: var(--border-w) solid var(--border); background: var(--surface); color: var(--text); border-radius: var(--radius-btn); padding: 0.35rem 0.65rem; font-size: 0.78rem; font-weight: 500; cursor: pointer; white-space: nowrap; }
.breadcrumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 0.45rem; font-size: 0.82rem; color: var(--muted); margin-bottom: 1rem; }
.breadcrumbs a { color: var(--accent); text-decoration: none; font-weight: 500; }
.crumb-sep { opacity: 0.5; }
.page-pager { display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; margin-top: 1.5rem; padding-top: 1rem; border-top: 1px solid var(--border); }
.pager-btn { display: inline-flex; align-items: center; gap: 0.35rem; padding: 0.45rem 0.85rem; border-radius: var(--radius-btn); border: var(--border-w) solid var(--border); background: var(--surface); color: var(--text); text-decoration: none; font-size: 0.82rem; font-weight: 500; }
.pager-btn-primary { background: var(--accent-solid); border-color: transparent; color: #ffffff; }
.pager-pos { font-size: 0.78rem; color: var(--muted); }
main { max-width: var(--max-w); margin: 0 auto; padding: 2.25rem 1.5rem 4rem; }
body[data-layout="editorial"] main, body[data-layout="magazine"] main { max-width: 780px; }
.hero { margin-bottom: var(--gap-grid); padding: var(--pad-hero); border-radius: var(--radius-hero); background: var(--surface); border: var(--border-w) solid var(--border); box-shadow: var(--shadow-hero); }
.hero-split-grid { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 0.85fr); gap: 1.5rem; align-items: center; }
.hero-showcase-panel { border: 1px solid color-mix(in srgb, var(--accent) 26%, var(--border)); border-radius: calc(var(--radius-card) * 0.9); background: linear-gradient(160deg, color-mix(in srgb, var(--accent) 12%, var(--surface)), color-mix(in srgb, var(--accent2) 8%, var(--bg))); padding: 1.15rem; display: flex; flex-direction: column; gap: 0.75rem; box-shadow: 0 22px 44px -18px rgba(0,0,0,0.22); }
.hero-specimen-art { height: 108px; border-radius: calc(var(--radius-card) * 0.6); border: 1px solid var(--border); background: var(--surface); overflow: hidden; }
.hero-specimen-art svg { width: 100%; height: 100%; display: block; }
.hero-showcase-kicker { font-family: var(--font-mono); font-size: 0.68rem; text-transform: uppercase; letter-spacing: 0.08em; color: var(--accent); font-weight: 700; }
.hero-showcase-list { display: flex; flex-direction: column; gap: 0.5rem; margin: 0; padding: 0; list-style: none; }
.hero-showcase-item { padding: 0.55rem 0.7rem; border-radius: calc(var(--radius-card) * 0.6); border: 1px solid var(--border); background: var(--surface); font-size: 0.82rem; display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; }
body[data-hero-style="aurora_spotlight"] .hero { text-align: center; background: radial-gradient(600px 260px at 50% -10%, color-mix(in srgb, var(--accent) 22%, transparent), transparent 72%), var(--surface); }
body[data-hero-style="aurora_spotlight"] .hero .meta-row, body[data-hero-style="aurora_spotlight"] .hero .hero-actions { justify-content: center; }
body[data-hero-style="aurora_spotlight"] .hero .hero-desc { margin-left: auto; margin-right: auto; }
body[data-hero-style="masthead_rule"] .hero { background: transparent; border-width: 0; border-top: 3px solid var(--text); border-bottom: 1px solid var(--border); border-radius: 0; box-shadow: none; padding-left: 0; padding-right: 0; }
.meta-row { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-bottom: 1rem; }
.chip { font-size: 0.75rem; font-weight: 500; padding: 0.25rem 0.65rem; border-radius: 999px; background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent); border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent); }
.chip-muted { background: rgba(148,163,184,0.1); color: var(--muted); border-color: var(--border); }
h1 { margin: 0 0 0.65rem; font-family: var(--font-heading); font-weight: var(--heading-weight); font-size: clamp(1.85rem, 4vw, 2.65rem); line-height: 1.15; letter-spacing: -0.03em; background: linear-gradient(90deg, var(--hero-title-start), var(--hero-title-end)); -webkit-background-clip: text; -webkit-text-fill-color: transparent; }
.hero-desc { margin: 0; font-size: 1.05rem; color: var(--muted); max-width: 65ch; }
.grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(var(--grid-min-col), 1fr)); gap: var(--gap-grid); }
body[data-layout="editorial"] .grid, body[data-layout="magazine"] .grid { grid-template-columns: 1fr; }
body[data-layout="showcase"] .card:first-child, body[data-layout="studio_bento"] .card:first-child { grid-column: 1 / -1; }
body[data-layout="split_hero"] .grid { grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); }
.docs-shell { display: grid; grid-template-columns: 220px minmax(0, 1fr); gap: var(--gap-grid); align-items: start; }
.docs-nav { position: sticky; top: 4.5rem; padding: 1rem; border-radius: var(--radius-card); background: var(--surface); border: var(--border-w) solid var(--border); display: flex; flex-direction: column; gap: 0.65rem; }
.docs-nav-section { display: flex; flex-direction: column; gap: 0.25rem; }
.docs-nav-title { font-size: 0.7rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.08em; color: var(--muted); margin-bottom: 0.15rem; }
.docs-nav-link { color: var(--muted); text-decoration: none; font-size: 0.83rem; padding: 0.25rem 0.45rem; border-radius: 6px; }
.docs-nav-link:hover { color: var(--text); background: color-mix(in srgb, var(--text) 6%, transparent); }
.docs-nav-link-active { color: var(--accent); font-weight: 600; background: color-mix(in srgb, var(--accent) 12%, transparent); }
.docs-stream { grid-template-columns: 1fr; }
.card { padding: var(--pad-card); border-radius: var(--radius-card); background: var(--surface); border: var(--border-w) solid var(--border); transition: transform 0.15s ease, border-color 0.15s ease; scroll-margin-top: 4.5rem; }
.card:hover { transform: translateY(-2px); border-color: color-mix(in srgb, var(--accent) 45%, transparent); }
.card-head { display: flex; flex-direction: column; gap: 0.45rem; margin-bottom: 0.6rem; }
.card-title-row { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; }
.anchor-link { color: var(--muted); text-decoration: none; font-size: 0.85rem; opacity: 0.65; }
.anchor-link:hover { opacity: 1; color: var(--accent); }
.badge { align-self: flex-start; font-size: 0.7rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; padding: 0.18rem 0.55rem; border-radius: 6px; background: color-mix(in srgb, var(--accent2) 16%, transparent); color: var(--accent2); border: 1px solid color-mix(in srgb, var(--accent2) 32%, transparent); }
h2 { margin: 0; font-family: var(--font-heading); font-weight: var(--heading-weight); font-size: 1.25rem; letter-spacing: -0.015em; }
h3 { margin: 1rem 0 0.35rem; font-family: var(--font-heading); font-size: 0.98rem; }
.card-summary { margin: 0 0 0.9rem; color: var(--accent); font-size: 0.92rem; font-weight: 500; }
.card-prose { display: flex; flex-direction: column; gap: 0.55rem; }
body[data-layout="editorial"] .card-prose p:first-child::first-letter, body[data-layout="magazine"] .card-prose p:first-child::first-letter { float: left; font-family: var(--font-heading); font-size: 2.85em; line-height: 0.85; padding: 0.08em 0.16em 0 0; font-weight: 700; color: var(--accent); }
.card-body { margin: 0; color: var(--muted); font-size: 0.94rem; }
.cms-section { margin-top: 1rem; padding-top: 0.85rem; border-top: 1px solid var(--border); }
.section-sub { margin: 0 0 0.55rem; color: var(--muted); font-size: 0.86rem; }
.section-items { margin: 0; padding-left: 1.1rem; color: var(--muted); font-size: 0.88rem; display: flex; flex-direction: column; gap: 0.35rem; }
.stats-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(110px, 1fr)); gap: 0.5rem; }
.stat-box { border: 1px solid var(--border); border-radius: calc(var(--radius-card) * 0.65); padding: 0.55rem 0.7rem; background: color-mix(in srgb, var(--accent) 6%, transparent); }
.stat-val { font-weight: 700; font-size: 1.05rem; color: var(--accent); }
.stat-lbl { font-size: 0.75rem; color: var(--muted); }
.mini-cards { display: grid; gap: 0.5rem; }
.mini-card { border: 1px solid var(--border); border-radius: calc(var(--radius-card) * 0.65); padding: 0.6rem 0.75rem; }
.mini-card p { margin: 0.25rem 0 0; font-size: 0.84rem; color: var(--muted); }
.mini-card-top { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; font-size: 0.86rem; }
.cta-pill { display: inline-block; padding: 0.45rem 0.95rem; border-radius: var(--radius-btn); background: var(--accent-solid); color: #ffffff; font-size: 0.82rem; font-weight: 600; }
.price-pill { font-size: 0.72rem; font-weight: 600; padding: 0.1rem 0.4rem; border-radius: 999px; background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--accent); }
.faq-list { display: flex; flex-direction: column; gap: 0.45rem; }
.faq-item { border-top: 1px solid var(--border); padding: 0.7rem 0.25rem; font-size: 0.9rem; }
.faq-item:last-child { border-bottom: 1px solid var(--border); }
.faq-item summary { cursor: pointer; font-weight: 600; list-style: none; display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; }
.faq-item summary::-webkit-details-marker { display: none; }
.faq-item summary::after { content: "+"; color: var(--accent); font-weight: 600; font-size: 1.05rem; }
.faq-item[open] summary::after { content: "−"; }
.faq-item p { margin: 0.45rem 0 0; color: var(--muted); }
.testimonial-grid, .gallery-grid, .pricing-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 0.85rem; }
.testimonial-card { margin: 0; border-left: 3px solid var(--accent); padding: 0.45rem 0.95rem; background: color-mix(in srgb, var(--accent) 4%, transparent); }
.testimonial-card blockquote { margin: 0 0 0.45rem; font-size: 0.92rem; line-height: 1.5; }
.testimonial-card figcaption { font-size: 0.76rem; color: var(--muted); font-weight: 600; }
.timeline-list { list-style: none; margin: 0; padding: 0 0 0 1rem; border-left: 2px solid var(--accent); display: flex; flex-direction: column; gap: 0.75rem; }
.timeline-phase { font-family: var(--font-mono); font-size: 0.72rem; font-weight: 700; color: var(--accent); text-transform: uppercase; letter-spacing: 0.04em; }
.timeline-title { font-weight: 600; font-size: 0.92rem; }
.timeline-desc { font-size: 0.82rem; color: var(--muted); }
.gallery-plate { border: 1px solid var(--border); border-radius: calc(var(--radius-card) * 0.78); overflow: hidden; background: var(--surface); transition: transform 0.16s ease; }
.gallery-plate:hover { transform: translateY(-2px); }
.gallery-swatch { position: relative; height: 124px; background: var(--bg); border-bottom: 1px solid var(--border); overflow: hidden; }
.gallery-swatch svg { width: 100%; height: 100%; display: block; }
.aspect-tag { position: absolute; right: 0.5rem; bottom: 0.45rem; font-family: var(--font-mono); font-size: 0.66rem; font-weight: 600; color: var(--text); background: color-mix(in srgb, var(--surface) 88%, transparent); border: 1px solid var(--border); border-radius: 999px; padding: 0.12rem 0.42rem; }
.gallery-meta { padding: 0.65rem 0.8rem; }
.gallery-meta strong { display: block; font-size: 0.88rem; }
.gallery-meta span { font-size: 0.79rem; color: var(--muted); }
.pricing-card { border: 1px solid var(--border); border-radius: calc(var(--radius-card) * 0.85); background: var(--surface); padding: 1rem 1.05rem; display: flex; flex-direction: column; gap: 0.48rem; }
.pricing-card-featured { border: 2px solid var(--accent); background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 8%, var(--surface)), var(--surface)); box-shadow: 0 18px 36px -16px color-mix(in srgb, var(--accent) 30%, transparent); }
.tier-pill { align-self: flex-start; font-size: 0.66rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em; padding: 0.14rem 0.5rem; border-radius: 999px; background: var(--accent-solid); color: #ffffff; }
.pricing-head { display: flex; align-items: baseline; justify-content: space-between; gap: 0.4rem; }
.pricing-price { font-size: 1.25rem; font-weight: 700; color: var(--accent); }
.pricing-features { margin: 0; padding-left: 1rem; font-size: 0.8rem; color: var(--muted); }
.feature-split { display: grid; grid-template-columns: 1.2fr 1fr; gap: 0.85rem; align-items: start; border: 1px solid var(--border); border-radius: calc(var(--radius-card) * 0.75); padding: 0.8rem 0.95rem; }
.feature-eyebrow { font-family: var(--font-mono); font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--accent); font-weight: 700; }
footer { border-top: 1px solid var(--border); background: var(--surface-2); color: var(--muted); font-size: 0.82rem; margin-top: 2rem; }
.footer-grid { max-width: var(--max-w); margin: 0 auto; padding: 2rem 1.5rem; display: grid; grid-template-columns: minmax(200px, 1.4fr) repeat(auto-fit, minmax(140px, 1fr)); gap: 1.5rem; }
body[data-footer-style="minimal"] .footer-grid { grid-template-columns: 1fr; text-align: center; }
body[data-footer-style="editorial_colophon"] footer { border-top: 2px solid var(--text); }
.footer-brand, .footer-col { min-width: 0; }
.nav-more-section-title { font-size: 0.65rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.07em; color: var(--muted); padding: 0.35rem 0.55rem 0.15rem; }
.footer-brand-title { font-weight: 650; color: var(--text); font-size: 0.92rem; margin-bottom: 0.3rem; }
.footer-brand-desc { margin: 0 0 0.55rem; font-size: 0.8rem; line-height: 1.45; }
.footer-core-note { font-size: 0.72rem; opacity: 0.8; }
.footer-col-title { font-size: 0.72rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.07em; color: var(--text); margin-bottom: 0.45rem; }
.footer-col-links { display: flex; flex-direction: column; gap: 0.35rem; }
.footer-bottom { max-width: var(--max-w); margin: 0 auto; padding: 0.9rem 1.5rem 1.5rem; border-top: 1px solid var(--border); display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; font-size: 0.75rem; }
.footer-bottom-links { display: flex; align-items: center; gap: 0.9rem; flex-wrap: wrap; }
footer a { color: var(--muted); text-decoration: none; transition: color 0.15s ease; }
footer a:hover { color: var(--accent); }
@media (prefers-reduced-motion: reduce) {
  html { scroll-behavior: auto; }
  .card { transition: none; }
  .card:hover { transform: none; }
}
"#;
