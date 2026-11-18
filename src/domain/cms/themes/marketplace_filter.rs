// [LAYER: DOMAIN]
//! Multi-facet filtering, community-aware sorting, and pagination primitives for the
//! microsite theme marketplace (0% I/O).

use std::collections::{BTreeMap, HashSet};

use crate::domain::cms::themes::commands::ThemeCatalogQuery;
use crate::domain::cms::themes::community::ThemeCommunitySummary;
use crate::domain::cms::themes::community_responses::ThemePaginationMeta;
use crate::domain::cms::themes::manifest::{ThemeManifest, ThemeSemVer};
use crate::domain::cms::themes::marketplace::{
    collection_defs, effective_contrast, theme_belongs_to_collection,
};
use crate::domain::cms::themes::ml::ThemeBehaviorStats;
use crate::domain::cms::themes::ml_recommend::empirical_bayes_conversion_rate;
use crate::domain::cms::themes::templates::ThemeCategory;

/// Checks whether a single `ThemeManifest` satisfies all requested marketplace query filters.
pub fn matches_marketplace_query(theme: &ThemeManifest, query: &ThemeCatalogQuery) -> bool {
    if let Some(ref cat_raw) = query.category {
        let trimmed = cat_raw.trim();
        if !trimmed.is_empty() && trimmed != "all" {
            match ThemeCategory::parse(trimmed) {
                Ok(cat) if theme.category == cat => {}
                _ => return false,
            }
        }
    }
    if let Some(ref surf) = query.surface {
        let s = surf.trim();
        if !s.is_empty() && s != "all" && !theme.palette.surface_mode.eq_ignore_ascii_case(s) {
            return false;
        }
    }
    if let Some(ref lay) = query.layout {
        let l = lay.trim();
        if !l.is_empty() && l != "all" && !theme.visual.layout_mode.eq_ignore_ascii_case(l) {
            return false;
        }
    }
    if let Some(ref font) = query.font {
        let f = font.trim();
        if !f.is_empty() && f != "all" && !theme.typography.font_preset.eq_ignore_ascii_case(f) {
            return false;
        }
    }
    if let Some(ref style) = query.style {
        let needle = style.trim().to_ascii_lowercase();
        if !needle.is_empty()
            && !theme
                .style_traits
                .iter()
                .any(|t| t.to_ascii_lowercase().contains(&needle))
            && !theme
                .tags
                .iter()
                .any(|t| t.to_ascii_lowercase().contains(&needle))
        {
            return false;
        }
    }
    if let Some(ref genre) = query.genre {
        let needle = genre.trim().to_ascii_lowercase();
        if !needle.is_empty() && needle != "all" {
            let genre_match = theme.marketplace.genre.to_ascii_lowercase() == needle
                || theme
                    .marketplace
                    .genre
                    .to_ascii_lowercase()
                    .contains(&needle)
                || theme.tags.iter().any(|t| t.to_ascii_lowercase() == needle);
            if !genre_match {
                return false;
            }
        }
    }
    if let Some(ref prof) = query.profession {
        let needle = prof.trim().to_ascii_lowercase();
        if !needle.is_empty() && needle != "all" {
            let prof_match = theme
                .marketplace
                .professions
                .iter()
                .any(|p| p.to_ascii_lowercase().contains(&needle))
                || theme
                    .marketplace
                    .industry_verticals
                    .iter()
                    .any(|v| v.to_ascii_lowercase().contains(&needle))
                || theme
                    .marketplace
                    .use_cases
                    .iter()
                    .any(|u| u.to_ascii_lowercase().contains(&needle))
                || theme
                    .tags
                    .iter()
                    .any(|t| t.to_ascii_lowercase().contains(&needle));
            if !prof_match {
                return false;
            }
        }
    }
    if let Some(ref col) = query.collection {
        let needle = col.trim().to_ascii_lowercase();
        if !needle.is_empty() && needle != "all" {
            let matching_badge = collection_defs()
                .into_iter()
                .find(|(id, _, _, _, _)| id.eq_ignore_ascii_case(&needle))
                .map(|(_, _, _, _, badge)| badge);
            if !theme_belongs_to_collection(theme, &needle, matching_badge) {
                return false;
            }
        }
    }
    if let Some(ref comp_kind) = query.component {
        let needle = comp_kind.trim().to_ascii_lowercase();
        if !needle.is_empty() && needle != "all" {
            let has_comp = theme.components.iter().any(|c| {
                c.kind.to_ascii_lowercase() == needle
                    || c.component_id.to_ascii_lowercase().contains(&needle)
            }) || theme.templates.iter().any(|t| {
                t.sections.iter().any(|sec| {
                    sec.get("type")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| s.to_ascii_lowercase() == needle)
                })
            });
            if !has_comp {
                return false;
            }
        }
    }
    if let Some(ref q) = query.q {
        let needle = q.trim().to_ascii_lowercase();
        if !needle.is_empty() {
            let tpl_text: String = theme
                .templates
                .iter()
                .map(|t| format!("{} {} {}", t.slug, t.title, t.summary))
                .collect::<Vec<_>>()
                .join(" ");
            let hay = format!(
                "{} {} {} {} {} {} {} {} {} {} {}",
                theme.theme_id,
                theme.name,
                theme.tagline,
                theme.description,
                theme.category.display_name(),
                theme.tags.join(" "),
                theme.style_traits.join(" "),
                theme.marketplace.genre,
                theme.marketplace.professions.join(" "),
                theme.marketplace.industry_verticals.join(" "),
                tpl_text,
            )
            .to_ascii_lowercase();
            if !hay.contains(&needle) {
                return false;
            }
        }
    }
    true
}

/// Filters `themes` by all marketplace facets and applies deterministic sorting.
pub fn filter_and_sort_marketplace_themes(
    themes: Vec<ThemeManifest>,
    query: &ThemeCatalogQuery,
    stats_map: &BTreeMap<String, ThemeBehaviorStats>,
) -> Vec<ThemeManifest> {
    let empty_community = BTreeMap::new();
    let (items, _) =
        filter_sort_and_paginate_themes(themes, query, stats_map, &empty_community, None, false);
    items
}

/// Paginates `items` using deterministic 1-indexed page numbers.
/// When `default_paginate` is `false` and neither `page` nor `per_page` is supplied, all items are returned on page 1.
pub fn paginate_themes(
    items: Vec<ThemeManifest>,
    page: Option<usize>,
    per_page: Option<usize>,
    default_paginate: bool,
) -> (Vec<ThemeManifest>, ThemePaginationMeta) {
    let total_items = items.len();
    let use_paging = page.is_some() || per_page.is_some() || default_paginate;
    let resolved_per_page = if use_paging {
        per_page.unwrap_or(12).clamp(1, 64)
    } else {
        total_items.max(1)
    };
    let total_pages = if total_items == 0 {
        1
    } else {
        total_items.div_ceil(resolved_per_page)
    };
    let resolved_page = page.unwrap_or(1).max(1).min(total_pages);
    let start = (resolved_page - 1) * resolved_per_page;
    let slice = if start >= total_items {
        Vec::new()
    } else {
        items
            .into_iter()
            .skip(start)
            .take(resolved_per_page)
            .collect()
    };
    let meta = ThemePaginationMeta {
        page: resolved_page,
        per_page: resolved_per_page,
        total_items,
        total_pages,
        has_next: resolved_page < total_pages,
        has_prev: resolved_page > 1,
    };
    (slice, meta)
}

/// Filters by all marketplace facets + `favorites_only`, sorts including community ratings/likes,
/// and returns paginated themes alongside pagination metadata.
pub fn filter_sort_and_paginate_themes(
    themes: Vec<ThemeManifest>,
    query: &ThemeCatalogQuery,
    stats_map: &BTreeMap<String, ThemeBehaviorStats>,
    community_map: &BTreeMap<String, ThemeCommunitySummary>,
    favorite_ids: Option<&HashSet<String>>,
    default_paginate: bool,
) -> (Vec<ThemeManifest>, ThemePaginationMeta) {
    let mut filtered: Vec<ThemeManifest> = themes
        .into_iter()
        .filter(|t| {
            if query.favorites_only == Some(true) {
                let is_fav = favorite_ids
                    .map(|set| set.contains(&t.theme_id))
                    .unwrap_or(false);
                if !is_fav {
                    return false;
                }
            }
            matches_marketplace_query(t, query)
        })
        .collect();

    let sort_key = query
        .sort
        .as_deref()
        .map(str::trim)
        .unwrap_or("featured")
        .to_ascii_lowercase();

    match sort_key.as_str() {
        "top_rated" => {
            filtered.sort_by(|a, b| {
                let ca = community_map.get(&a.theme_id);
                let cb = community_map.get(&b.theme_id);
                let ra = ca.map(|s| s.avg_rating_milli).unwrap_or(0);
                let rb = cb.map(|s| s.avg_rating_milli).unwrap_or(0);
                let rca = ca.map(|s| s.review_count).unwrap_or(0);
                let rcb = cb.map(|s| s.review_count).unwrap_or(0);
                let la = ca.map(|s| s.likes).unwrap_or(0);
                let lb = cb.map(|s| s.likes).unwrap_or(0);
                rb.cmp(&ra)
                    .then_with(|| rcb.cmp(&rca))
                    .then_with(|| lb.cmp(&la))
                    .then_with(|| effective_contrast(b).cmp(&effective_contrast(a)))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        "most_liked" => {
            filtered.sort_by(|a, b| {
                let ca = community_map.get(&a.theme_id);
                let cb = community_map.get(&b.theme_id);
                let net_a = ca.map(|s| s.likes as i64 - s.dislikes as i64).unwrap_or(0);
                let net_b = cb.map(|s| s.likes as i64 - s.dislikes as i64).unwrap_or(0);
                let fa = ca.map(|s| s.favorites_count).unwrap_or(0);
                let fb = cb.map(|s| s.favorites_count).unwrap_or(0);
                net_b
                    .cmp(&net_a)
                    .then_with(|| fb.cmp(&fa))
                    .then_with(|| effective_contrast(b).cmp(&effective_contrast(a)))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        "popular" => {
            filtered.sort_by(|a, b| {
                let sa = stats_map.get(&a.theme_id).copied().unwrap_or_default();
                let sb = stats_map.get(&b.theme_id).copied().unwrap_or_default();
                let r_a = (empirical_bayes_conversion_rate(sa) * 1000.0).round() as u32;
                let r_b = (empirical_bayes_conversion_rate(sb) * 1000.0).round() as u32;
                sb.applies
                    .cmp(&sa.applies)
                    .then_with(|| r_b.cmp(&r_a))
                    .then_with(|| effective_contrast(b).cmp(&effective_contrast(a)))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        "contrast_desc" => {
            filtered.sort_by(|a, b| {
                effective_contrast(b)
                    .cmp(&effective_contrast(a))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        "templates_desc" => {
            filtered.sort_by(|a, b| {
                b.templates
                    .len()
                    .cmp(&a.templates.len())
                    .then_with(|| effective_contrast(b).cmp(&effective_contrast(a)))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        "name_asc" => {
            filtered.sort_by(|a, b| a.name.cmp(&b.name));
        }
        "newest" => {
            filtered.sort_by(|a, b| {
                let va = ThemeSemVer::parse(&a.version).ok();
                let vb = ThemeSemVer::parse(&b.version).ok();
                b.updated_at
                    .cmp(&a.updated_at)
                    .then_with(|| vb.cmp(&va))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        _ => {
            // Featured order puts staff_picks first, custom tenant themes prominently, then contrast.
            filtered.sort_by(|a, b| {
                let fa = a
                    .marketplace
                    .collection_badges
                    .iter()
                    .any(|c| c == "staff_picks");
                let fb = b
                    .marketplace
                    .collection_badges
                    .iter()
                    .any(|c| c == "staff_picks");
                fb.cmp(&fa)
                    .then_with(|| a.category.cmp(&b.category))
                    .then_with(|| effective_contrast(b).cmp(&effective_contrast(a)))
                    .then_with(|| a.theme_id.cmp(&b.theme_id))
            });
        }
    }

    paginate_themes(filtered, query.page, query.per_page, default_paginate)
}
