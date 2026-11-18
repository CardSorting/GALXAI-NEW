// [LAYER: CORE]
//! Core application orchestration for paginated theme marketplace browsing,
//! community reactions (like/dislike/favorites), reviews, comments, and similar theme discovery.

use std::collections::{BTreeMap, HashSet};

use crate::domain::{
    filter_sort_and_paginate_themes, recommend_themes, validate_theme_id, CreateThemeReviewRequest,
    FabricError, ThemeCatalogQuery, ThemeCommunityDetail, ThemeCommunitySummary,
    ThemeFavoriteListResponse, ThemeManifest, ThemePaginationMeta, ThemeRecommendationRequest,
    ThemeReviewRecord, ThemeVoteKind,
};
use crate::execution::HeavensFabric;

impl HeavensFabric {
    /// Lists visible themes with full multi-facet filtering, community sorting, and server pagination.
    pub fn list_cms_themes_paginated(
        &self,
        viewer_tenant_id: Option<&str>,
        query: &ThemeCatalogQuery,
    ) -> (
        Vec<ThemeManifest>,
        ThemePaginationMeta,
        BTreeMap<String, ThemeCommunitySummary>,
    ) {
        let all_visible = self
            .cms_themes
            .list_themes(viewer_tenant_id, &ThemeCatalogQuery::default());
        let stats_map = self.cms_themes.get_behavior_stats(viewer_tenant_id);
        let community_map = self.cms_themes.get_community_summaries(viewer_tenant_id);

        let fav_set: Option<HashSet<String>> = viewer_tenant_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|tid| self.cms_themes.list_favorite_theme_ids(tid).ok())
            .map(|ids| ids.into_iter().collect());

        let (themes, pagination) = filter_sort_and_paginate_themes(
            all_visible,
            query,
            &stats_map,
            &community_map,
            fav_set.as_ref(),
            false,
        );
        (themes, pagination, community_map)
    }

    pub fn set_cms_theme_vote(
        &self,
        tenant_id: &str,
        theme_id: &str,
        vote: ThemeVoteKind,
    ) -> Result<ThemeCommunitySummary, FabricError> {
        validate_theme_id(theme_id)?;
        self.cms_themes.set_theme_vote(tenant_id, theme_id, vote)
    }

    pub fn set_cms_theme_favorite(
        &self,
        tenant_id: &str,
        theme_id: &str,
        favorited: bool,
    ) -> Result<ThemeCommunitySummary, FabricError> {
        validate_theme_id(theme_id)?;
        self.cms_themes
            .set_theme_favorite(tenant_id, theme_id, favorited)
    }

    pub fn list_cms_favorite_themes(
        &self,
        tenant_id: &str,
    ) -> Result<ThemeFavoriteListResponse, FabricError> {
        let favorite_theme_ids = self.cms_themes.list_favorite_theme_ids(tenant_id)?;
        let fav_set: HashSet<String> = favorite_theme_ids.iter().cloned().collect();
        let themes: Vec<ThemeManifest> = self
            .cms_themes
            .list_themes(Some(tenant_id), &ThemeCatalogQuery::default())
            .into_iter()
            .filter(|t| fav_set.contains(&t.theme_id))
            .collect();
        Ok(ThemeFavoriteListResponse {
            favorite_theme_ids,
            themes,
        })
    }

    pub fn add_cms_theme_review(
        &self,
        tenant_id: &str,
        theme_id: &str,
        author_role: &str,
        req: CreateThemeReviewRequest,
    ) -> Result<ThemeReviewRecord, FabricError> {
        validate_theme_id(theme_id)?;
        self.cms_themes
            .add_theme_review(tenant_id, theme_id, author_role, req)
    }

    pub fn mark_cms_comment_helpful(
        &self,
        tenant_id: &str,
        theme_id: &str,
        comment_id: &str,
    ) -> Result<ThemeReviewRecord, FabricError> {
        validate_theme_id(theme_id)?;
        self.cms_themes
            .mark_comment_helpful(tenant_id, theme_id, comment_id)
    }

    pub fn delete_cms_theme_comment(
        &self,
        tenant_id: &str,
        theme_id: &str,
        comment_id: &str,
    ) -> Result<(), FabricError> {
        validate_theme_id(theme_id)?;
        self.cms_themes
            .delete_theme_comment(tenant_id, theme_id, comment_id)
    }

    pub fn get_cms_theme_community(
        &self,
        viewer_tenant_id: Option<&str>,
        theme_id: &str,
    ) -> Result<ThemeCommunityDetail, FabricError> {
        validate_theme_id(theme_id)?;
        let mut detail = self
            .cms_themes
            .get_theme_community(viewer_tenant_id, theme_id)?;
        let visible = self
            .cms_themes
            .list_themes(viewer_tenant_id, &ThemeCatalogQuery::default());
        let stats_map = self.cms_themes.get_behavior_stats(viewer_tenant_id);
        let sim_req = ThemeRecommendationRequest {
            similar_to_theme_id: Some(theme_id.to_string()),
            limit: Some(4),
            ..Default::default()
        };
        detail.similar_theme_ids = recommend_themes(&visible, &sim_req, None, &stats_map)
            .into_iter()
            .filter(|r| r.theme_id != theme_id)
            .take(4)
            .map(|r| r.theme_id)
            .collect();
        Ok(detail)
    }
}
