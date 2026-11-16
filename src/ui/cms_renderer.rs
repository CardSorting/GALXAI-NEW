// [LAYER: UI]
//! Published multi-tenant HTML rendering for `HEAV3NS-PRESS` + `HEAV3NS-MICRO` sites.

use axum::response::Html;

use crate::domain::cms::{
    find_cms_locale, negotiate_cms_locale, resolve_page_fields, ui_strings_for_locale,
    CmsAppRecord, CmsPageOverlay, CmsUiStrings,
};
use crate::plumbing::escape_html;
use crate::ui::cms_feeds::render_seo_head_tags;
use crate::ui::cms_nav::{
    build_site_nav_plan, overview_route_href_with_lang, page_route_href_with_lang,
    render_breadcrumb_html_with_lang, render_docs_outline_html_with_lang,
    render_header_navigation_html_with_lang, render_language_picker_html,
    render_page_stepper_html_with_lang, render_structured_footer_html_with_lang,
};

#[derive(Debug, Default)]
pub(crate) struct MicroSiteTheme {
    pub(crate) site_title: Option<String>,
    pub(crate) subtitle: Option<String>,
    pub(crate) accent_class: String,
    pub(crate) surface: String,
    pub(crate) font: String,
    pub(crate) radius: String,
    pub(crate) layout: String,
    pub(crate) density: String,
    pub(crate) default_locale: Option<String>,
    pub(crate) enabled_locales: Vec<String>,
}

pub(crate) fn extract_micro_theme(app: &CmsAppRecord) -> MicroSiteTheme {
    let mut theme = MicroSiteTheme {
        accent_class: "indigo".to_string(),
        surface: "dark".to_string(),
        font: "sans".to_string(),
        radius: "rounded".to_string(),
        layout: "showcase".to_string(),
        density: "comfortable".to_string(),
        ..Default::default()
    };
    let Some(pages_file) = app.files.iter().find(|f| f.path == "src/micro/pages.ts") else {
        return theme;
    };
    let Some(anchor) = pages_file.content.find("MICRO_THEME") else {
        return theme;
    };
    let after = &pages_file.content[anchor..];
    let Some(open) = after.find('{') else {
        return theme;
    };
    let rest = &after[open..];
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut end_idx = None;
    for (idx, ch) in rest.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end_idx = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let Some(end) = end_idx else {
        return theme;
    };
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&rest[..=end]) {
        if let Some(s) = val.get("siteTitle").and_then(|v| v.as_str()) {
            if !s.trim().is_empty() {
                theme.site_title = Some(s.to_string());
            }
        }
        if let Some(s) = val.get("subtitle").and_then(|v| v.as_str()) {
            if !s.trim().is_empty() {
                theme.subtitle = Some(s.to_string());
            }
        }
        if let Some(s) = val.get("accentClass").and_then(|v| v.as_str()) {
            theme.accent_class = s.to_string();
        }
        if let Some(s) = val.get("surface").and_then(|v| v.as_str()) {
            theme.surface = s.to_string();
        }
        if let Some(s) = val.get("font").and_then(|v| v.as_str()) {
            theme.font = s.to_string();
        }
        if let Some(s) = val.get("radius").and_then(|v| v.as_str()) {
            theme.radius = s.to_string();
        }
        if let Some(s) = val.get("layout").and_then(|v| v.as_str()) {
            theme.layout = s.to_string();
        }
        if let Some(s) = val.get("density").and_then(|v| v.as_str()) {
            theme.density = s.to_string();
        }
        if let Some(s) = val.get("defaultLocale").and_then(|v| v.as_str()) {
            if !s.trim().is_empty() {
                theme.default_locale = Some(s.trim().to_string());
            }
        }
        if let Some(arr) = val.get("enabledLocales").and_then(|v| v.as_array()) {
            theme.enabled_locales = arr
                .iter()
                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect();
        }
    }
    theme
}

fn render_page_sections_html(sections: &[serde_json::Value]) -> String {
    let mut out = String::new();
    for sec in sections {
        let kind = sec
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("section");
        let heading = sec.get("heading").and_then(|v| v.as_str()).unwrap_or("");
        let subheading = sec.get("subheading").and_then(|v| v.as_str()).unwrap_or("");
        out.push_str("<div class=\"cms-section\" data-section-type=\"");
        out.push_str(&escape_html(kind));
        out.push_str("\">");
        if !heading.is_empty() {
            out.push_str("<h3>");
            out.push_str(&escape_html(heading));
            out.push_str("</h3>");
        }
        if !subheading.is_empty() {
            out.push_str("<p class=\"section-sub\">");
            out.push_str(&escape_html(subheading));
            out.push_str("</p>");
        }
        if kind == "cta" {
            let subtext = sec.get("subtext").and_then(|v| v.as_str()).unwrap_or("");
            let btn = sec
                .get("buttonLabel")
                .and_then(|v| v.as_str())
                .unwrap_or("Get Started");
            if !subtext.is_empty() {
                out.push_str("<p class=\"section-sub\">");
                out.push_str(&escape_html(subtext));
                out.push_str("</p>");
            }
            out.push_str("<span class=\"cta-pill\">");
            out.push_str(&escape_html(btn));
            out.push_str("</span>");
        } else if let Some(items) = sec.get("items").and_then(|v| v.as_array()) {
            if kind == "stats" {
                out.push_str("<div class=\"stats-grid\">");
                for item in items {
                    let label = item.get("label").and_then(|v| v.as_str()).unwrap_or("");
                    let value = item.get("value").and_then(|v| v.as_str()).unwrap_or("");
                    out.push_str("<div class=\"stat-box\"><div class=\"stat-val\">");
                    out.push_str(&escape_html(value));
                    out.push_str("</div><div class=\"stat-lbl\">");
                    out.push_str(&escape_html(label));
                    out.push_str("</div></div>");
                }
                out.push_str("</div>");
            } else if kind == "cards" {
                out.push_str("<div class=\"mini-cards\">");
                for item in items {
                    let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let tag = item.get("tag").and_then(|v| v.as_str()).unwrap_or("");
                    let desc = item
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    out.push_str("<div class=\"mini-card\"><div class=\"mini-card-top\"><strong>");
                    out.push_str(&escape_html(title));
                    out.push_str("</strong>");
                    if !tag.is_empty() {
                        out.push_str("<span class=\"price-pill\">");
                        out.push_str(&escape_html(tag));
                        out.push_str("</span>");
                    }
                    out.push_str("</div>");
                    if !desc.is_empty() {
                        out.push_str("<p>");
                        out.push_str(&escape_html(desc));
                        out.push_str("</p>");
                    }
                    out.push_str("</div>");
                }
                out.push_str("</div>");
            } else if kind == "faq" {
                out.push_str("<div class=\"faq-list\">");
                for item in items {
                    let q = item
                        .get("question")
                        .or_else(|| item.get("title"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let a = item
                        .get("answer")
                        .or_else(|| item.get("description"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    out.push_str("<details class=\"faq-item\"><summary>");
                    out.push_str(&escape_html(q));
                    out.push_str("</summary><p>");
                    out.push_str(&escape_html(a));
                    out.push_str("</p></details>");
                }
                out.push_str("</div>");
            } else if kind == "links" {
                out.push_str("<div class=\"bio-links-inline\" style=\"display:flex;flex-direction:column;gap:10px;\">");
                for item in items {
                    let label = item.get("label").and_then(|v| v.as_str()).unwrap_or("Link");
                    let platform = item
                        .get("platform")
                        .and_then(|v| v.as_str())
                        .unwrap_or("web");
                    let href = item
                        .get("href")
                        .or_else(|| item.get("url"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("#");
                    if let Some(safe_href) = crate::domain::cms::sanitize_external_url(href) {
                        out.push_str(&format!(
                            "<a class=\"mini-card\" style=\"display:flex;justify-content:space-between;align-items:center;text-decoration:none;\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\"><strong>{}</strong><span class=\"price-pill\">{}</span></a>",
                            escape_html(&safe_href),
                            escape_html(label),
                            escape_html(platform)
                        ));
                    }
                }
                out.push_str("</div>");
            } else {
                out.push_str("<ul class=\"section-items\">");
                for item in items {
                    let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let desc = item
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let price = item.get("price").and_then(|v| v.as_str()).unwrap_or("");
                    out.push_str("<li><strong>");
                    out.push_str(&escape_html(title));
                    out.push_str("</strong>");
                    if !price.is_empty() {
                        out.push_str(" <span class=\"price-pill\">");
                        out.push_str(&escape_html(price));
                        out.push_str("</span>");
                    }
                    if !desc.is_empty() {
                        out.push_str("<span> — ");
                        out.push_str(&escape_html(desc));
                        out.push_str("</span>");
                    }
                    out.push_str("</li>");
                }
                out.push_str("</ul>");
            }
        }
        out.push_str("</div>");
    }
    out
}

fn render_page_article_html(
    p: &CmsPageOverlay,
    base_preview_href: Option<&str>,
    is_focused_view: bool,
    ui: &CmsUiStrings,
    nav_lang: Option<&str>,
) -> String {
    let body = p
        .body
        .iter()
        .map(|para| format!("<p class=\"card-body\">{}</p>", escape_html(para)))
        .collect::<Vec<_>>()
        .join("\n");
    let badge_html = if p.badge.trim().is_empty() {
        String::new()
    } else {
        format!("<span class=\"badge\">{}</span>", escape_html(&p.badge))
    };
    let sections_html = if p.sections.is_empty() {
        String::new()
    } else {
        render_page_sections_html(&p.sections)
    };
    let slug_esc = escape_html(&p.slug);
    let route_href = page_route_href_with_lang(&p.slug, base_preview_href, nav_lang);
    let route_action = if is_focused_view {
        format!(
            "<a class=\"anchor-link\" href=\"#page-{slug_esc}\" aria-label=\"Permalink to {}\">#</a>",
            escape_html(&p.title)
        )
    } else {
        format!(
            "<a class=\"anchor-link\" href=\"{route_href}\" aria-label=\"Open page {}\">Open &rarr;</a>",
            escape_html(&p.title)
        )
    };
    let heading_tag = if is_focused_view { "h1" } else { "h2" };
    let messenger_html =
        if is_focused_view && (p.slug == "contact" || p.slug.starts_with("contact-")) {
            let site_slug = base_preview_href
                .and_then(|h| h.strip_prefix("/v1/cms/sites/"))
                .and_then(|rest| rest.split('/').next())
                .filter(|s| !s.is_empty())
                .unwrap_or("site");
            crate::ui::cms_messenger_renderer::render_contact_messenger_html_with_ui(
                &p.title, site_slug, ui,
            )
        } else {
            String::new()
        };
    format!(
        "<article id=\"page-{slug_esc}\" class=\"card\" data-slug=\"{slug_esc}\"><div class=\"card-head\"><div class=\"card-title-row\">{badge_html}{route_action}</div><{heading_tag}>{}</{heading_tag}></div><p class=\"card-summary\">{}</p><div class=\"card-prose\">{body}</div>{sections_html}{messenger_html}</article>",
        escape_html(&p.title),
        escape_html(&p.summary),
    )
}

#[cfg(test)]
pub(crate) fn render_published_site_html(app: &CmsAppRecord) -> Html<String> {
    render_published_site_html_with_route(app, None, None)
}

pub(crate) fn extract_site_title_and_subtitle(app: &CmsAppRecord) -> (String, String) {
    let theme = extract_micro_theme(app);
    (
        theme.site_title.unwrap_or_else(|| app.name.clone()),
        theme.subtitle.unwrap_or_else(|| app.description.clone()),
    )
}

#[cfg(test)]
pub(crate) fn render_published_site_html_with_route(
    app: &CmsAppRecord,
    requested_slug: Option<&str>,
    base_preview_href: Option<&str>,
) -> Html<String> {
    render_published_site_html_with_locale(app, requested_slug, base_preview_href, None, None)
}

pub(crate) fn render_published_site_html_with_locale(
    app: &CmsAppRecord,
    requested_slug: Option<&str>,
    base_preview_href: Option<&str>,
    requested_lang: Option<&str>,
    accept_lang: Option<&str>,
) -> Html<String> {
    let theme = extract_micro_theme(app);
    let active_locale = negotiate_cms_locale(
        requested_lang,
        accept_lang,
        theme.default_locale.as_deref(),
        &theme.enabled_locales,
    );
    let locale_spec = find_cms_locale(active_locale);
    let ui = ui_strings_for_locale(locale_spec.code);
    let localized_pages: Vec<CmsPageOverlay> = app
        .pages
        .iter()
        .map(|p| {
            let (title, badge, summary, body) = resolve_page_fields(
                &p.title,
                &p.badge,
                &p.summary,
                &p.body,
                &p.translations,
                locale_spec.code,
            );
            CmsPageOverlay {
                slug: p.slug.clone(),
                title: title.to_string(),
                badge: badge.to_string(),
                summary: summary.to_string(),
                body: body.to_vec(),
                sections: p.sections.clone(),
                nav_placement: p.nav_placement.clone(),
                nav_group: p.nav_group.clone(),
                translations: p.translations.clone(),
                version: p.version,
                sha256_hash: p.sha256_hash.clone(),
                updated_at: p.updated_at,
            }
        })
        .collect();
    let site_title = theme.site_title.as_deref().unwrap_or(&app.name);
    let site_subtitle = theme.subtitle.as_deref().unwrap_or(&app.description);
    let canonical_url = app
        .published
        .as_ref()
        .map(|p| p.published_url.as_str())
        .unwrap_or("");
    let domain_label = app
        .published
        .as_ref()
        .map(|p| p.domain.as_str())
        .unwrap_or("draft.galx.ai");
    let slug_label = app
        .published
        .as_ref()
        .map(|p| p.slug.as_str())
        .unwrap_or("");

    let (accent_primary, accent_secondary, accent_solid) = match theme.accent_class.as_str() {
        "emerald" => ("#10b981", "#059669", "#047857"),
        "rose" => ("#f43f5e", "#e11d48", "#be123c"),
        "amber" => ("#f59e0b", "#d97706", "#b45309"),
        "violet" => ("#a78bfa", "#7c3aed", "#6d28d9"),
        _ => ("#38bdf8", "#818cf8", "#4f46e5"),
    };
    let font_stack = match theme.font.as_str() {
        "serif" => "Georgia, Cambria, \"Times New Roman\", serif",
        "mono" => "ui-monospace, SFMono-Regular, Menlo, Monaco, monospace",
        _ => "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif",
    };
    let (card_radius, hero_radius) = match theme.radius.as_str() {
        "sharp" => ("4px", "6px"),
        "pill" => ("22px", "26px"),
        _ => ("14px", "18px"),
    };
    let layout_name = match theme.layout.as_str() {
        "editorial" | "docs" | "garden" | "showcase" => theme.layout.as_str(),
        _ => "showcase",
    };
    let (density_name, space_card, space_grid, space_hero) = match theme.density.as_str() {
        "compact" => ("compact", "1.1rem", "0.9rem", "1.5rem"),
        "airy" => ("airy", "1.95rem", "1.65rem", "2.85rem"),
        _ => ("comfortable", "1.5rem", "1.25rem", "2.25rem"),
    };
    let (
        default_bg,
        default_surface,
        default_surface2,
        default_border,
        default_text,
        default_muted,
        default_title_start,
        default_title_end,
    ) = match theme.surface.as_str() {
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
    let (
        alt_bg,
        alt_surface,
        alt_surface2,
        alt_border,
        alt_text,
        alt_muted,
        alt_title_start,
        alt_title_end,
    ) = if theme.surface == "dark" {
        (
            "#f8fafc",
            "#ffffff",
            "rgba(241,245,249,0.9)",
            "rgba(15,23,42,0.12)",
            "#0f172a",
            "#475569",
            "#0f172a",
            "#334155",
        )
    } else {
        (
            "#080c14",
            "#101726",
            "rgba(15,23,42,0.78)",
            "rgba(148,163,184,0.18)",
            "#f1f5f9",
            "#94a3b8",
            "#ffffff",
            "#cbd5e1",
        )
    };

    let nav_lang = if requested_lang.is_some()
        || locale_spec.code
            != crate::domain::cms::normalize_cms_locale(theme.default_locale.as_deref())
    {
        Some(locale_spec.code)
    } else {
        None
    };
    let nav_plan = build_site_nav_plan(&localized_pages);
    let requested_clean = requested_slug.map(str::trim).filter(|s| !s.is_empty());
    let focused_page = requested_clean.and_then(|s| localized_pages.iter().find(|p| p.slug == s));
    let active_slug = focused_page.map(|p| p.slug.as_str());
    let header_nav_html = render_header_navigation_html_with_lang(
        &nav_plan,
        active_slug,
        base_preview_href,
        nav_lang,
    );
    let lang_picker_html = render_language_picker_html(
        &theme.enabled_locales,
        locale_spec.code,
        active_slug,
        base_preview_href,
        ui.language_label,
    );
    let overview_href = overview_route_href_with_lang(base_preview_href, nav_lang);

    let public_pages: Vec<&CmsPageOverlay> = localized_pages
        .iter()
        .filter(|p| p.nav_placement.as_deref() != Some("hidden"))
        .collect();
    let pages_html: String = public_pages
        .iter()
        .map(|p| render_page_article_html(p, base_preview_href, false, &ui, nav_lang))
        .collect::<Vec<_>>()
        .join("\n");

    let custom_css: String = app
        .files
        .iter()
        .filter(|f| f.path.ends_with(".css"))
        .map(|f| f.content.replace("</style", "<\\/style"))
        .collect::<Vec<_>>()
        .join("\n");

    let theme_vars_css = format!(
        ":root {{ color-scheme: dark light; --bg: {default_bg}; --surface: {default_surface}; --surface-2: {default_surface2}; --border: {default_border}; --text: {default_text}; --muted: {default_muted}; --accent: {accent_primary}; --accent2: {accent_secondary}; --accent-solid: {accent_solid}; --hero-title-start: {default_title_start}; --hero-title-end: {default_title_end}; --font-body: {font_stack}; --radius-card: {card_radius}; --radius-hero: {hero_radius}; --pad-card: {space_card}; --gap-grid: {space_grid}; --pad-hero: {space_hero}; }}\n:root:has(#theme-toggle:checked) {{ --bg: {alt_bg}; --surface: {alt_surface}; --surface-2: {alt_surface2}; --border: {alt_border}; --text: {alt_text}; --muted: {alt_muted}; --hero-title-start: {alt_title_start}; --hero-title-end: {alt_title_end}; }}"
    );

    let base_css = r#"
.theme-input { position: absolute; opacity: 0; width: 1px; height: 1px; }
* { box-sizing: border-box; }
html { scroll-behavior: smooth; }
body { margin: 0; font-family: var(--font-body); background: radial-gradient(1200px 600px at 15% -10%, color-mix(in srgb, var(--accent) 16%, transparent), transparent 60%), radial-gradient(900px 500px at 90% 0%, color-mix(in srgb, var(--accent2) 14%, transparent), transparent 55%), var(--bg); color: var(--text); line-height: 1.6; }
.skip-link { position: absolute; left: -9999px; top: 0.5rem; z-index: 100; padding: 0.5rem 0.9rem; border-radius: 8px; background: var(--accent-solid); color: #ffffff; font-weight: 600; text-decoration: none; }
.skip-link:focus { left: 0.75rem; }
[dir="rtl"] .skip-link { left: auto; right: -9999px; }
[dir="rtl"] .skip-link:focus { left: auto; right: 0.75rem; }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: 6px; }
.topbar { position: sticky; top: 0; backdrop-filter: blur(12px); background: var(--surface-2); border-bottom: 1px solid var(--border); z-index: 10; }
.topbar-inner { max-width: 1080px; margin: 0 auto; padding: 0.85rem 1.5rem; display: flex; align-items: center; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
.brand { display: inline-flex; align-items: center; gap: 0.65rem; font-weight: 650; letter-spacing: -0.01em; color: var(--text); text-decoration: none; }
.brand-dot { width: 10px; height: 10px; border-radius: 999px; background: linear-gradient(135deg, var(--accent), var(--accent2)); box-shadow: 0 0 12px color-mix(in srgb, var(--accent) 55%, transparent); flex-shrink: 0; }
.nav-wrap { display: flex; align-items: center; gap: 0.75rem; flex-wrap: nowrap; }
.nav { display: flex; align-items: center; gap: 0.35rem; flex-wrap: nowrap; }
.nav-link { color: var(--muted); text-decoration: none; font-size: 0.85rem; font-weight: 500; padding: 0.32rem 0.62rem; border-radius: 8px; white-space: nowrap; transition: color 0.15s ease, background 0.15s ease; }
.nav-link:hover { color: var(--text); background: color-mix(in srgb, var(--text) 6%, transparent); }
.nav-link-active { color: #ffffff !important; background: var(--accent-solid); }
.nav-more, .mobile-nav { position: relative; }
.nav-more > summary, .mobile-nav > summary { list-style: none; }
.nav-more > summary::-webkit-details-marker, .mobile-nav > summary::-webkit-details-marker { display: none; }
.nav-more-btn { border: 1px solid var(--border); background: var(--surface); color: var(--text); border-radius: 8px; padding: 0.32rem 0.65rem; font-size: 0.82rem; font-weight: 500; cursor: pointer; white-space: nowrap; }
.nav-more-panel, .mobile-nav-panel { position: absolute; right: 0; top: calc(100% + 0.45rem); min-width: 220px; max-height: 70vh; overflow-y: auto; padding: 0.45rem; border-radius: var(--radius-card); background: var(--surface); border: 1px solid var(--border); box-shadow: 0 14px 36px rgba(0,0,0,0.22); z-index: 40; display: flex; flex-direction: column; gap: 0.2rem; }
[dir="rtl"] .nav-more-panel, [dir="rtl"] .mobile-nav-panel { right: auto; left: 0; }
.lang-picker .nav-more-panel { min-width: 196px; }
.nav-more-link, .mobile-nav-link { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; padding: 0.42rem 0.6rem; border-radius: 6px; color: var(--text); text-decoration: none; font-size: 0.84rem; }
.nav-more-link:hover, .mobile-nav-link:hover { background: color-mix(in srgb, var(--accent) 10%, transparent); }
.nav-more-link-active { background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--accent); font-weight: 600; }
.nav-more-group { font-size: 0.68rem; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }
.mobile-nav { display: none; }
.mobile-nav-group { padding: 0.35rem 0; border-top: 1px solid var(--border); }
.mobile-nav-group:first-child { border-top: 0; }
.mobile-nav-label { font-size: 0.68rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); padding: 0.15rem 0.55rem; }
@media (max-width: 780px) { .nav-desktop { display: none; } .mobile-nav { display: block; } }
.theme-btn { border: 1px solid var(--border); background: var(--surface); color: var(--text); border-radius: 8px; padding: 0.35rem 0.65rem; font-size: 0.78rem; font-weight: 500; cursor: pointer; white-space: nowrap; }
.breadcrumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 0.45rem; font-size: 0.82rem; color: var(--muted); margin-bottom: 1rem; }
.breadcrumbs a { color: var(--accent); text-decoration: none; font-weight: 500; }
.crumb-sep { opacity: 0.5; }
.page-pager { display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; margin-top: 1.5rem; padding-top: 1rem; border-top: 1px solid var(--border); }
.pager-btn { display: inline-flex; align-items: center; gap: 0.35rem; padding: 0.45rem 0.85rem; border-radius: 8px; border: 1px solid var(--border); background: var(--surface); color: var(--text); text-decoration: none; font-size: 0.82rem; font-weight: 500; }
.pager-btn-primary { background: var(--accent-solid); border-color: transparent; color: #ffffff; }
.pager-pos { font-size: 0.78rem; color: var(--muted); }
main { max-width: 1080px; margin: 0 auto; padding: 2.25rem 1.5rem 4rem; }
body[data-layout="editorial"] main { max-width: 780px; }
.hero { margin-bottom: var(--gap-grid); padding: var(--pad-hero); border-radius: var(--radius-hero); background: var(--surface); border: 1px solid var(--border); box-shadow: 0 16px 40px rgba(0,0,0,0.12); }
.meta-row { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-bottom: 1rem; }
.chip { font-size: 0.75rem; font-weight: 500; padding: 0.25rem 0.65rem; border-radius: 999px; background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent); border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent); }
.chip-muted { background: rgba(148,163,184,0.1); color: var(--muted); border-color: var(--border); }
h1 { margin: 0 0 0.65rem; font-size: clamp(1.85rem, 4vw, 2.65rem); line-height: 1.15; letter-spacing: -0.03em; background: linear-gradient(90deg, var(--hero-title-start), var(--hero-title-end)); -webkit-background-clip: text; -webkit-text-fill-color: transparent; }
.hero-desc { margin: 0; font-size: 1.05rem; color: var(--muted); max-width: 65ch; }
.grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(290px, 1fr)); gap: var(--gap-grid); }
body[data-layout="editorial"] .grid { grid-template-columns: 1fr; }
body[data-layout="showcase"] .card:first-child { grid-column: 1 / -1; }
.docs-shell { display: grid; grid-template-columns: 220px minmax(0, 1fr); gap: var(--gap-grid); align-items: start; }
.docs-nav { position: sticky; top: 4.5rem; padding: 1rem; border-radius: var(--radius-card); background: var(--surface); border: 1px solid var(--border); display: flex; flex-direction: column; gap: 0.65rem; }
.docs-nav-section { display: flex; flex-direction: column; gap: 0.25rem; }
.docs-nav-title { font-size: 0.7rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.08em; color: var(--muted); margin-bottom: 0.15rem; }
.docs-nav-link { color: var(--muted); text-decoration: none; font-size: 0.83rem; padding: 0.25rem 0.45rem; border-radius: 6px; }
.docs-nav-link:hover { color: var(--text); background: color-mix(in srgb, var(--text) 6%, transparent); }
.docs-nav-link-active { color: var(--accent); font-weight: 600; background: color-mix(in srgb, var(--accent) 12%, transparent); }
.docs-stream { grid-template-columns: 1fr; }
@media (max-width: 780px) { .docs-shell { grid-template-columns: 1fr; } .docs-nav { position: static; } }
.card { padding: var(--pad-card); border-radius: var(--radius-card); background: var(--surface); border: 1px solid var(--border); transition: transform 0.15s ease, border-color 0.15s ease; scroll-margin-top: 4.5rem; }
.card:hover { transform: translateY(-2px); border-color: color-mix(in srgb, var(--accent) 45%, transparent); }
.card-head { display: flex; flex-direction: column; gap: 0.45rem; margin-bottom: 0.6rem; }
.card-title-row { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; }
.anchor-link { color: var(--muted); text-decoration: none; font-size: 0.85rem; opacity: 0.65; }
.anchor-link:hover { opacity: 1; color: var(--accent); }
.badge { align-self: flex-start; font-size: 0.7rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; padding: 0.18rem 0.55rem; border-radius: 6px; background: color-mix(in srgb, var(--accent2) 16%, transparent); color: var(--accent2); border: 1px solid color-mix(in srgb, var(--accent2) 32%, transparent); }
h2 { margin: 0; font-size: 1.25rem; letter-spacing: -0.015em; }
h3 { margin: 1rem 0 0.35rem; font-size: 0.98rem; }
.card-summary { margin: 0 0 0.9rem; color: var(--accent); font-size: 0.92rem; font-weight: 500; }
.card-prose { display: flex; flex-direction: column; gap: 0.55rem; }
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
.cta-pill { display: inline-block; padding: 0.45rem 0.95rem; border-radius: 999px; background: var(--accent-solid); color: #ffffff; font-size: 0.82rem; font-weight: 600; }
.price-pill { font-size: 0.72rem; font-weight: 600; padding: 0.1rem 0.4rem; border-radius: 999px; background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--accent); }
.faq-list { display: flex; flex-direction: column; gap: 0.45rem; }
.faq-item { border: 1px solid var(--border); border-radius: 8px; padding: 0.45rem 0.7rem; font-size: 0.88rem; }
.faq-item summary { cursor: pointer; font-weight: 600; }
.faq-item p { margin: 0.4rem 0 0; color: var(--muted); }
footer { border-top: 1px solid var(--border); background: var(--surface-2); color: var(--muted); font-size: 0.82rem; margin-top: 2rem; }
.footer-grid { max-width: 1080px; margin: 0 auto; padding: 2rem 1.5rem; display: grid; grid-template-columns: minmax(200px, 1.4fr) repeat(auto-fit, minmax(140px, 1fr)); gap: 1.5rem; }
.footer-brand, .footer-col { min-width: 0; }
.nav-more-section-title { font-size: 0.65rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.07em; color: var(--muted); padding: 0.35rem 0.55rem 0.15rem; }
@media (max-width: 780px) { .footer-grid { grid-template-columns: 1fr; } .footer-bottom { flex-direction: column; align-items: flex-start; } }
.footer-brand-title { font-weight: 650; color: var(--text); font-size: 0.92rem; margin-bottom: 0.3rem; }
.footer-brand-desc { margin: 0 0 0.55rem; font-size: 0.8rem; line-height: 1.45; }
.footer-core-note { font-size: 0.72rem; opacity: 0.8; }
.footer-col-title { font-size: 0.72rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.07em; color: var(--text); margin-bottom: 0.45rem; }
.footer-col-links { display: flex; flex-direction: column; gap: 0.35rem; }
.footer-bottom { max-width: 1080px; margin: 0 auto; padding: 0.9rem 1.5rem 1.5rem; border-top: 1px solid var(--border); display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; font-size: 0.75rem; }
.footer-bottom-links { display: flex; align-items: center; gap: 0.9rem; flex-wrap: wrap; }
footer a { color: var(--muted); text-decoration: none; transition: color 0.15s ease; }
footer a:hover { color: var(--accent); }
@media (prefers-reduced-motion: reduce) {
  html { scroll-behavior: auto; }
  .card { transition: none; }
  .card:hover { transform: none; }
}
"#;

    let docs_outline = if layout_name == "docs" && !nav_plan.routable.is_empty() {
        render_docs_outline_html_with_lang(&nav_plan, active_slug, base_preview_href, nav_lang)
    } else {
        String::new()
    };

    let main_content = if let Some(page) = focused_page {
        let crumb = render_breadcrumb_html_with_lang(site_title, page, base_preview_href, nav_lang);
        let article = render_page_article_html(page, base_preview_href, true, &ui, nav_lang);
        let pager =
            render_page_stepper_html_with_lang(&nav_plan, &page.slug, base_preview_href, nav_lang);
        let body_section = if layout_name == "docs" && !docs_outline.is_empty() {
            format!(
                "<div class=\"docs-shell\"><aside class=\"docs-nav\" aria-label=\"Page outline\">{docs_outline}</aside><div class=\"docs-stream\">{article}{pager}</div></div>"
            )
        } else {
            format!("{article}{pager}")
        };
        format!("{crumb}{body_section}")
    } else if let Some(missing) = requested_clean {
        let not_found_btn = if locale_spec.code == "en" {
            format!("Return to {} Overview", escape_html(site_title))
        } else {
            format!(
                "{} — {}",
                escape_html(ui.not_found_action),
                escape_html(site_title)
            )
        };
        format!(
            "<section class=\"card\" role=\"region\" aria-label=\"Page not found\"><span class=\"badge\">{}</span><h1>Page “{}” not found</h1><p class=\"card-summary\">This route is unavailable in {}.</p><p class=\"card-body\"><a class=\"pager-btn pager-btn-primary\" href=\"{overview_href}\">{not_found_btn}</a></p></section>",
            escape_html(ui.not_found_badge),
            escape_html(missing),
            escape_html(site_title),
        )
    } else {
        let pages_section = if layout_name == "docs" && !docs_outline.is_empty() {
            format!(
                "<div class=\"docs-shell\"><aside class=\"docs-nav\" aria-label=\"Page outline\">{docs_outline}</aside><section class=\"grid docs-stream\" aria-label=\"Site pages\">{pages_html}</section></div>"
            )
        } else {
            format!("<section class=\"grid\" aria-label=\"Site pages\">{pages_html}</section>")
        };
        format!(
            "<section class=\"hero\"><div class=\"meta-row\"><span class=\"chip\">{}</span><span class=\"chip chip-muted\">HEAV3NS-PRESS • rev {}</span><span class=\"chip chip-muted\">{} · {layout_name}</span></div><h1>{}</h1><p class=\"hero-desc\">{}</p></section>{pages_section}",
            escape_html(domain_label),
            app.micro_revision,
            escape_html(&app.model),
            escape_html(site_title),
            escape_html(site_subtitle),
        )
    };

    let footer_html = render_structured_footer_html_with_lang(
        site_title,
        site_subtitle,
        slug_label,
        &nav_plan,
        base_preview_href,
        nav_lang,
    );
    let is_contact_view =
        focused_page.is_some_and(|p| p.slug == "contact" || p.slug.starts_with("contact-"));
    let launcher_html = if !is_contact_view && base_preview_href.is_some() {
        crate::ui::cms_messenger_renderer::render_floating_messenger_launcher_html_with_ui(
            site_title, slug_label, &ui,
        )
    } else {
        String::new()
    };
    let page_doc_title = match focused_page {
        Some(p) => format!("{} — {}", p.title, site_title),
        None => site_title.to_string(),
    };
    let seo_head_tags = render_seo_head_tags(
        app,
        focused_page,
        site_title,
        site_subtitle,
        slug_label,
        base_preview_href,
    );
    let doc_dir = if locale_spec.rtl { "rtl" } else { "ltr" };

    let html = format!(
        "<!doctype html><html lang=\"{}\" dir=\"{doc_dir}\"><head><meta charset=\"utf-8\"/><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/><title>{}</title><link rel=\"canonical\" href=\"{}\"/><meta name=\"generator\" content=\"HEAV3NS-PRESS + HEAV3NS-MICRO\"/>{seo_head_tags}<style>{theme_vars_css}\n{base_css}</style>{}</head><body id=\"top\" data-layout=\"{layout_name}\" data-density=\"{density_name}\" data-locale=\"{}\"><a class=\"skip-link\" href=\"#main-content\">{}</a><header class=\"topbar\"><div class=\"topbar-inner\"><a class=\"brand\" href=\"{overview_href}\"><span class=\"brand-dot\" aria-hidden=\"true\"></span><span>{}</span></a><div class=\"nav-wrap\">{header_nav_html}{lang_picker_html}<input id=\"theme-toggle\" class=\"theme-input\" type=\"checkbox\" aria-label=\"Toggle color theme\"/><label for=\"theme-toggle\" class=\"theme-btn\">{}</label></div></div></header><main id=\"main-content\">{main_content}</main>{footer_html}{launcher_html}</body></html>",
        escape_html(locale_spec.code),
        escape_html(&page_doc_title),
        escape_html(canonical_url),
        if custom_css.is_empty() {
            String::new()
        } else {
            format!("<style data-layer=\"react-client\">{custom_css}</style>")
        },
        escape_html(locale_spec.code),
        escape_html(ui.skip_to_content),
        escape_html(site_title),
        escape_html(ui.theme),
    );

    Html(html)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::cms::{
        CmsAppFile, CmsAppRecord, CmsFileLayer, CmsPageOverlay, CmsPublishRecord, CmsPublishTarget,
        CmsVisibility, PressRuntimeManifest,
    };
    use chrono::Utc;

    #[test]
    fn render_published_site_applies_micro_theme_and_sections_without_scripts() {
        let now = Utc::now();
        let app = CmsAppRecord {
            app_id: "cms_test".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Theme Site".to_string(),
            description: "Default desc".to_string(),
            model: "gpt-4o".to_string(),
            pool_id: None,
            runtime_manifest: PressRuntimeManifest::for_site("Theme Site"),
            files: vec![CmsAppFile {
                path: "src/micro/pages.ts".to_string(),
                content: r#"export const MICRO_THEME: MicroTheme = {"siteTitle":"Micro Custom Title","subtitle":"Custom micro tagline","accentClass":"emerald","surface":"paper","font":"serif","radius":"pill"};"#.to_string(),
                language: "tsx".to_string(),
                read_only: false,
                layer: CmsFileLayer::ReactClient,
            }],
            pages: vec![CmsPageOverlay {
                slug: "home".to_string(),
                title: "Home".to_string(),
                badge: "v1".to_string(),
                summary: "Summary".to_string(),
                body: vec!["Paragraph 1".to_string()],
                sections: vec![
                    serde_json::json!({
                        "id": "s1",
                        "type": "stats",
                        "heading": "Metrics",
                        "items": [{"label": "Uptime", "value": "99.99%"}]
                    }),
                    serde_json::json!({
                        "id": "s2",
                        "type": "faq",
                        "heading": "Questions",
                        "items": [{"question": "Is it safe?", "answer": "Zero scripts."}]
                    }),
                    serde_json::json!({
                        "id": "s3",
                        "type": "cta",
                        "heading": "Ready?",
                        "subtext": "Deploy now",
                        "buttonLabel": "Launch"
                    }),
                ],
                version: 1,
                sha256_hash: String::new(),
                updated_at: Some(now),
                nav_placement: None,
                nav_group: None,
                translations: Default::default(),
            }],
            micro_revision: 3,
            published: Some(CmsPublishRecord {
                is_published: true,
                publish_target: CmsPublishTarget::Heav3nsPress,
                micro_engine: "HEAV3NS-MICRO".to_string(),
                micro_revision: 3,
                slug: "theme-site".to_string(),
                domain: "theme-site.galx.ai".to_string(),
                published_url: "https://theme-site.galx.ai".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
                bundle_cas_hash: "abc".to_string(),
                published_at: now,
            }),
            created_at: now,
            updated_at: now,
        };

        let html = render_published_site_html(&app).0;
        assert!(!html.contains("<script>"));
        assert!(html.contains("Micro Custom Title"));
        assert!(html.contains("Custom micro tagline"));
        assert!(html.contains("#10b981"));
        assert!(html.contains("#047857"));
        assert!(html.contains("#fbf9f5"));
        assert!(html.contains("Georgia"));
        assert!(html.contains("22px"));
        assert!(html.contains("99.99%"));
        assert!(html.contains("Is it safe?"));
        assert!(html.contains("Launch"));
        assert!(html.contains("data-layout=\"showcase\""));
    }

    #[test]
    fn render_docs_layout_renders_outline_aside_and_airy_density() {
        let now = Utc::now();
        let mut app = CmsAppRecord {
            app_id: "cms_docs".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Docs Portal".to_string(),
            description: "API docs".to_string(),
            model: "gpt-4o".to_string(),
            pool_id: None,
            runtime_manifest: PressRuntimeManifest::for_site("Docs Portal"),
            files: vec![CmsAppFile {
                path: "src/micro/pages.ts".to_string(),
                content: r#"export const MICRO_THEME: MicroTheme = {"siteTitle":"Docs Portal","subtitle":"Guides","accentClass":"indigo","surface":"light","font":"sans","radius":"sharp","layout":"docs","density":"airy"};"#.to_string(),
                language: "tsx".to_string(),
                read_only: false,
                layer: CmsFileLayer::ReactClient,
            }],
            pages: vec![CmsPageOverlay {
                slug: "quickstart".to_string(),
                title: "Quickstart".to_string(),
                badge: "v1".to_string(),
                summary: "Get started".to_string(),
                body: vec!["Install CLI".to_string()],
                sections: vec![],
                version: 1,
                sha256_hash: String::new(),
                updated_at: Some(now),
                nav_placement: None,
                nav_group: None,
                translations: Default::default(),
            }],
            micro_revision: 1,
            published: None,
            created_at: now,
            updated_at: now,
        };
        app.published = None;
        let html = render_published_site_html(&app).0;
        assert!(!html.contains("<script>"));
        assert!(html.contains("data-layout=\"docs\""));
        assert!(html.contains("data-density=\"airy\""));
        assert!(html.contains("<aside class=\"docs-nav\""));
    }

    #[test]
    fn render_multilingual_site_supports_all_19_locales_and_rtl_arabic() {
        use crate::domain::cms::{supported_cms_locales, LocalizedPageCopy};
        let now = Utc::now();
        let mut translations = std::collections::BTreeMap::new();
        translations.insert(
            "ja-JP".to_string(),
            LocalizedPageCopy {
                title: "ホーム".to_string(),
                badge: "v1".to_string(),
                summary: "日本語の概要".to_string(),
                body: vec!["日本語の本文".to_string()],
            },
        );
        translations.insert(
            "ar".to_string(),
            LocalizedPageCopy {
                title: "الرئيسية".to_string(),
                badge: "الإصدار".to_string(),
                summary: "ملخص عربي".to_string(),
                body: vec!["محتوى عربي".to_string()],
            },
        );
        let app = CmsAppRecord {
            app_id: "cms_i18n".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Global Studio".to_string(),
            description: "Worldwide CMS".to_string(),
            model: "gpt-4o".to_string(),
            pool_id: None,
            runtime_manifest: PressRuntimeManifest::for_site("Global Studio"),
            files: vec![CmsAppFile {
                path: "src/micro/pages.ts".to_string(),
                content: r#"export const MICRO_THEME: MicroTheme = {"siteTitle":"Global Studio","subtitle":"Worldwide","accentClass":"indigo","surface":"dark","font":"sans","radius":"rounded","defaultLocale":"en"};"#.to_string(),
                language: "tsx".to_string(),
                read_only: false,
                layer: CmsFileLayer::ReactClient,
            }],
            pages: vec![CmsPageOverlay {
                slug: "home".to_string(),
                title: "Home".to_string(),
                badge: "v1".to_string(),
                summary: "English summary".to_string(),
                body: vec!["English body".to_string()],
                sections: vec![],
                version: 1,
                sha256_hash: String::new(),
                updated_at: Some(now),
                nav_placement: None,
                nav_group: None,
                translations,
            }],
            micro_revision: 1,
            published: Some(CmsPublishRecord {
                is_published: true,
                publish_target: CmsPublishTarget::Heav3nsPress,
                micro_engine: "HEAV3NS-MICRO".to_string(),
                micro_revision: 1,
                slug: "global-studio".to_string(),
                domain: "global-studio.galx.ai".to_string(),
                published_url: "https://global-studio.galx.ai".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
                bundle_cas_hash: "abc".to_string(),
                published_at: now,
            }),
            created_at: now,
            updated_at: now,
        };

        assert_eq!(supported_cms_locales().len(), 19);
        for spec in supported_cms_locales() {
            let static_html =
                render_published_site_html_with_locale(&app, None, None, Some(spec.code), None).0;
            assert!(!static_html.contains("<script>"));
            let html = render_published_site_html_with_locale(
                &app,
                None,
                Some("/v1/cms/sites/global-studio/preview"),
                Some(spec.code),
                None,
            )
            .0;
            assert!(html.contains(&format!("lang=\"{}\"", spec.code)));
            assert!(html.contains(spec.native_name));
            let expected_dir = if spec.rtl {
                "dir=\"rtl\""
            } else {
                "dir=\"ltr\""
            };
            assert!(html.contains(expected_dir));
        }

        let ja_html = render_published_site_html_with_locale(
            &app,
            Some("home"),
            Some("/v1/cms/sites/global-studio/preview"),
            Some("ja-JP"),
            None,
        )
        .0;
        assert!(ja_html.contains("日本語の本文"));
        assert!(ja_html.contains("テーマ"));
        assert!(ja_html.contains("preview?page=home&lang=ja-JP"));
        assert!(ja_html.contains("preview?lang=ja-JP"));

        let ar_html = render_published_site_html_with_locale(
            &app,
            Some("home"),
            Some("/v1/cms/sites/global-studio/preview"),
            Some("ar"),
            None,
        )
        .0;
        assert!(ar_html.contains("<html lang=\"ar\" dir=\"rtl\">"));
        assert!(ar_html.contains("محتوى عربي"));

        let ar_bio = crate::ui::cms_bio_renderer::render_link_in_bio_html_with_locale(
            &app,
            "global-studio",
            Some("/v1/cms/sites/global-studio/preview"),
            Some("ar"),
            None,
        )
        .0;
        assert!(ar_bio.contains("<html lang=\"ar\" dir=\"rtl\">"));

        let sitemap = crate::ui::cms_feeds::render_sitemap_xml(&app);
        for code in [
            "zh-CN", "ja-JP", "vi", "id", "ko-KR", "es-419", "pt-BR", "ru", "uk", "fr", "de",
            "zh-TW", "hi", "tr", "it", "pl", "ar", "ca",
        ] {
            assert!(sitemap.contains(&format!("hreflang=\"{code}\"")));
        }
    }
}
