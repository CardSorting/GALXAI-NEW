// [LAYER: DOMAIN]
//! Theme marketplace collections and faceted discovery buckets (0% I/O).

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::domain::cms::themes::manifest::ThemeManifest;
use crate::domain::cms::themes::templates::ThemeCategory;
use crate::domain::cms::themes::validation::wcag_contrast_ratio_milli;

/// Curated marketplace shelf grouping related themes across genres and business verticals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeMarketplaceCollection {
    pub collection_id: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub badge: String,
    pub theme_ids: Vec<String>,
}

/// Aggregated facet option with live theme count for marketplace sidebar & filter chips.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeFacetBucket {
    pub key: String,
    pub label: String,
    pub count: usize,
}

/// Complete marketplace directory metadata (collections, featured IDs, and live facet counts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeMarketplaceOverview {
    pub total_themes: usize,
    pub featured_theme_ids: Vec<String>,
    pub collections: Vec<ThemeMarketplaceCollection>,
    pub category_facets: Vec<ThemeFacetBucket>,
    pub genre_facets: Vec<ThemeFacetBucket>,
    pub profession_facets: Vec<ThemeFacetBucket>,
    pub surface_facets: Vec<ThemeFacetBucket>,
    pub layout_facets: Vec<ThemeFacetBucket>,
    pub component_facets: Vec<ThemeFacetBucket>,
}

fn humanize_slug(raw: &str) -> String {
    raw.split(['_', '-'])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn collection_defs() -> Vec<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
)> {
    vec![
        (
            "staff_picks",
            "Staff Picks & Flagship Systems",
            "Editorially vetted, highest-contrast starting points across core genres",
            "Signature visual architectures balancing distinctive typography, responsive grids, and accessibility.",
            "Staff Pick",
        ),
        (
            "commerce_and_saas",
            "High-Conversion Storefronts & SaaS",
            "Pricing tiers, product lookbooks, and fintech launchpads",
            "Built for digital products, developer tools, luxury goods, and independent D2C storefronts.",
            "Conversion",
        ),
        (
            "editorial_and_newsletters",
            "Editorial, Newsletters & Long-Form Press",
            "Print-inspired typography tuned for deep reading and archives",
            "Distinguished serif hierarchies, magazine issues, cultural zines, and newsletter hubs.",
            "Editorial",
        ),
        (
            "hospitality_clinics_firms",
            "Hospitality, Wellness, Legal & Advisory",
            "Trust-first templates for local establishments, firms, and practices",
            "Service menus, reservations, practice credentials, capital portfolios, and real estate showcases.",
            "Pro & Local",
        ),
        (
            "portfolios_creators_studios",
            "Portfolios, Creators, Architecture & Film",
            "Expressive showcases for studios, academics, filmmakers, and artists",
            "Asymmetric splits, exhibitions, monographs, reels, and creator bio channels.",
            "Showcase",
        ),
        (
            "docs_events_academies",
            "Developer Docs, Conferences & Academies",
            "Structured knowledge bases, schedules, speakers, and cohorts",
            "Outline navigation, API quickstarts, summit agendas, civic collectives, and curricula.",
            "Structured",
        ),
        (
            "minimalist_paper_craft",
            "Minimalist Paper & Archival Craft",
            "Warm stationery surfaces, crisp hairline rules, and tactile print craft",
            "Calm warm-paper canvases engineered for long-form essays, resumes, monographs, and ceramics.",
            "Archival",
        ),
        (
            "dark_mode_flagships",
            "Dark-Mode Flagship Canvases",
            "OLED-ready obsidian surfaces paired with crisp luminous accents",
            "High-contrast dark visual systems engineered for tech launches, audio hardware, film, and studios.",
            "Dark Mode",
        ),
        (
            "community_civic_impact",
            "Civic, Academic & Nonprofit Impact",
            "Accessible public-interest layouts for foundations, guilds, and scholarly labs",
            "Inclusive structured templates with open research indexes, grant cycles, and community calendars.",
            "Civic & Edu",
        ),
        (
            "highest_wcag_contrast",
            "Highest WCAG Contrast (AAA / 10:1+)",
            "Ultra-legible typography exceeding AAA 10:1 foreground-to-background clarity",
            "Vetted ultra-high-contrast color systems prioritizing eye comfort across clinical, editorial, and docs sites.",
            "10:1+ AAA",
        ),
    ]
}

/// Evaluates whether `theme` belongs to a curated marketplace collection (by explicit badge or dynamic traits).
pub fn theme_belongs_to_collection(
    theme: &ThemeManifest,
    collection_id: &str,
    badge: Option<&str>,
) -> bool {
    if theme.marketplace.collection_badges.iter().any(|c| {
        c.eq_ignore_ascii_case(collection_id) || badge.is_some_and(|b| c.eq_ignore_ascii_case(b))
    }) {
        return true;
    }
    match collection_id.to_ascii_lowercase().as_str() {
        "minimalist_paper_craft" => {
            theme.palette.surface_mode.eq_ignore_ascii_case("paper")
                || theme
                    .style_traits
                    .iter()
                    .any(|t| matches!(t.as_str(), "paper" | "minimal" | "archival"))
        }
        "dark_mode_flagships" => theme.palette.surface_mode.eq_ignore_ascii_case("dark"),
        "community_civic_impact" => {
            theme.category == ThemeCategory::CommunityOrg
                || matches!(
                    theme.marketplace.genre.as_str(),
                    "academic_cv"
                        | "cohort_academy"
                        | "civic_collective"
                        | "nonprofit_philanthropy"
                )
        }
        "highest_wcag_contrast" => effective_contrast(theme) >= 10000,
        _ => false,
    }
}

/// Computes curated marketplace collections and facet distributions across `themes`.
pub fn build_marketplace_overview(themes: &[ThemeManifest]) -> ThemeMarketplaceOverview {
    let mut collections = Vec::new();
    for (id, title, subtitle, description, badge) in collection_defs() {
        let mut matched_ids = Vec::new();
        for theme in themes {
            if theme_belongs_to_collection(theme, id, Some(badge)) {
                matched_ids.push(theme.theme_id.clone());
            }
        }
        collections.push(ThemeMarketplaceCollection {
            collection_id: id.to_string(),
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            description: description.to_string(),
            badge: badge.to_string(),
            theme_ids: matched_ids,
        });
    }

    let featured_theme_ids: Vec<String> = themes
        .iter()
        .filter(|t| {
            t.marketplace
                .collection_badges
                .iter()
                .any(|c| c == "staff_picks" || c == "Staff Pick")
        })
        .take(6)
        .map(|t| t.theme_id.clone())
        .collect();

    let mut cat_counts: BTreeMap<ThemeCategory, usize> = BTreeMap::new();
    let mut genre_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut prof_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut surf_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut layout_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut comp_counts: BTreeMap<String, usize> = BTreeMap::new();

    for theme in themes {
        *cat_counts.entry(theme.category).or_default() += 1;
        let genre = theme.marketplace.genre.trim();
        if !genre.is_empty() {
            *genre_counts.entry(genre.to_string()).or_default() += 1;
        }
        for prof in &theme.marketplace.professions {
            let trimmed = prof.trim();
            if !trimmed.is_empty() {
                *prof_counts.entry(trimmed.to_string()).or_default() += 1;
            }
        }
        *surf_counts
            .entry(theme.palette.surface_mode.clone())
            .or_default() += 1;
        *layout_counts
            .entry(theme.visual.layout_mode.clone())
            .or_default() += 1;
        let seen_kinds: HashSet<&str> = theme.components.iter().map(|c| c.kind.as_str()).collect();
        for kind in seen_kinds {
            *comp_counts.entry(kind.to_string()).or_default() += 1;
        }
    }

    let category_facets = cat_counts
        .into_iter()
        .map(|(cat, count)| ThemeFacetBucket {
            key: cat.as_str().to_string(),
            label: cat.display_name().to_string(),
            count,
        })
        .collect();

    let genre_facets = genre_counts
        .into_iter()
        .map(|(key, count)| ThemeFacetBucket {
            label: humanize_slug(&key),
            key,
            count,
        })
        .collect();

    let mut profession_facets: Vec<ThemeFacetBucket> = prof_counts
        .into_iter()
        .map(|(label, count)| ThemeFacetBucket {
            key: label.clone(),
            label,
            count,
        })
        .collect();
    profession_facets.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));

    let surface_facets = surf_counts
        .into_iter()
        .map(|(key, count)| ThemeFacetBucket {
            label: humanize_slug(&key),
            key,
            count,
        })
        .collect();

    let layout_facets = layout_counts
        .into_iter()
        .map(|(key, count)| ThemeFacetBucket {
            label: humanize_slug(&key),
            key,
            count,
        })
        .collect();

    let mut component_facets: Vec<ThemeFacetBucket> = comp_counts
        .into_iter()
        .map(|(key, count)| ThemeFacetBucket {
            label: humanize_slug(&key),
            key,
            count,
        })
        .collect();
    component_facets.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));

    ThemeMarketplaceOverview {
        total_themes: themes.len(),
        featured_theme_ids,
        collections,
        category_facets,
        genre_facets,
        profession_facets,
        surface_facets,
        layout_facets,
        component_facets,
    }
}

pub(super) fn effective_contrast(theme: &ThemeManifest) -> u32 {
    if theme.marketplace.contrast_ratio_milli > 0 {
        theme.marketplace.contrast_ratio_milli
    } else {
        wcag_contrast_ratio_milli(&theme.palette.text, &theme.palette.bg).unwrap_or(4500)
    }
}
