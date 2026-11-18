// [LAYER: DOMAIN]
//! Microsite Theme & Template System domain barrel (0% I/O).

pub mod binding;
pub mod catalog_a;
pub mod catalog_b;
pub mod catalog_c;
pub mod catalog_d;
pub mod catalog_e;
pub mod catalog_f;
pub mod catalog_g;
pub mod catalog_h;
pub mod commands;
pub mod community;
pub mod community_commands;
pub mod community_responses;
pub mod manifest;
pub mod marketplace;
pub mod marketplace_filter;
pub mod ml;
pub mod ml_recommend;
pub mod responses;
pub mod templates;
pub mod tokens;
pub mod validation;

pub use binding::{SiteThemeBinding, SiteThemeSnapshot, ThemeUserOverrides};
pub use commands::{ApplySiteThemeRequest, PreviewSiteThemeRequest, ThemeCatalogQuery};
pub use community::{ThemeCommunitySummary, ThemeReviewRecord, ThemeVoteKind};
pub use community_commands::{
    CreateThemeReviewRequest, SetThemeFavoriteRequest, SetThemeReactionRequest,
};
pub use community_responses::{
    ThemeCommunityDetail, ThemeFavoriteListResponse, ThemePaginationMeta,
};
pub use manifest::{
    ThemeManifest, ThemeMarketplaceMeta, ThemeSemVer, ENGINE_COMPAT_VERSION,
    THEME_SCHEMA_VERSION_CURRENT,
};
pub use marketplace::{
    build_marketplace_overview, theme_belongs_to_collection, ThemeFacetBucket,
    ThemeMarketplaceCollection, ThemeMarketplaceOverview,
};
pub use marketplace_filter::{
    filter_and_sort_marketplace_themes, filter_sort_and_paginate_themes, matches_marketplace_query,
    paginate_themes,
};
pub use ml::{
    cluster_themes_kmeans, cosine_similarity, extract_theme_features, ThemeBehaviorStats,
    ThemeFeatureVector, ThemeStyleCluster,
};
pub use ml_recommend::{
    empirical_bayes_conversion_rate, profile_site_content, recommend_themes, SiteContentProfile,
    ThemeRecommendation,
};
pub use responses::{
    RollbackSiteThemeRequest, SiteThemeStateResponse, ThemeCompatibilityStatus,
    ThemeRecommendationRequest,
};
pub use templates::{ThemeCategory, ThemeComponentSpec, ThemePageTemplate};
pub use tokens::{ThemeColorPalette, ThemeTypography, ThemeVisualTokens};
pub use validation::{
    migrate_theme_json, validate_css_token_value, validate_hex_color, validate_theme_id,
    validate_theme_manifest, validate_theme_overrides, wcag_contrast_ratio_milli,
    ALL_OVERRIDABLE_FIELDS,
};

/// Returns the complete curated builtin marketplace library of 32 visually distinct themes
/// spanning all 8 categories, 32 genres, and diverse professions.
pub fn builtin_theme_catalog() -> Vec<ThemeManifest> {
    let mut themes = catalog_a::builtin_themes_part_a();
    themes.extend(catalog_b::builtin_themes_part_b());
    themes.extend(catalog_c::builtin_themes_part_c());
    themes.extend(catalog_d::builtin_themes_part_d());
    themes.extend(catalog_e::builtin_themes_part_e());
    themes.extend(catalog_f::builtin_themes_part_f());
    themes.extend(catalog_g::builtin_themes_part_g());
    themes.extend(catalog_h::builtin_themes_part_h());
    for theme in &mut themes {
        if theme.marketplace.contrast_ratio_milli == 0 {
            theme.marketplace.contrast_ratio_milli =
                wcag_contrast_ratio_milli(&theme.palette.text, &theme.palette.bg).unwrap_or(7000);
        }
        catalog_a::enrich_builtin_theme_meta(theme);
    }
    themes
}

/// Resolves an effective `ThemeColorPalette`, `ThemeTypography`, and `ThemeVisualTokens`
/// by overlaying `overrides` cleanly atop `manifest`.
pub fn resolve_tokens_with_overrides(
    manifest: &ThemeManifest,
    overrides: &ThemeUserOverrides,
) -> (ThemeColorPalette, ThemeTypography, ThemeVisualTokens) {
    let mut pal = manifest.palette.clone();
    let mut typ = manifest.typography.clone();
    let mut vis = manifest.visual.clone();

    if let Some(ref v) = overrides.bg {
        pal.bg = v.clone();
    }
    if let Some(ref v) = overrides.surface {
        pal.surface = v.clone();
    }
    if let Some(ref v) = overrides.text {
        pal.text = v.clone();
        pal.hero_title_start = v.clone();
    }
    if let Some(ref v) = overrides.muted {
        pal.muted = v.clone();
        pal.hero_title_end = v.clone();
    }
    if let Some(ref v) = overrides.accent {
        pal.accent = v.clone();
    }
    if let Some(ref v) = overrides.accent_secondary {
        pal.accent_secondary = v.clone();
    }
    if let Some(ref v) = overrides.accent_solid {
        pal.accent_solid = v.clone();
    }
    if let Some(ref v) = overrides.surface_mode {
        pal.surface_mode = v.clone();
        match v.as_str() {
            "paper" if overrides.bg.is_none() => {
                pal.bg = "#fbf9f5".to_string();
                pal.surface = "#ffffff".to_string();
                pal.surface_2 = "rgba(251,249,245,0.92)".to_string();
                pal.border = "rgba(120,113,108,0.18)".to_string();
                pal.text = "#1c1917".to_string();
                pal.muted = "#57534e".to_string();
                pal.hero_title_start = "#1c1917".to_string();
                pal.hero_title_end = "#44403c".to_string();
            }
            "light" if overrides.bg.is_none() => {
                pal.bg = "#f8fafc".to_string();
                pal.surface = "#ffffff".to_string();
                pal.surface_2 = "rgba(241,245,249,0.9)".to_string();
                pal.border = "rgba(15,23,42,0.12)".to_string();
                pal.text = "#0f172a".to_string();
                pal.muted = "#475569".to_string();
                pal.hero_title_start = "#0f172a".to_string();
                pal.hero_title_end = "#334155".to_string();
            }
            "dark" if overrides.bg.is_none() => {
                pal.bg = "#080c14".to_string();
                pal.surface = "#101726".to_string();
                pal.surface_2 = "rgba(15,23,42,0.78)".to_string();
                pal.border = "rgba(148,163,184,0.18)".to_string();
                pal.text = "#f1f5f9".to_string();
                pal.muted = "#94a3b8".to_string();
                pal.hero_title_start = "#ffffff".to_string();
                pal.hero_title_end = "#cbd5e1".to_string();
            }
            _ => {}
        }
    }
    if let Some(ref v) = overrides.accent_key {
        pal.accent_key = v.clone();
        if overrides.accent.is_none() {
            let (a1, a2, asol) = match v.as_str() {
                "emerald" => ("#10b981", "#059669", "#047857"),
                "rose" => ("#f43f5e", "#e11d48", "#be123c"),
                "amber" => ("#f59e0b", "#d97706", "#b45309"),
                "violet" => ("#a78bfa", "#7c3aed", "#6d28d9"),
                _ => ("#38bdf8", "#818cf8", "#4f46e5"),
            };
            pal.accent = a1.to_string();
            pal.accent_secondary = a2.to_string();
            pal.accent_solid = asol.to_string();
        }
    }
    if let Some(ref v) = overrides.font_preset {
        typ.font_preset = v.clone();
        match v.as_str() {
            "serif" => {
                typ.heading_font = "Georgia, Cambria, \"Times New Roman\", serif".to_string();
                typ.body_font = "Georgia, Cambria, \"Times New Roman\", serif".to_string();
            }
            "mono" => {
                typ.heading_font =
                    "ui-monospace, SFMono-Regular, Menlo, Monaco, monospace".to_string();
                typ.body_font =
                    "ui-monospace, SFMono-Regular, Menlo, Monaco, monospace".to_string();
            }
            _ => {
                typ.heading_font =
                    "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif"
                        .to_string();
                typ.body_font =
                    "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif"
                        .to_string();
            }
        }
    }
    if let Some(ref v) = overrides.layout_mode {
        vis.layout_mode = v.clone();
    }
    if let Some(ref v) = overrides.header_style {
        vis.header_style = v.clone();
    }
    if let Some(ref v) = overrides.footer_style {
        vis.footer_style = v.clone();
    }
    if let Some(ref v) = overrides.density {
        vis.density = v.clone();
    }
    if let Some(ref v) = overrides.radius_preset {
        vis.radius_preset = v.clone();
        match v.as_str() {
            "sharp" => {
                vis.radius_card_px = 4;
                vis.radius_hero_px = 6;
                vis.radius_button_px = 4;
            }
            "pill" => {
                vis.radius_card_px = 22;
                vis.radius_hero_px = 26;
                vis.radius_button_px = 999;
            }
            _ => {
                vis.radius_card_px = 14;
                vis.radius_hero_px = 18;
                vis.radius_button_px = 10;
            }
        }
    }
    (pal, typ, vis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet};

    #[test]
    fn all_thirty_two_builtin_themes_pass_validation_and_wcag_aa() {
        let catalog = builtin_theme_catalog();
        assert_eq!(catalog.len(), 32);
        let mut categories = HashSet::new();
        let mut layouts = HashSet::new();
        let mut genres = HashSet::new();
        for theme in &catalog {
            validate_theme_manifest(theme).unwrap_or_else(|e| {
                panic!(
                    "builtin theme '{}' failed validation: {e:?}",
                    theme.theme_id
                )
            });
            categories.insert(theme.category);
            layouts.insert(theme.visual.layout_mode.clone());
            genres.insert(theme.marketplace.genre.clone());
            assert!(
                !theme.marketplace.professions.is_empty(),
                "{} missing professions",
                theme.theme_id
            );
            assert!(
                !theme.marketplace.featured_highlights.is_empty(),
                "{} missing featured_highlights",
                theme.theme_id
            );
            assert!(
                !theme.marketplace.ideal_team_size.is_empty(),
                "{} missing ideal_team_size",
                theme.theme_id
            );
            let contrast =
                wcag_contrast_ratio_milli(&theme.palette.text, &theme.palette.bg).unwrap_or(0);
            assert!(contrast >= 4500, "{} contrast {contrast}", theme.theme_id);
        }
        assert_eq!(categories.len(), 8);
        assert_eq!(genres.len(), 32);
        assert!(layouts.len() >= 8);

        let overview = build_marketplace_overview(&catalog);
        assert_eq!(overview.total_themes, 32);
        assert_eq!(overview.collections.len(), 10);
        assert!(overview.collections.iter().all(|c| !c.theme_ids.is_empty()));
        assert!(!overview.profession_facets.is_empty());

        let hospitality = filter_and_sort_marketplace_themes(
            catalog.clone(),
            &ThemeCatalogQuery {
                genre: Some("restaurant_hospitality".to_string()),
                ..Default::default()
            },
            &BTreeMap::new(),
        );
        assert_eq!(hospitality.len(), 1);
        assert_eq!(hospitality[0].theme_id, "bistro-vermeil");

        let (page2, meta2) = filter_sort_and_paginate_themes(
            catalog.clone(),
            &ThemeCatalogQuery {
                page: Some(2),
                per_page: Some(10),
                ..Default::default()
            },
            &BTreeMap::new(),
            &BTreeMap::new(),
            None,
            true,
        );
        assert_eq!(page2.len(), 10);
        assert_eq!(meta2.total_items, 32);
        assert_eq!(meta2.total_pages, 4);
        assert!(meta2.has_prev);
        assert!(meta2.has_next);

        let mut fav_set = HashSet::new();
        fav_set.insert("scriptum-resume".to_string());
        fav_set.insert("kinto-ceramics".to_string());
        let (favs, fav_meta) = filter_sort_and_paginate_themes(
            catalog,
            &ThemeCatalogQuery {
                favorites_only: Some(true),
                ..Default::default()
            },
            &BTreeMap::new(),
            &BTreeMap::new(),
            Some(&fav_set),
            false,
        );
        assert_eq!(fav_meta.total_items, 2);
        assert_eq!(favs.len(), 2);
    }

    #[test]
    fn migration_handles_v0_and_rejects_future_schema() {
        let v0 = serde_json::json!({
            "theme_id": "legacy-studio",
            "siteTitle": "Legacy Studio",
            "surface": "paper",
            "accentClass": "emerald",
            "font": "serif",
            "layout": "editorial"
        });
        let (migrated, status) = migrate_theme_json(v0).expect("v0 should auto-migrate");
        assert_eq!(status, ThemeCompatibilityStatus::AutoMigrated);
        assert_eq!(migrated.schema_version, THEME_SCHEMA_VERSION_CURRENT);
        assert_eq!(migrated.palette.surface_mode, "paper");

        let future = serde_json::json!({ "schema_version": 99, "theme_id": "future" });
        assert!(migrate_theme_json(future).is_err());
    }

    #[test]
    fn ml_clustering_and_empirical_bayes_ranking_behave_deterministically() {
        let catalog = builtin_theme_catalog();
        let (clusters, silhouette) = cluster_themes_kmeans(&catalog, 3);
        assert!(!clusters.is_empty());
        assert!(
            silhouette > 0.10,
            "expected meaningful positive silhouette separation, got {silhouette}"
        );

        let mut stats = BTreeMap::new();
        stats.insert(
            "mercantile-vitrine".to_string(),
            ThemeBehaviorStats {
                previews: 10,
                applies: 9,
                rollbacks: 0,
            },
        );
        let req = ThemeRecommendationRequest {
            preferred_category: Some("independent_storefront".to_string()),
            similar_to_theme_id: None,
            ..Default::default()
        };
        let recs = recommend_themes(&catalog, &req, None, &stats);
        assert_eq!(recs[0].theme_id, "mercantile-vitrine");

        let sim_req = ThemeRecommendationRequest {
            similar_to_theme_id: Some("atelier-folio".to_string()),
            limit: Some(3),
            ..Default::default()
        };
        let sim_recs = recommend_themes(&catalog, &sim_req, None, &BTreeMap::new());
        assert_eq!(sim_recs.len(), 3);
        assert_ne!(sim_recs[0].theme_id, "atelier-folio");
    }
}
