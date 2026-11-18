// [LAYER: DOMAIN]
//! Zero-maintenance CMS Link-in-Bio and visit analytics domain models (0% I/O).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::app::CmsAppRecord;
use crate::domain::cms::models::CmsPageOverlay;

/// Daily visit and outbound link click bucket (`YYYY-MM-DD`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyVisitBucket {
    pub date: String,
    pub visits: u64,
    pub clicks: u64,
}

/// Normalized Link-in-Bio account or action link extracted from a CMS page overlay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioLinkRef {
    pub id: String,
    pub platform: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    pub url: String,
}

/// Persistent zero-maintenance analytics record for a published CMS site.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmsSiteAnalytics {
    #[serde(default)]
    pub tenant_id: Option<String>,
    pub app_id: String,
    pub slug: String,
    pub total_visits: u64,
    pub unique_visitors: u64,
    pub bio_visits: u64,
    pub total_link_clicks: u64,
    #[serde(default)]
    pub page_views: HashMap<String, u64>,
    #[serde(default)]
    pub link_clicks: HashMap<String, u64>,
    #[serde(default)]
    pub daily_visits: Vec<DailyVisitBucket>,
    #[serde(default)]
    pub referrer_counts: HashMap<String, u64>,
    #[serde(default)]
    pub channel_counts: HashMap<String, u64>,
    #[serde(default)]
    pub visitor_hashes: Vec<String>,
    pub updated_at: DateTime<Utc>,
}

impl CmsSiteAnalytics {
    /// Creates an empty analytics record for a site.
    pub fn empty(app_id: &str, slug: &str) -> Self {
        Self {
            tenant_id: None,
            app_id: app_id.to_string(),
            slug: slug.to_string(),
            total_visits: 0,
            unique_visitors: 0,
            bio_visits: 0,
            total_link_clicks: 0,
            page_views: HashMap::new(),
            link_clicks: HashMap::new(),
            daily_visits: Vec::new(),
            referrer_counts: HashMap::new(),
            channel_counts: HashMap::new(),
            visitor_hashes: Vec::new(),
            updated_at: Utc::now(),
        }
    }
}

/// Strictly normalizes share channel attribution to `qr`, `nfc`, or `web`
/// to prevent unbounded map growth from arbitrary query strings.
pub fn normalize_share_channel(raw: Option<&str>) -> &'static str {
    match raw.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("qr") => "qr",
        Some("nfc") => "nfc",
        _ => "web",
    }
}

/// Allows only `https://`, `http://`, and `mailto:` URLs to prevent open redirects or XSS.
pub fn sanitize_external_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
    {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Extracts validated Link-in-Bio items from `links` sections across CMS pages.
pub fn extract_bio_links_from_pages(pages: &[CmsPageOverlay]) -> Vec<BioLinkRef> {
    let mut out = Vec::new();
    let mut seen_ids = Vec::new();

    for page in pages {
        for sec in &page.sections {
            let kind = sec.get("type").and_then(|v| v.as_str()).unwrap_or("");
            if kind != "links" {
                continue;
            }
            let Some(items) = sec.get("items").and_then(|v| v.as_array()) else {
                continue;
            };
            for (idx, item) in items.iter().enumerate() {
                let raw_url = item
                    .get("href")
                    .or_else(|| item.get("url"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let Some(url) = sanitize_external_url(raw_url) else {
                    continue;
                };
                let platform = item
                    .get("platform")
                    .and_then(|v| v.as_str())
                    .unwrap_or("website")
                    .trim()
                    .to_string();
                let label = item
                    .get("label")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&platform)
                    .to_string();
                let handle = item
                    .get("handle")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string);
                let raw_id = item
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| format!("{platform}-{}", idx + 1));
                let sanitized: String = raw_id
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                            c
                        } else {
                            '-'
                        }
                    })
                    .collect();
                let base_id = if sanitized.trim_matches('-').is_empty() {
                    format!("link-{}", idx + 1)
                } else {
                    sanitized
                };
                let mut id = base_id.clone();
                let mut suffix = 2usize;
                while seen_ids.contains(&id) {
                    id = format!("{base_id}-{suffix}");
                    suffix += 1;
                }
                seen_ids.push(id.clone());
                out.push(BioLinkRef {
                    id,
                    platform,
                    label,
                    handle,
                    url,
                });
            }
        }
    }

    out
}

/// Extracts `(display_name, handle, bio_summary)` for a site's Link-in-Bio header.
pub fn extract_bio_profile(app: &CmsAppRecord) -> (String, String, String) {
    let bio_page = app.pages.iter().find(|p| p.slug == "bio");
    for page in bio_page.into_iter().chain(app.pages.iter()) {
        for sec in &page.sections {
            if sec.get("type").and_then(|v| v.as_str()) == Some("links") {
                let heading = sec
                    .get("heading")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&page.title)
                    .to_string();
                let handle = sec
                    .get("handle")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| {
                        format!(
                            "@{}",
                            app.published
                                .as_ref()
                                .map_or(app.name.as_str(), |p| p.slug.as_str())
                        )
                    });
                let bio = sec
                    .get("bio")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&page.summary)
                    .to_string();
                return (heading, handle, bio);
            }
        }
    }

    let slug_handle = app
        .published
        .as_ref()
        .map_or_else(|| "creator".to_string(), |p| p.slug.clone());
    (
        app.name.clone(),
        format!("@{slug_handle}"),
        if app.description.trim().is_empty() {
            "Official links & updates".to_string()
        } else {
            app.description.clone()
        },
    )
}
