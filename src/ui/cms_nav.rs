// [LAYER: UI]
//! Adaptive header overflow, multi-route links, breadcrumbs, and structured footer helpers
//! for rendered `HEAV3NS-PRESS` + `HEAV3NS-MICRO` CMS sites.

use std::collections::BTreeMap;

use crate::domain::cms::{find_cms_locale, supported_cms_locales, CmsPageOverlay};
use crate::plumbing::escape_html;

const MAX_INLINE_NO_OVERFLOW: usize = 5;
const MAX_INLINE_WITH_OVERFLOW: usize = 4;

pub struct SiteNavPlan<'a> {
    pub primary: Vec<&'a CmsPageOverlay>,
    pub overflow: Vec<&'a CmsPageOverlay>,
    pub footer_groups: Vec<(String, Vec<&'a CmsPageOverlay>)>,
    pub routable: Vec<&'a CmsPageOverlay>,
}

fn norm_placement(page: &CmsPageOverlay) -> &str {
    match page.nav_placement.as_deref().map(str::trim) {
        Some("header") => "header",
        Some("footer") => "footer",
        Some("hidden") => "hidden",
        _ => "auto",
    }
}

fn norm_group(page: &CmsPageOverlay, fallback: &str) -> String {
    match page.nav_group.as_deref().map(str::trim) {
        Some(g) if !g.is_empty() => g.to_string(),
        _ => fallback.to_string(),
    }
}

pub fn page_route_href(page_slug: &str, base_preview_href: Option<&str>) -> String {
    page_route_href_with_lang(page_slug, base_preview_href, None)
}

pub fn page_route_href_with_lang(
    page_slug: &str,
    base_preview_href: Option<&str>,
    lang: Option<&str>,
) -> String {
    let encoded = escape_html(page_slug);
    let lang_suffix = lang
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|l| format!("&lang={}", escape_html(l)))
        .unwrap_or_default();
    match base_preview_href {
        Some(base) => format!("{base}?page={encoded}{lang_suffix}"),
        None => format!("?page={encoded}{lang_suffix}"),
    }
}

pub fn overview_route_href(base_preview_href: Option<&str>) -> String {
    overview_route_href_with_lang(base_preview_href, None)
}

pub fn overview_route_href_with_lang(
    base_preview_href: Option<&str>,
    lang: Option<&str>,
) -> String {
    let base = base_preview_href.unwrap_or("?");
    match lang.map(str::trim).filter(|s| !s.is_empty()) {
        Some(l) if base == "?" => format!("?lang={}", escape_html(l)),
        Some(l) => format!("{base}?lang={}", escape_html(l)),
        None => base.to_string(),
    }
}

pub fn render_language_picker_html(
    enabled_locales: &[String],
    active_locale: &str,
    active_slug: Option<&str>,
    base_preview_href: Option<&str>,
    aria_label: &str,
) -> String {
    let specs: Vec<_> = if enabled_locales.is_empty() {
        supported_cms_locales().iter().collect()
    } else {
        if enabled_locales.len() <= 1 {
            return String::new();
        }
        let mut out = Vec::new();
        for code in enabled_locales {
            let spec = find_cms_locale(code);
            if !out
                .iter()
                .any(|s: &&crate::domain::cms::CmsLocaleSpec| s.code == spec.code)
            {
                out.push(spec);
            }
        }
        out
    };
    let current = find_cms_locale(active_locale);
    let base = base_preview_href.unwrap_or("");
    let links: String = specs
        .into_iter()
        .map(|spec| {
            let href = match active_slug {
                Some(slug) => format!(
                    "{base}?page={}&lang={}",
                    escape_html(slug),
                    escape_html(spec.code)
                ),
                None => format!("{base}?lang={}", escape_html(spec.code)),
            };
            let active_cls = if spec.code == current.code {
                "nav-more-link nav-more-link-active"
            } else {
                "nav-more-link"
            };
            let dir_attr = if spec.rtl { " dir=\"rtl\"" } else { "" };
            format!(
                "<a class=\"{active_cls}\" href=\"{href}\" hreflang=\"{}\" lang=\"{}\"{dir_attr}><span>{}</span></a>",
                escape_html(spec.code),
                escape_html(spec.code),
                escape_html(spec.native_name),
            )
        })
        .collect();
    format!(
        "<details class=\"nav-more lang-picker\"><summary class=\"nav-more-btn\" aria-label=\"{}\">🌐 {} ▾</summary><div class=\"nav-more-panel\" role=\"menu\">{links}</div></details>",
        escape_html(aria_label),
        escape_html(current.native_name),
    )
}

/// Partitions site pages into uncluttered primary header items, overflow menu items,
/// grouped footer directory columns, and sequential Prev/Next routing order.
pub fn build_site_nav_plan<'a>(pages: &'a [CmsPageOverlay]) -> SiteNavPlan<'a> {
    let mut header_pinned = Vec::new();
    let mut header_auto = Vec::new();
    let mut routable = Vec::new();

    for p in pages {
        let placement = norm_placement(p);
        if placement != "hidden" {
            routable.push(p);
        }
        match placement {
            "header" => header_pinned.push(p),
            "auto" => header_auto.push(p),
            _ => {}
        }
    }

    let mut header_candidates = Vec::with_capacity(header_pinned.len() + header_auto.len());
    header_candidates.extend(header_pinned);
    header_candidates.extend(header_auto);

    let (primary, overflow) = if header_candidates.len() <= MAX_INLINE_NO_OVERFLOW {
        (header_candidates, Vec::new())
    } else {
        let split_at = MAX_INLINE_WITH_OVERFLOW.min(header_candidates.len());
        (
            header_candidates[..split_at].to_vec(),
            header_candidates[split_at..].to_vec(),
        )
    };

    let mut group_order: Vec<String> = Vec::new();
    let mut group_map: BTreeMap<String, Vec<&'a CmsPageOverlay>> = BTreeMap::new();
    for p in &routable {
        let placement = norm_placement(p);
        let fallback = if placement == "footer" || overflow.iter().any(|o| o.slug == p.slug) {
            "More Pages"
        } else {
            "Explore"
        };
        let grp = norm_group(p, fallback);
        if !group_map.contains_key(&grp) {
            group_order.push(grp.clone());
        }
        group_map.entry(grp).or_default().push(*p);
    }

    let footer_groups = group_order
        .into_iter()
        .filter_map(|g| group_map.remove(&g).map(|items| (g, items)))
        .collect();

    SiteNavPlan {
        primary,
        overflow,
        footer_groups,
        routable,
    }
}

#[allow(dead_code)]
pub fn render_header_navigation_html(
    plan: &SiteNavPlan<'_>,
    active_slug: Option<&str>,
    base_preview_href: Option<&str>,
) -> String {
    render_header_navigation_html_with_lang(plan, active_slug, base_preview_href, None)
}

pub fn render_header_navigation_html_with_lang(
    plan: &SiteNavPlan<'_>,
    active_slug: Option<&str>,
    base_preview_href: Option<&str>,
    lang: Option<&str>,
) -> String {
    let mut inline_links = String::new();
    for page in &plan.primary {
        let href = page_route_href_with_lang(&page.slug, base_preview_href, lang);
        let active_attr = if active_slug == Some(page.slug.as_str()) {
            " aria-current=\"page\""
        } else {
            ""
        };
        let active_cls = if active_slug == Some(page.slug.as_str()) {
            " nav-link nav-link-active"
        } else {
            " nav-link"
        };
        inline_links.push_str(&format!(
            "<a class=\"{active_cls}\" href=\"{href}\"{active_attr}>{}</a>",
            escape_html(&page.title)
        ));
    }

    let overflow_html = if plan.overflow.is_empty() {
        String::new()
    } else {
        let active_in_overflow =
            active_slug.is_some_and(|s| plan.overflow.iter().any(|p| p.slug == s));
        let summary_cls = if active_in_overflow {
            "nav-more-btn nav-link-active"
        } else {
            "nav-more-btn"
        };
        let mut items = String::new();
        let mut group_order: Vec<String> = Vec::new();
        let mut group_map: BTreeMap<String, Vec<&CmsPageOverlay>> = BTreeMap::new();
        for p in &plan.overflow {
            let grp = norm_group(p, "More Pages");
            if !group_map.contains_key(&grp) {
                group_order.push(grp.clone());
            }
            group_map.entry(grp).or_default().push(*p);
        }
        for grp in group_order {
            if let Some(list) = group_map.get(&grp) {
                items.push_str(&format!(
                    "<div class=\"nav-more-section-title\">{}</div>",
                    escape_html(&grp)
                ));
                for p in list {
                    let href = page_route_href_with_lang(&p.slug, base_preview_href, lang);
                    let cls = if active_slug == Some(p.slug.as_str()) {
                        "nav-more-link nav-more-link-active"
                    } else {
                        "nav-more-link"
                    };
                    items.push_str(&format!(
                        "<a class=\"{cls}\" href=\"{href}\"><span>{}</span></a>",
                        escape_html(&p.title)
                    ));
                }
            }
        }
        format!(
            "<details class=\"nav-more\"><summary class=\"{summary_cls}\">More ({}) ▾</summary><div class=\"nav-more-panel\" role=\"menu\">{items}</div></details>",
            plan.overflow.len()
        )
    };

    let mobile_items: String = plan
        .footer_groups
        .iter()
        .map(|(grp, list)| {
            let links: String = list
                .iter()
                .map(|p| {
                    let href = page_route_href_with_lang(&p.slug, base_preview_href, lang);
                    let cls = if active_slug == Some(p.slug.as_str()) {
                        "mobile-nav-link nav-more-link-active"
                    } else {
                        "mobile-nav-link"
                    };
                    format!("<a class=\"{cls}\" href=\"{href}\">{}</a>", escape_html(&p.title))
                })
                .collect();
            format!(
                "<div class=\"mobile-nav-group\"><div class=\"mobile-nav-label\">{}</div>{links}</div>",
                escape_html(grp)
            )
        })
        .collect();

    let mobile_drawer = if plan.routable.is_empty() {
        String::new()
    } else {
        format!(
            "<details class=\"mobile-nav\"><summary class=\"theme-btn\" aria-label=\"Open site navigation\">Menu ▾</summary><div class=\"mobile-nav-panel\">{mobile_items}</div></details>"
        )
    };

    format!(
        "<nav class=\"nav nav-desktop\" aria-label=\"Primary navigation\">{inline_links}{overflow_html}</nav>{mobile_drawer}"
    )
}

#[allow(dead_code)]
pub fn render_breadcrumb_html(
    site_title: &str,
    page: &CmsPageOverlay,
    base_preview_href: Option<&str>,
) -> String {
    render_breadcrumb_html_with_lang(site_title, page, base_preview_href, None)
}

pub fn render_breadcrumb_html_with_lang(
    site_title: &str,
    page: &CmsPageOverlay,
    base_preview_href: Option<&str>,
    lang: Option<&str>,
) -> String {
    let home_href = overview_route_href_with_lang(base_preview_href, lang);
    let group_crumb = page
        .nav_group
        .as_deref()
        .map(str::trim)
        .filter(|g| !g.is_empty())
        .map(|g| {
            format!(
                "<span class=\"crumb-sep\">/</span><span>{}</span>",
                escape_html(g)
            )
        })
        .unwrap_or_default();
    format!(
        "<nav class=\"breadcrumbs\" aria-label=\"Breadcrumb\"><a href=\"{home_href}\">{}</a>{group_crumb}<span class=\"crumb-sep\">/</span><span aria-current=\"page\">{}</span></nav>",
        escape_html(site_title),
        escape_html(&page.title)
    )
}

#[allow(dead_code)]
pub fn render_page_stepper_html(
    plan: &SiteNavPlan<'_>,
    active_slug: &str,
    base_preview_href: Option<&str>,
) -> String {
    render_page_stepper_html_with_lang(plan, active_slug, base_preview_href, None)
}

pub fn render_page_stepper_html_with_lang(
    plan: &SiteNavPlan<'_>,
    active_slug: &str,
    base_preview_href: Option<&str>,
    lang: Option<&str>,
) -> String {
    let idx = plan.routable.iter().position(|p| p.slug == active_slug);
    let Some(pos) = idx else {
        return String::new();
    };
    let prev = if pos > 0 {
        plan.routable.get(pos - 1).copied()
    } else {
        None
    };
    let next = plan.routable.get(pos + 1).copied();
    let overview_href = overview_route_href_with_lang(base_preview_href, lang);

    let prev_html = match prev {
        Some(p) => format!(
            "<a class=\"pager-btn\" href=\"{}\">&larr; {}</a>",
            page_route_href_with_lang(&p.slug, base_preview_href, lang),
            escape_html(&p.title)
        ),
        None => format!("<a class=\"pager-btn\" href=\"{overview_href}\">&larr; Overview</a>"),
    };
    let next_html = match next {
        Some(p) => format!(
            "<a class=\"pager-btn pager-btn-primary\" href=\"{}\">{} &rarr;</a>",
            page_route_href_with_lang(&p.slug, base_preview_href, lang),
            escape_html(&p.title)
        ),
        None => format!("<a class=\"pager-btn\" href=\"{overview_href}\">All Pages &rarr;</a>"),
    };

    format!(
        "<nav class=\"page-pager\" aria-label=\"Page pagination\">{prev_html}<span class=\"pager-pos\">Page {} of {}</span>{next_html}</nav>",
        pos + 1,
        plan.routable.len()
    )
}

#[allow(dead_code)]
pub fn render_docs_outline_html(
    plan: &SiteNavPlan<'_>,
    active_slug: Option<&str>,
    base_preview_href: Option<&str>,
) -> String {
    render_docs_outline_html_with_lang(plan, active_slug, base_preview_href, None)
}

pub fn render_docs_outline_html_with_lang(
    plan: &SiteNavPlan<'_>,
    active_slug: Option<&str>,
    base_preview_href: Option<&str>,
    lang: Option<&str>,
) -> String {
    plan.footer_groups
        .iter()
        .map(|(group_name, group_pages)| {
            let links: String = group_pages
                .iter()
                .map(|p| {
                    let href = page_route_href_with_lang(&p.slug, base_preview_href, lang);
                    let active_cls = if active_slug == Some(p.slug.as_str()) {
                        "docs-nav-link docs-nav-link-active"
                    } else {
                        "docs-nav-link"
                    };
                    format!("<a class=\"{active_cls}\" href=\"{href}\">{}</a>", escape_html(&p.title))
                })
                .collect();
            format!(
                "<div class=\"docs-nav-section\"><div class=\"docs-nav-title\">{}</div>{links}</div>",
                escape_html(group_name)
            )
        })
        .collect()
}

#[allow(dead_code)]
pub fn render_structured_footer_html(
    site_title: &str,
    site_subtitle: &str,
    slug_label: &str,
    plan: &SiteNavPlan<'_>,
    base_preview_href: Option<&str>,
) -> String {
    render_structured_footer_html_with_lang(
        site_title,
        site_subtitle,
        slug_label,
        plan,
        base_preview_href,
        None,
    )
}

pub fn render_structured_footer_html_with_lang(
    site_title: &str,
    site_subtitle: &str,
    slug_label: &str,
    plan: &SiteNavPlan<'_>,
    base_preview_href: Option<&str>,
    lang: Option<&str>,
) -> String {
    let is_legal_bar_slug = |slug: &str| {
        let lower = slug.to_ascii_lowercase();
        lower == "privacy"
            || lower.starts_with("privacy-")
            || lower == "cookies"
            || lower.starts_with("cookie")
            || lower == "terms"
            || lower.starts_with("terms-")
    };

    let mut columns: Vec<(String, Vec<&CmsPageOverlay>)> = Vec::new();
    for (group_name, group_pages) in &plan.footer_groups {
        let dir_pages: Vec<&CmsPageOverlay> = group_pages
            .iter()
            .copied()
            .filter(|p| !is_legal_bar_slug(&p.slug))
            .collect();
        if dir_pages.is_empty() {
            continue;
        }
        if columns.len() < 3 {
            columns.push((group_name.clone(), dir_pages));
        } else if let Some(last) = columns.get_mut(2) {
            last.0 = "More & Archive".to_string();
            last.1.extend(dir_pages);
        }
    }

    let cols_html: String = columns
        .iter()
        .map(|(group_name, group_pages)| {
            let links: String = group_pages
                .iter()
                .map(|p| {
                    format!(
                        "<a href=\"{}\">{}</a>",
                        page_route_href_with_lang(&p.slug, base_preview_href, lang),
                        escape_html(&p.title)
                    )
                })
                .collect();
            format!(
                "<div class=\"footer-col\"><div class=\"footer-col-title\">{}</div><div class=\"footer-col-links\">{links}</div></div>",
                escape_html(group_name)
            )
        })
        .collect();

    let feeds_col = if slug_label.is_empty() {
        String::new()
    } else {
        let slug_esc = escape_html(slug_label);
        let home_href = overview_route_href_with_lang(base_preview_href, lang);
        let prefix = if base_preview_href.is_some() {
            format!("/v1/cms/sites/{slug_esc}")
        } else {
            String::new()
        };
        let lang_q = lang
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|l| format!("?lang={}", escape_html(l)))
            .unwrap_or_default();
        format!(
            "<div class=\"footer-col\"><div class=\"footer-col-title\">Discovery &amp; Feeds</div><div class=\"footer-col-links\"><a href=\"{home_href}\">Site Overview</a><a href=\"{prefix}/portal{lang_q}\">Portal &amp; Admin</a><a href=\"{prefix}/sitemap.xml\">Sitemap XML</a><a href=\"{prefix}/atom.xml\">Atom Feed</a><a href=\"{prefix}/rss.xml\">RSS Feed</a><a href=\"{prefix}/feed.json\">JSON Feed</a><a href=\"{prefix}/llms.txt\">llms.txt</a><a href=\"/v1/cms/sites/{slug_esc}\">Manifest JSON</a></div></div>"
        )
    };

    let compliance_links: String = plan
        .routable
        .iter()
        .filter(|p| is_legal_bar_slug(&p.slug))
        .map(|p| {
            format!(
                "<a href=\"{}\">{}</a>",
                page_route_href_with_lang(&p.slug, base_preview_href, lang),
                escape_html(&p.title)
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let bottom_bar = format!(
        "<div class=\"footer-bottom\"><span>&copy; {} &bull; Immutable CAS + WAL</span><div class=\"footer-bottom-links\">{compliance_links}<a href=\"#top\">Back to top &uarr;</a></div></div>",
        escape_html(site_title),
    );

    format!(
        "<footer><div class=\"footer-grid\"><div class=\"footer-brand\"><div class=\"footer-brand-title\">{}</div><p class=\"footer-brand-desc\">{}</p><span class=\"footer-core-note\">Powered by HEAV3NS-PRESS &bull; HEAV3NS-MICRO</span></div>{cols_html}{feeds_col}</div>{bottom_bar}</footer>",
        escape_html(site_title),
        escape_html(site_subtitle)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::cms::{
        CmsAppRecord, CmsPublishRecord, CmsPublishTarget, CmsVisibility, PressRuntimeManifest,
    };
    use crate::ui::cms_renderer::render_published_site_html_with_route;
    use chrono::Utc;

    fn sample_page(
        slug: &str,
        title: &str,
        placement: Option<&str>,
        group: Option<&str>,
    ) -> CmsPageOverlay {
        CmsPageOverlay {
            slug: slug.to_string(),
            title: title.to_string(),
            badge: "v1".to_string(),
            summary: format!("Summary for {title}"),
            body: vec![format!("Content for {title}")],
            sections: vec![],
            nav_placement: placement.map(str::to_string),
            nav_group: group.map(str::to_string),
            translations: std::collections::BTreeMap::new(),
            version: 1,
            sha256_hash: String::new(),
            updated_at: None,
        }
    }

    #[test]
    fn scalable_nav_overflows_after_five_and_separates_footer_and_hidden_pages() {
        let now = Utc::now();
        let pages = vec![
            sample_page("home", "Home", Some("header"), Some("Product")),
            sample_page("features", "Features", None, Some("Product")),
            sample_page("pricing", "Pricing", None, Some("Product")),
            sample_page("docs", "Docs", None, Some("Resources")),
            sample_page("changelog", "Changelog", None, Some("Resources")),
            sample_page("security", "Security", None, Some("Resources")),
            sample_page("careers", "Careers", Some("footer"), Some("Company")),
            sample_page("secret-preview", "Secret Preview", Some("hidden"), None),
        ];
        let plan = build_site_nav_plan(&pages);
        assert_eq!(plan.primary.len(), 4);
        assert_eq!(plan.overflow.len(), 2);
        assert!(plan.overflow.iter().any(|p| p.slug == "changelog"));
        assert!(plan.overflow.iter().any(|p| p.slug == "security"));
        assert!(!plan.primary.iter().any(|p| p.slug == "careers"));
        assert!(!plan.routable.iter().any(|p| p.slug == "secret-preview"));

        let app = CmsAppRecord {
            app_id: "cms_nav".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Growing CMS".to_string(),
            description: "Multi-page architecture".to_string(),
            model: "gpt-4o".to_string(),
            pool_id: None,
            runtime_manifest: PressRuntimeManifest::for_site("Growing CMS"),
            files: vec![],
            pages,
            micro_revision: 2,
            published: Some(CmsPublishRecord {
                is_published: true,
                publish_target: CmsPublishTarget::Heav3nsPress,
                micro_engine: "HEAV3NS-MICRO".to_string(),
                micro_revision: 2,
                slug: "growing-cms".to_string(),
                domain: "growing-cms.galx.ai".to_string(),
                published_url: "https://growing-cms.galx.ai".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
                bundle_cas_hash: "def".to_string(),
                published_at: now,
            }),
            created_at: now,
            updated_at: now,
        };
        let html = render_published_site_html_with_route(
            &app,
            Some("pricing"),
            Some("/v1/cms/sites/growing-cms/preview"),
        )
        .0;
        assert!(html.contains("More (2)"));
        assert!(html.contains("class=\"breadcrumbs\""));
        assert!(html.contains("Page 3 of 7"));
        assert!(html.contains("<footer>"));
        assert!(html.contains("Company"));
        assert!(!html.contains("Secret Preview"));

        let secret_html = render_published_site_html_with_route(
            &app,
            Some("secret-preview"),
            Some("/v1/cms/sites/growing-cms/preview"),
        )
        .0;
        assert!(secret_html.contains("Secret Preview"));

        let missing_html = render_published_site_html_with_route(
            &app,
            Some("nonexistent"),
            Some("/v1/cms/sites/growing-cms/preview"),
        )
        .0;
        assert!(missing_html.contains("Route Not Found"));
        assert!(missing_html.contains("Return to Growing CMS Overview"));
    }
}
