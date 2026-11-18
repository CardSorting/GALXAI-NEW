// [LAYER: UI]
//! Theme extraction and article/section HTML rendering helpers for `cms_renderer`.

use crate::domain::cms::{CmsAppRecord, CmsPageOverlay, CmsUiStrings};
use crate::plumbing::escape_html;
use crate::ui::cms_nav::page_route_href_with_lang;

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
    pub(crate) theme_id: Option<String>,
    pub(crate) theme_version: Option<String>,
    pub(crate) header_style: Option<String>,
    pub(crate) footer_style: Option<String>,
    pub(crate) hero_style: Option<String>,
    pub(crate) shadow_style: Option<String>,
    pub(crate) heading_font: Option<String>,
    pub(crate) body_font: Option<String>,
    pub(crate) max_width_px: Option<u16>,
    pub(crate) grid_min_col_px: Option<u16>,
    pub(crate) radius_card_px: Option<u16>,
    pub(crate) radius_hero_px: Option<u16>,
    pub(crate) radius_button_px: Option<u16>,
    pub(crate) mobile_bp_px: Option<u16>,
    pub(crate) tablet_bp_px: Option<u16>,
    pub(crate) custom_palette: Option<serde_json::Value>,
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
        for (key, slot) in [
            ("themeId", &mut theme.theme_id),
            ("themeVersion", &mut theme.theme_version),
            ("headerStyle", &mut theme.header_style),
            ("footerStyle", &mut theme.footer_style),
            ("heroStyle", &mut theme.hero_style),
            ("shadowStyle", &mut theme.shadow_style),
            ("headingFont", &mut theme.heading_font),
            ("bodyFont", &mut theme.body_font),
        ] {
            if let Some(s) = val
                .get(key)
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                *slot = Some(s.to_string());
            }
        }
        theme.max_width_px = val
            .get("maxWidthPx")
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok());
        theme.grid_min_col_px = val
            .get("gridMinColPx")
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok());
        theme.radius_card_px = val
            .get("radiusCardPx")
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok());
        theme.radius_hero_px = val
            .get("radiusHeroPx")
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok());
        theme.radius_button_px = val
            .get("radiusButtonPx")
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok());
        theme.mobile_bp_px = val
            .get("mobileBpPx")
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok());
        theme.tablet_bp_px = val
            .get("tabletBpPx")
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok());
        if let Some(cp) = val.get("customPalette") {
            if cp.is_object() {
                theme.custom_palette = Some(cp.clone());
            }
        }
    }
    theme
}

pub(crate) fn render_page_sections_html(sections: &[serde_json::Value]) -> String {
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
        } else if kind == "feature_split" {
            let eyebrow = sec.get("eyebrow").and_then(|v| v.as_str()).unwrap_or("");
            let title = sec.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let desc = sec
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            out.push_str("<div class=\"feature-split\"><div>");
            if !eyebrow.is_empty() {
                out.push_str("<div class=\"feature-eyebrow\">");
                out.push_str(&escape_html(eyebrow));
                out.push_str("</div>");
            }
            if !title.is_empty() {
                out.push_str("<strong>");
                out.push_str(&escape_html(title));
                out.push_str("</strong>");
            }
            if !desc.is_empty() {
                out.push_str("<p class=\"section-sub\">");
                out.push_str(&escape_html(desc));
                out.push_str("</p>");
            }
            out.push_str("</div>");
            if let Some(bullets) = sec.get("bullets").and_then(|v| v.as_array()) {
                out.push_str("<ul class=\"section-items\">");
                for b in bullets {
                    if let Some(text) = b.as_str() {
                        out.push_str("<li>");
                        out.push_str(&escape_html(text));
                        out.push_str("</li>");
                    }
                }
                out.push_str("</ul>");
            }
            out.push_str("</div>");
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
                    out.push_str("<details class=\"faq-item\"");
                    if out.matches("class=\"faq-item\"").count() == 1 {
                        out.push_str(" open");
                    }
                    out.push_str("><summary>");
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
            } else if kind == "testimonials" {
                out.push_str("<div class=\"testimonial-grid\">");
                for item in items {
                    let quote = item.get("quote").and_then(|v| v.as_str()).unwrap_or("");
                    let author = item.get("author").and_then(|v| v.as_str()).unwrap_or("");
                    let role = item.get("role").and_then(|v| v.as_str()).unwrap_or("");
                    out.push_str("<figure class=\"testimonial-card\"><blockquote>“");
                    out.push_str(&escape_html(quote));
                    out.push_str("”</blockquote><figcaption>");
                    out.push_str(&escape_html(author));
                    if !role.is_empty() {
                        out.push_str(" · ");
                        out.push_str(&escape_html(role));
                    }
                    out.push_str("</figcaption></figure>");
                }
                out.push_str("</div>");
            } else if kind == "timeline" {
                out.push_str("<ol class=\"timeline-list\">");
                for item in items {
                    let phase = item.get("phase").and_then(|v| v.as_str()).unwrap_or("");
                    let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let desc = item
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    out.push_str("<li>");
                    if !phase.is_empty() {
                        out.push_str("<div class=\"timeline-phase\">");
                        out.push_str(&escape_html(phase));
                        out.push_str("</div>");
                    }
                    out.push_str("<div class=\"timeline-title\">");
                    out.push_str(&escape_html(title));
                    out.push_str("</div>");
                    if !desc.is_empty() {
                        out.push_str("<div class=\"timeline-desc\">");
                        out.push_str(&escape_html(desc));
                        out.push_str("</div>");
                    }
                    out.push_str("</li>");
                }
                out.push_str("</ol>");
            } else if kind == "gallery" {
                out.push_str("<div class=\"gallery-grid\">");
                for (g_idx, item) in items.iter().enumerate() {
                    let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let caption = item.get("caption").and_then(|v| v.as_str()).unwrap_or("");
                    let aspect = item
                        .get("aspect")
                        .and_then(|v| v.as_str())
                        .unwrap_or("16:9");
                    let plate_svg = match g_idx % 3 {
                        0 => "<svg viewBox=\"0 0 320 140\" width=\"100%\" height=\"100%\" fill=\"none\" aria-hidden=\"true\"><circle cx=\"238\" cy=\"46\" r=\"48\" fill=\"var(--accent)\" fill-opacity=\"0.16\"/><rect x=\"36\" y=\"26\" width=\"156\" height=\"86\" rx=\"8\" fill=\"var(--surface)\" stroke=\"var(--border)\"/><path d=\"M54 88L96 54L132 76L174 44\" stroke=\"var(--accent)\" stroke-width=\"2.4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>",
                        1 => "<svg viewBox=\"0 0 320 140\" width=\"100%\" height=\"100%\" fill=\"none\" aria-hidden=\"true\"><path d=\"M20 104Q95 28 164 82T300 32\" stroke=\"var(--accent)\" stroke-width=\"2.4\" stroke-linecap=\"round\"/><path d=\"M20 116Q108 62 178 96T300 66\" stroke=\"var(--accent2)\" stroke-opacity=\"0.55\" stroke-width=\"1.6\" stroke-dasharray=\"4 4\"/><rect x=\"186\" y=\"76\" width=\"98\" height=\"42\" rx=\"7\" fill=\"var(--surface)\" stroke=\"var(--border)\"/></svg>",
                        _ => "<svg viewBox=\"0 0 320 140\" width=\"100%\" height=\"100%\" fill=\"none\" aria-hidden=\"true\"><polygon points=\"92,114 160,24 228,114\" fill=\"var(--accent)\" fill-opacity=\"0.16\" stroke=\"var(--accent)\" stroke-width=\"1.6\"/><circle cx=\"160\" cy=\"82\" r=\"20\" fill=\"var(--surface)\" stroke=\"var(--accent2)\" stroke-width=\"1.6\"/></svg>",
                    };
                    out.push_str("<div class=\"gallery-plate\"><div class=\"gallery-swatch\">");
                    out.push_str(plate_svg);
                    out.push_str("<span class=\"aspect-tag\">");
                    out.push_str(&escape_html(aspect));
                    out.push_str("</span></div><div class=\"gallery-meta\"><strong>");
                    out.push_str(&escape_html(title));
                    out.push_str("</strong><span>");
                    out.push_str(&escape_html(caption));
                    out.push_str("</span></div></div>");
                }
                out.push_str("</div>");
            } else if kind == "pricing_tiers" {
                out.push_str("<div class=\"pricing-grid\">");
                let total_tiers = items.len();
                for (t_idx, item) in items.iter().enumerate() {
                    let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let price = item.get("price").and_then(|v| v.as_str()).unwrap_or("");
                    let period = item.get("period").and_then(|v| v.as_str()).unwrap_or("");
                    let badge = item.get("badge").and_then(|v| v.as_str()).unwrap_or("");
                    let cta = item
                        .get("ctaLabel")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Select");
                    let featured = t_idx == 1 || total_tiers == 1;
                    out.push_str(if featured {
                        "<div class=\"pricing-card pricing-card-featured\"><span class=\"tier-pill\">Recommended</span><div class=\"pricing-head\"><strong>"
                    } else {
                        "<div class=\"pricing-card\"><div class=\"pricing-head\"><strong>"
                    });
                    out.push_str(&escape_html(name));
                    out.push_str("</strong>");
                    if !badge.is_empty() {
                        out.push_str("<span class=\"price-pill\">");
                        out.push_str(&escape_html(badge));
                    }
                    if !badge.is_empty() {
                        out.push_str("</span>");
                    }
                    out.push_str("</div><div class=\"pricing-price\">");
                    out.push_str(&escape_html(price));
                    if !period.is_empty() {
                        out.push_str(" <span class=\"stat-lbl\">");
                        out.push_str(&escape_html(period));
                        out.push_str("</span>");
                    }
                    out.push_str("</div>");
                    if let Some(feats) = item.get("features").and_then(|v| v.as_array()) {
                        out.push_str("<ul class=\"pricing-features\">");
                        for f in feats {
                            if let Some(txt) = f.as_str() {
                                out.push_str("<li>");
                                out.push_str(&escape_html(txt));
                                out.push_str("</li>");
                            }
                        }
                        out.push_str("</ul>");
                    }
                    out.push_str("<span class=\"cta-pill\">");
                    out.push_str(&escape_html(cta));
                    out.push_str("</span></div>");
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

pub(crate) fn render_page_article_html(
    p: &CmsPageOverlay,
    base_preview_href: Option<&str>,
    fallback_site_slug: &str,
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
    let is_theme_demo = base_preview_href.is_some_and(|h| h.starts_with("/v1/cms/themes/"));
    let messenger_html = if !is_theme_demo
        && is_focused_view
        && (p.slug == "contact" || p.slug.starts_with("contact-"))
    {
        let site_slug = base_preview_href
            .and_then(|h| h.strip_prefix("/v1/cms/sites/"))
            .and_then(|rest| rest.split('/').next())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let clean = fallback_site_slug.trim();
                (!clean.is_empty()).then_some(clean)
            })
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
