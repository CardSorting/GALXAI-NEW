// [LAYER: UI]
//! SEO metadata, Schema.org JSON-LD, XML syndication (Sitemap, Atom, RSS),
//! robots.txt, and `llms.txt` discovery generators for `HEAV3NS-PRESS` sites.

use serde_json::json;

use crate::domain::cms::{find_cms_locale, supported_cms_locales, CmsAppRecord, CmsPageOverlay};
use crate::plumbing::escape_html;

fn is_hidden_page(page: &CmsPageOverlay) -> bool {
    page.nav_placement.as_deref().map(str::trim) == Some("hidden")
}

fn public_pages(app: &CmsAppRecord) -> Vec<&CmsPageOverlay> {
    app.pages.iter().filter(|p| !is_hidden_page(p)).collect()
}

fn canonical_base_url(app: &CmsAppRecord) -> String {
    if let Some(pub_rec) = &app.published {
        let trimmed = pub_rec.published_url.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        return format!("https://{}", pub_rec.domain.trim());
    }
    format!("https://{}.galx.ai", app.app_id)
}

fn safe_json_ld(value: &serde_json::Value) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "{}".to_string())
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

fn sanitize_llms_line(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if matches!(c, '\r' | '\n') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn render_seo_head_tags(
    app: &CmsAppRecord,
    focused_page: Option<&CmsPageOverlay>,
    site_title: &str,
    site_subtitle: &str,
    slug_label: &str,
    base_preview_href: Option<&str>,
) -> String {
    let base_url = canonical_base_url(app);
    let (title, description, og_type, page_url, robots) = match focused_page {
        Some(page) => {
            let desc = if page.summary.trim().is_empty() {
                site_subtitle
            } else {
                page.summary.as_str()
            };
            let url = format!("{base_url}/?page={}", page.slug);
            let robots_val = if is_hidden_page(page) {
                "noindex, nofollow"
            } else {
                "index, follow"
            };
            (
                format!("{} — {}", page.title, site_title),
                desc.to_string(),
                "article",
                url,
                robots_val,
            )
        }
        None => (
            site_title.to_string(),
            site_subtitle.to_string(),
            "website",
            format!("{base_url}/"),
            "index, follow",
        ),
    };

    let feed_prefix = if slug_label.is_empty() || base_preview_href.is_none() {
        String::new()
    } else {
        format!("/v1/cms/sites/{}", escape_html(slug_label))
    };

    let hreflang_links = if slug_label.is_empty() {
        String::new()
    } else {
        let sep = if focused_page.is_some() { "&" } else { "?" };
        supported_cms_locales()
            .iter()
            .map(|spec| {
                format!(
                    "<link rel=\"alternate\" hreflang=\"{}\" href=\"{}{sep}lang={}\"/>",
                    escape_html(spec.code),
                    escape_html(&page_url),
                    escape_html(spec.code),
                )
            })
            .collect::<String>()
    };

    let feed_links = if slug_label.is_empty() {
        String::new()
    } else {
        format!(
            "<link rel=\"alternate\" type=\"application/feed+json\" title=\"{} JSON Feed\" href=\"{feed_prefix}/feed.json\"/>\
<link rel=\"alternate\" type=\"application/atom+xml\" title=\"{} Atom Feed\" href=\"{feed_prefix}/atom.xml\"/>\
<link rel=\"alternate\" type=\"application/rss+xml\" title=\"{} RSS Feed\" href=\"{feed_prefix}/rss.xml\"/>\
<link rel=\"sitemap\" type=\"application/xml\" title=\"Sitemap\" href=\"{feed_prefix}/sitemap.xml\"/>",
            escape_html(site_title),
            escape_html(site_title),
            escape_html(site_title),
        )
    };

    let mut graph = vec![json!({
        "@type": "WebSite",
        "name": site_title,
        "description": site_subtitle,
        "url": format!("{base_url}/"),
    })];

    if let Some(page) = focused_page {
        if !is_hidden_page(page) {
            graph.push(json!({
                "@type": "WebPage",
                "name": page.title,
                "description": description,
                "url": page_url,
                "dateModified": page.updated_at.unwrap_or(app.updated_at).to_rfc3339(),
            }));
            graph.push(json!({
                "@type": "BreadcrumbList",
                "itemListElement": [
                    { "@type": "ListItem", "position": 1, "name": site_title, "item": format!("{base_url}/") },
                    { "@type": "ListItem", "position": 2, "name": page.title, "item": page_url }
                ]
            }));
        }
    }

    let ld_json = safe_json_ld(&json!({
        "@context": "https://schema.org",
        "@graph": graph,
    }));

    format!(
        "<meta name=\"description\" content=\"{}\"/>\
<meta name=\"robots\" content=\"{robots}\"/>\
<meta property=\"og:type\" content=\"{og_type}\"/>\
<meta property=\"og:site_name\" content=\"{}\"/>\
<meta property=\"og:title\" content=\"{}\"/>\
<meta property=\"og:description\" content=\"{}\"/>\
<meta property=\"og:url\" content=\"{}\"/>\
<meta name=\"twitter:card\" content=\"summary\"/>\
<meta name=\"twitter:title\" content=\"{}\"/>\
<meta name=\"twitter:description\" content=\"{}\"/>\
{feed_links}{hreflang_links}\
<script type=\"application/ld+json\">{ld_json}</script>",
        escape_html(&description),
        escape_html(site_title),
        escape_html(&title),
        escape_html(&description),
        escape_html(&page_url),
        escape_html(&title),
        escape_html(&description),
    )
}

pub fn render_sitemap_xml(app: &CmsAppRecord) -> String {
    let base_url = canonical_base_url(app);
    let site_mod = app.updated_at.to_rfc3339();
    let mut urls = format!(
        "  <url><loc>{}/</loc><lastmod>{site_mod}</lastmod><changefreq>weekly</changefreq><priority>1.0</priority></url>\n",
        escape_html(&base_url),
    );
    for (idx, page) in public_pages(app).into_iter().enumerate() {
        let lastmod = page.updated_at.unwrap_or(app.updated_at).to_rfc3339();
        let priority = if page.nav_placement.as_deref() == Some("footer") {
            "0.5"
        } else if idx == 0 {
            "0.9"
        } else {
            "0.8"
        };
        let loc = format!(
            "{}/?page={}",
            escape_html(&base_url),
            escape_html(&page.slug)
        );
        let alt_links: String = supported_cms_locales()
            .iter()
            .map(|spec| {
                let s = find_cms_locale(spec.code);
                format!(
                    "    <xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{loc}&amp;lang={}\"/>\n",
                    escape_html(s.code),
                    escape_html(s.code),
                )
            })
            .collect();
        urls.push_str(&format!(
            "  <url><loc>{loc}</loc><lastmod>{lastmod}</lastmod><changefreq>weekly</changefreq><priority>{priority}</priority>\n{alt_links}  </url>\n"
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n{urls}</urlset>\n"
    )
}

pub fn render_robots_txt(app: &CmsAppRecord, feed_prefix: Option<&str>) -> String {
    let base_url = canonical_base_url(app);
    let sitemap_url = match feed_prefix {
        Some(prefix) => format!("{base_url}{prefix}/sitemap.xml"),
        None => format!("{base_url}/sitemap.xml"),
    };
    let llms_url = match feed_prefix {
        Some(prefix) => format!("{base_url}{prefix}/llms.txt"),
        None => format!("{base_url}/llms.txt"),
    };
    format!("User-agent: *\nAllow: /\n\nSitemap: {sitemap_url}\n# LLMs Discovery: {llms_url}\n")
}

pub fn render_atom_xml(app: &CmsAppRecord, site_title: &str, site_subtitle: &str) -> String {
    let base_url = canonical_base_url(app);
    let updated = app.updated_at.to_rfc3339();
    let mut entries = String::new();
    for page in public_pages(app) {
        let link = format!(
            "{}/?page={}",
            escape_html(&base_url),
            escape_html(&page.slug)
        );
        let entry_updated = page.updated_at.unwrap_or(app.updated_at).to_rfc3339();
        entries.push_str(&format!(
            "  <entry>\n    <id>{link}</id>\n    <title>{}</title>\n    <link rel=\"alternate\" href=\"{link}\"/>\n    <updated>{entry_updated}</updated>\n    <summary>{}</summary>\n  </entry>\n",
            escape_html(&page.title),
            escape_html(&page.summary),
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\">\n  <id>{}/</id>\n  <title>{}</title>\n  <subtitle>{}</subtitle>\n  <updated>{updated}</updated>\n  <link rel=\"alternate\" href=\"{}/\"/>\n{entries}</feed>\n",
        escape_html(&base_url),
        escape_html(site_title),
        escape_html(site_subtitle),
        escape_html(&base_url),
    )
}

pub fn render_rss_xml(app: &CmsAppRecord, site_title: &str, site_subtitle: &str) -> String {
    let base_url = canonical_base_url(app);
    let mut items = String::new();
    for page in public_pages(app) {
        let link = format!(
            "{}/?page={}",
            escape_html(&base_url),
            escape_html(&page.slug)
        );
        let pub_date = page.updated_at.unwrap_or(app.updated_at).to_rfc2822();
        items.push_str(&format!(
            "    <item>\n      <title>{}</title>\n      <link>{link}</link>\n      <guid isPermaLink=\"true\">{link}</guid>\n      <pubDate>{pub_date}</pubDate>\n      <description>{}</description>\n    </item>\n",
            escape_html(&page.title),
            escape_html(&page.summary),
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\">\n  <channel>\n    <title>{}</title>\n    <link>{}/</link>\n    <description>{}</description>\n{items}  </channel>\n</rss>\n",
        escape_html(site_title),
        escape_html(&base_url),
        escape_html(site_subtitle),
    )
}

pub fn render_llms_txt(
    app: &CmsAppRecord,
    site_title: &str,
    site_subtitle: &str,
    feed_prefix: Option<&str>,
) -> String {
    let base_url = sanitize_llms_line(&canonical_base_url(app));
    let prefix = sanitize_llms_line(feed_prefix.unwrap_or(""));
    let clean_title = sanitize_llms_line(site_title);
    let clean_subtitle = sanitize_llms_line(site_subtitle);
    let mut out = format!("# {clean_title}\n\n> {clean_subtitle}\n\n## Pages\n");
    for page in public_pages(app) {
        let group = sanitize_llms_line(page.nav_group.as_deref().unwrap_or("General"));
        out.push_str(&format!(
            "- [{}]({}/?page={}) ({group}): {}\n",
            sanitize_llms_line(&page.title),
            base_url,
            sanitize_llms_line(&page.slug),
            sanitize_llms_line(&page.summary)
        ));
    }
    out.push_str(&format!(
        "\n## Feeds & Sitemaps\n- Sitemap: {base_url}{prefix}/sitemap.xml\n- Atom Feed: {base_url}{prefix}/atom.xml\n- RSS Feed: {base_url}{prefix}/rss.xml\n- JSON Feed: {base_url}{prefix}/feed.json\n"
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::cms::{
        CmsPublishRecord, CmsPublishTarget, CmsVisibility, PressRuntimeManifest,
    };
    use chrono::Utc;

    fn sample_app() -> CmsAppRecord {
        let now = Utc::now();
        CmsAppRecord {
            app_id: "cms_seo".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "SEO Launch".to_string(),
            description: "Discoverable CMS".to_string(),
            model: "gpt-4o".to_string(),
            pool_id: None,
            runtime_manifest: PressRuntimeManifest::for_site("SEO Launch"),
            files: vec![],
            pages: vec![
                CmsPageOverlay {
                    slug: "home".to_string(),
                    title: "Home".to_string(),
                    badge: "v1".to_string(),
                    summary: "Landing summary & <script>safe</script>".to_string(),
                    body: vec!["Body".to_string()],
                    sections: vec![],
                    nav_placement: Some("header".to_string()),
                    nav_group: Some("Product".to_string()),
                    translations: Default::default(),
                    version: 1,
                    sha256_hash: String::new(),
                    updated_at: Some(now),
                },
                CmsPageOverlay {
                    slug: "privacy".to_string(),
                    title: "Privacy Policy".to_string(),
                    badge: "Legal".to_string(),
                    summary: "How we protect data.".to_string(),
                    body: vec!["No tracking.".to_string()],
                    sections: vec![],
                    nav_placement: Some("footer".to_string()),
                    nav_group: Some("Legal".to_string()),
                    translations: Default::default(),
                    version: 1,
                    sha256_hash: String::new(),
                    updated_at: Some(now),
                },
                CmsPageOverlay {
                    slug: "internal-draft".to_string(),
                    title: "Internal Draft".to_string(),
                    badge: "Hidden".to_string(),
                    summary: "Should stay unlisted".to_string(),
                    body: vec!["Secret".to_string()],
                    sections: vec![],
                    nav_placement: Some("hidden".to_string()),
                    nav_group: None,
                    translations: Default::default(),
                    version: 1,
                    sha256_hash: String::new(),
                    updated_at: Some(now),
                },
            ],
            micro_revision: 1,
            theme_binding: None,
            published: Some(CmsPublishRecord {
                is_published: true,
                publish_target: CmsPublishTarget::Heav3nsPress,
                micro_engine: "HEAV3NS-MICRO".to_string(),
                micro_revision: 1,
                slug: "seo-launch".to_string(),
                domain: "seo-launch.galx.ai".to_string(),
                published_url: "https://seo-launch.galx.ai".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
                bundle_cas_hash: "xyz".to_string(),
                published_at: now,
            }),
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn seo_feeds_exclude_hidden_pages_and_escape_script_sequences() {
        let app = sample_app();
        let sitemap = render_sitemap_xml(&app);
        assert!(sitemap.contains("https://seo-launch.galx.ai/?page=privacy"));
        assert!(!sitemap.contains("internal-draft"));

        let atom = render_atom_xml(&app, "SEO Launch", "Discoverable CMS");
        assert!(atom.contains("<entry>"));
        assert!(!atom.contains("internal-draft"));

        let rss = render_rss_xml(&app, "SEO Launch", "Discoverable CMS");
        assert!(rss.contains("<rss version=\"2.0\">"));
        assert!(!rss.contains("internal-draft"));

        let llms = render_llms_txt(
            &app,
            "SEO Launch",
            "Discoverable CMS",
            Some("/v1/cms/sites/seo-launch"),
        );
        assert!(llms.contains("Privacy Policy"));
        assert!(!llms.contains("internal-draft"));

        let home_tags = render_seo_head_tags(
            &app,
            Some(&app.pages[0]),
            "SEO Launch",
            "Sub",
            "seo-launch",
            Some("/v1/cms/sites/seo-launch/preview"),
        );
        assert!(home_tags.contains("application/ld+json"));
        assert!(!home_tags.contains("</script>safe"));
        assert!(home_tags.contains("index, follow"));

        let hidden_tags = render_seo_head_tags(
            &app,
            Some(&app.pages[2]),
            "SEO Launch",
            "Sub",
            "seo-launch",
            Some("/v1/cms/sites/seo-launch/preview"),
        );
        assert!(hidden_tags.contains("noindex, nofollow"));
    }
}
