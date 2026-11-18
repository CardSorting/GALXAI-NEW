// [LAYER: DOMAIN]
//! Formal Contractual Sovereignty trait for the CMS Theme & Template registry adapter (0% I/O).

use std::collections::BTreeMap;

use crate::domain::cms::themes::{
    CreateThemeReviewRequest, ThemeBehaviorStats, ThemeCatalogQuery, ThemeCommunityDetail,
    ThemeCommunitySummary, ThemeManifest, ThemeReviewRecord, ThemeVoteKind,
};
use crate::domain::errors::FabricError;

/// Behavioral telemetry event recorded for Empirical Bayes theme ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeEventKind {
    Preview,
    Apply,
    Rollback,
}

/// Formal contract for discovering, validating, registering, and tracking microsite themes.
pub trait ICmsThemeRegistry: Send + Sync {
    fn list_themes(
        &self,
        viewer_tenant_id: Option<&str>,
        query: &ThemeCatalogQuery,
    ) -> Vec<ThemeManifest>;

    fn get_theme(
        &self,
        viewer_tenant_id: Option<&str>,
        theme_id: &str,
        version: Option<&str>,
    ) -> Result<ThemeManifest, FabricError>;

    fn list_theme_versions(
        &self,
        viewer_tenant_id: Option<&str>,
        theme_id: &str,
    ) -> Vec<ThemeManifest>;

    fn register_tenant_theme(
        &self,
        tenant_id: &str,
        manifest: ThemeManifest,
    ) -> Result<ThemeManifest, FabricError>;

    fn record_theme_event(
        &self,
        tenant_id: Option<&str>,
        theme_id: &str,
        kind: ThemeEventKind,
    ) -> Result<(), FabricError>;

    fn get_behavior_stats(
        &self,
        viewer_tenant_id: Option<&str>,
    ) -> BTreeMap<String, ThemeBehaviorStats>;

    // ── Marketplace Community: Reactions, Favorites, Reviews & Comments ───────────────────────

    fn set_theme_vote(
        &self,
        tenant_id: &str,
        theme_id: &str,
        vote: ThemeVoteKind,
    ) -> Result<ThemeCommunitySummary, FabricError>;

    fn set_theme_favorite(
        &self,
        tenant_id: &str,
        theme_id: &str,
        favorited: bool,
    ) -> Result<ThemeCommunitySummary, FabricError>;

    fn list_favorite_theme_ids(&self, tenant_id: &str) -> Result<Vec<String>, FabricError>;

    fn add_theme_review(
        &self,
        tenant_id: &str,
        theme_id: &str,
        author_role: &str,
        req: CreateThemeReviewRequest,
    ) -> Result<ThemeReviewRecord, FabricError>;

    fn mark_comment_helpful(
        &self,
        tenant_id: &str,
        theme_id: &str,
        comment_id: &str,
    ) -> Result<ThemeReviewRecord, FabricError>;

    fn delete_theme_comment(
        &self,
        tenant_id: &str,
        theme_id: &str,
        comment_id: &str,
    ) -> Result<(), FabricError>;

    fn get_theme_community(
        &self,
        viewer_tenant_id: Option<&str>,
        theme_id: &str,
    ) -> Result<ThemeCommunityDetail, FabricError>;

    fn get_community_summaries(
        &self,
        viewer_tenant_id: Option<&str>,
    ) -> BTreeMap<String, ThemeCommunitySummary>;
}
