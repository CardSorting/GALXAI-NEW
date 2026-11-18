// [LAYER: UI]
//! Published multi-tenant HTML rendering for `HEAV3NS-PRESS` + `HEAV3NS-MICRO` sites.

use axum::response::Html;

use crate::domain::cms::{
    find_cms_locale, negotiate_cms_locale, resolve_page_fields, ui_strings_for_locale,
    CmsAppRecord, CmsPageOverlay,
};
use crate::plumbing::escape_html;
use crate::ui::cms_feeds::render_seo_head_tags;
use crate::ui::cms_nav::{
    build_site_nav_plan, overview_route_href_with_lang, page_route_href_with_lang,
    render_breadcrumb_html_with_lang, render_docs_outline_html_with_lang,
    render_header_navigation_html_with_lang, render_language_picker_html,
    render_page_stepper_html_with_lang, render_structured_footer_html_with_lang,
};
pub(crate) use crate::ui::cms_renderer_sections::render_page_article_html;
use crate::ui::cms_theme_css::{render_theme_vars_css, resolve_site_appearance, BASE_SITE_CSS};

#[cfg(test)]
pub(crate) fn render_published_site_html(app: &CmsAppRecord) -> Html<String> {
    render_published_site_html_with_route(app, None, None)
}

pub(crate) fn extract_site_title_and_subtitle(app: &CmsAppRecord) -> (String, String) {
    let appearance = resolve_site_appearance(app);
    (
        appearance.site_title.unwrap_or_else(|| app.name.clone()),
        appearance
            .subtitle
            .unwrap_or_else(|| app.description.clone()),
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
    let appearance = resolve_site_appearance(app);
    let active_locale = negotiate_cms_locale(
        requested_lang,
        accept_lang,
        appearance.default_locale.as_deref(),
        &appearance.enabled_locales,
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
    let site_title = appearance.site_title.as_deref().unwrap_or(&app.name);
    let site_subtitle = appearance.subtitle.as_deref().unwrap_or(&app.description);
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
    let fallback_slug = if slug_label.is_empty() {
        app.app_id.as_str()
    } else {
        slug_label
    };

    let layout_name = appearance.visual.layout_mode.as_str();
    let density_name = appearance.visual.density.as_str();
    let header_style = appearance.visual.header_style.as_str();
    let footer_style = appearance.visual.footer_style.as_str();
    let hero_style = appearance.visual.hero_style.as_str();
    let theme_id_attr = appearance.theme_id.as_str();
    let theme_ver_attr = appearance.theme_version.as_str();

    let nav_lang = if requested_lang.is_some()
        || locale_spec.code
            != crate::domain::cms::normalize_cms_locale(appearance.default_locale.as_deref())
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
        &appearance.enabled_locales,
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
        .map(|p| {
            render_page_article_html(p, base_preview_href, fallback_slug, false, &ui, nav_lang)
        })
        .collect::<Vec<_>>()
        .join("\n");

    let custom_css: String = app
        .files
        .iter()
        .filter(|f| f.path.ends_with(".css"))
        .map(|f| {
            let mut out = String::with_capacity(f.content.len());
            let lower = f.content.to_ascii_lowercase();
            let mut cursor = 0usize;
            while let Some(pos) = lower[cursor..].find("</style") {
                out.push_str(&f.content[cursor..cursor + pos]);
                out.push_str("<\\/style");
                cursor += pos + "</style".len();
            }
            out.push_str(&f.content[cursor..]);
            out
        })
        .collect::<Vec<_>>()
        .join("\n");

    let theme_vars_css = render_theme_vars_css(&appearance);
    let base_css = BASE_SITE_CSS;

    let is_theme_demo = base_preview_href.is_some_and(|h| h.starts_with("/v1/cms/themes/"));
    let docs_outline = if layout_name == "docs" && !nav_plan.routable.is_empty() {
        render_docs_outline_html_with_lang(&nav_plan, active_slug, base_preview_href, nav_lang)
    } else {
        String::new()
    };
    let portal_base = if is_theme_demo {
        String::new()
    } else if base_preview_href.is_some() {
        format!("/v1/cms/sites/{}/portal", escape_html(slug_label))
    } else if !slug_label.is_empty() {
        "/portal".to_string()
    } else {
        String::new()
    };

    let main_content = if let Some(page) = focused_page {
        let crumb = render_breadcrumb_html_with_lang(site_title, page, base_preview_href, nav_lang);
        let article =
            render_page_article_html(page, base_preview_href, fallback_slug, true, &ui, nav_lang);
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
        let primary_page_href = public_pages
            .first()
            .map(|p| page_route_href_with_lang(&p.slug, base_preview_href, nav_lang))
            .unwrap_or_else(|| overview_href.clone());
        let secondary_page_href = public_pages
            .get(1)
            .map(|p| page_route_href_with_lang(&p.slug, base_preview_href, nav_lang))
            .unwrap_or_else(|| primary_page_href.clone());
        let secondary_label = public_pages
            .get(1)
            .map(|p| escape_html(&p.badge))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Explore Pages".to_string());
        let hero_cta_row = if !portal_base.is_empty() && base_preview_href.is_some() {
            format!(
                "<p class=\"hero-actions\"><a class=\"pager-btn pager-btn-primary\" href=\"{portal_base}?view=shop\">Shop &amp; Cart Portal</a><a class=\"pager-btn\" href=\"{portal_base}?view=track\">Track an Order</a><a class=\"pager-btn\" href=\"{portal_base}?view=orders\">Recent Orders</a></p>"
            )
        } else {
            format!(
                "<p class=\"hero-actions\"><a class=\"pager-btn pager-btn-primary\" href=\"{primary_page_href}\">Start Exploring &rarr;</a><a class=\"pager-btn\" href=\"{secondary_page_href}\">{secondary_label}</a></p>"
            )
        };
        let hero_left = format!(
            "<div class=\"hero-main\"><div class=\"meta-row\"><span class=\"chip\">{}</span><span class=\"chip chip-muted\">HEAV3NS-PRESS • rev {}</span><span class=\"chip chip-muted\">{} · {layout_name}</span></div><h1>{}</h1><p class=\"hero-desc\">{}</p>{hero_cta_row}</div>",
            escape_html(domain_label),
            app.micro_revision,
            escape_html(&app.model),
            escape_html(site_title),
            escape_html(site_subtitle),
        );
        let hero_inner = if hero_style == "split_asymmetric"
            || layout_name == "split_hero"
            || layout_name == "studio_bento"
            || layout_name == "storefront_grid"
        {
            let panel_items: String = public_pages
                .iter()
                .take(3)
                .map(|p| {
                    let href = page_route_href_with_lang(&p.slug, base_preview_href, nav_lang);
                    format!(
                        "<li class=\"hero-showcase-item\"><span><strong>{}</strong></span><a class=\"chip chip-muted\" href=\"{href}\">/{}</a></li>",
                        escape_html(&p.title),
                        escape_html(&p.slug),
                    )
                })
                .collect();
            let tid_lower = appearance.theme_id.to_ascii_lowercase();
            let svg_body = if tid_lower.contains("monolith")
                || tid_lower.contains("forma")
                || tid_lower.contains("atelier")
                || layout_name == "studio_bento"
            {
                "<polygon points=\"46,112 126,64 126,22 46,68\" fill=\"var(--surface)\" stroke=\"var(--text)\" stroke-opacity=\"0.6\" stroke-width=\"1.3\"/><polygon points=\"126,64 220,98 220,42 126,22\" fill=\"var(--accent)\" fill-opacity=\"0.2\" stroke=\"var(--accent)\" stroke-width=\"1.4\"/><polygon points=\"46,68 126,22 220,42 140,84\" fill=\"var(--accent2)\" fill-opacity=\"0.24\" stroke=\"var(--text)\" stroke-opacity=\"0.65\" stroke-width=\"1.1\"/><circle cx=\"294\" cy=\"58\" r=\"24\" stroke=\"var(--accent)\" stroke-dasharray=\"4 3\"/><circle cx=\"294\" cy=\"58\" r=\"5\" fill=\"var(--accent-solid)\"/>"
            } else if tid_lower.contains("bistro")
                || tid_lower.contains("botan")
                || tid_lower.contains("solstice")
                || tid_lower.contains("kinto")
                || layout_name == "garden"
            {
                "<circle cx=\"252\" cy=\"65\" r=\"46\" fill=\"var(--accent)\" fill-opacity=\"0.14\" stroke=\"var(--accent)\" stroke-opacity=\"0.4\"/><path d=\"M76 110C84 72 118 42 162 24\" stroke=\"var(--accent)\" stroke-width=\"2.2\" stroke-linecap=\"round\"/><path d=\"M98 78C70 70 60 50 64 32C88 38 98 54 98 78Z\" fill=\"var(--accent)\" fill-opacity=\"0.24\" stroke=\"var(--accent)\" stroke-width=\"1.3\"/><path d=\"M126 56C150 48 164 62 160 80C138 80 126 70 126 56Z\" fill=\"var(--accent2)\" fill-opacity=\"0.26\" stroke=\"var(--accent2)\" stroke-width=\"1.3\"/>"
            } else if layout_name == "editorial" || layout_name == "magazine" {
                "<line x1=\"24\" y1=\"28\" x2=\"336\" y2=\"28\" stroke=\"var(--text)\" stroke-opacity=\"0.7\" stroke-width=\"1.8\"/><circle cx=\"262\" cy=\"72\" r=\"30\" stroke=\"var(--accent)\" stroke-width=\"1.4\"/><ellipse cx=\"262\" cy=\"72\" rx=\"14\" ry=\"30\" stroke=\"var(--accent2)\" stroke-width=\"1.1\"/><path d=\"M28 50H190M28 66H172M28 82H154M28 98H184\" stroke=\"var(--text)\" stroke-opacity=\"0.55\" stroke-width=\"1.8\" stroke-linecap=\"round\"/>"
            } else {
                "<path d=\"M16 98L76 68L130 82L196 36L262 52L338 20V116H16Z\" fill=\"var(--accent)\" fill-opacity=\"0.14\"/><path d=\"M16 98L76 68L130 82L196 36L262 52L338 20\" stroke=\"var(--accent)\" stroke-width=\"2.4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><circle cx=\"196\" cy=\"36\" r=\"4.5\" fill=\"var(--accent2)\"/><circle cx=\"338\" cy=\"20\" r=\"4.5\" fill=\"var(--accent-solid)\"/>"
            };
            let panel_art = format!(
                "<div class=\"hero-specimen-art\"><svg viewBox=\"0 0 360 130\" width=\"100%\" height=\"100%\" fill=\"none\" aria-hidden=\"true\">{svg_body}</svg></div>"
            );
            format!(
                "<div class=\"hero-split-grid\">{hero_left}<aside class=\"hero-showcase-panel\" aria-label=\"Page flow overview\"><div class=\"hero-showcase-kicker\">Site Architecture · {layout_name}</div>{panel_art}<ul class=\"hero-showcase-list\">{panel_items}</ul></aside></div>"
            )
        } else {
            hero_left
        };
        format!("<section class=\"hero\">{hero_inner}</section>{pages_section}")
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
    let launcher_html = if !is_contact_view && !is_theme_demo && base_preview_href.is_some() {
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
    let commerce_nav_html = if portal_base.is_empty() {
        String::new()
    } else {
        let lang_q = nav_lang
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|l| format!("&lang={}", escape_html(l)))
            .unwrap_or_default();
        format!(
            "<nav class=\"nav-commerce\" aria-label=\"Storefront and order actions\"><a class=\"commerce-link commerce-link-primary\" href=\"{portal_base}?view=shop{lang_q}\">Shop</a><a class=\"commerce-link\" href=\"{portal_base}?view=cart{lang_q}\">Cart</a><a class=\"commerce-link\" href=\"{portal_base}?view=track{lang_q}\">Track Order</a></nav>"
        )
    };
    let doc_dir = if locale_spec.rtl { "rtl" } else { "ltr" };

    let html = format!(
        "<!doctype html><html lang=\"{}\" dir=\"{doc_dir}\"><head><meta charset=\"utf-8\"/><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/><title>{}</title><link rel=\"canonical\" href=\"{}\"/><meta name=\"generator\" content=\"HEAV3NS-PRESS + HEAV3NS-MICRO\"/>{seo_head_tags}<style>{theme_vars_css}\n{base_css}</style>{}</head><body id=\"top\" data-theme-id=\"{}\" data-theme-version=\"{}\" data-layout=\"{layout_name}\" data-header-style=\"{header_style}\" data-footer-style=\"{footer_style}\" data-hero-style=\"{hero_style}\" data-density=\"{density_name}\" data-locale=\"{}\"><a class=\"skip-link\" href=\"#main-content\">{}</a><header class=\"topbar\"><div class=\"topbar-inner\"><a class=\"brand\" href=\"{overview_href}\"><span class=\"brand-dot\" aria-hidden=\"true\"></span><span>{}</span></a><div class=\"nav-wrap\">{header_nav_html}{commerce_nav_html}{lang_picker_html}<input id=\"theme-toggle\" class=\"theme-input\" type=\"checkbox\" aria-label=\"Toggle color theme\"/><label for=\"theme-toggle\" class=\"theme-btn\">{}</label></div></div></header><main id=\"main-content\">{main_content}</main>{footer_html}{launcher_html}</body></html>",
        escape_html(locale_spec.code),
        escape_html(&page_doc_title),
        escape_html(canonical_url),
        if custom_css.is_empty() {
            String::new()
        } else {
            format!("<style data-layer=\"react-client\">{custom_css}</style>")
        },
        escape_html(theme_id_attr),
        escape_html(theme_ver_attr),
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
            theme_binding: None,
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
        assert!(html.contains("/portal?view=shop"));
        assert!(html.contains("/portal?view=cart"));
        assert!(html.contains("/portal?view=track"));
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
            theme_binding: None,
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
            theme_binding: None,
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
