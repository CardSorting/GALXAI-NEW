// [LAYER: DOMAIN]
//! Response, compatibility, rollback, and recommendation DTOs for microsite themes (0% I/O).

use serde::{Deserialize, Serialize};

use crate::domain::cms::themes::binding::SiteThemeBinding;
use crate::domain::cms::themes::manifest::ThemeManifest;

/// Compatibility outcome when validating, migrating, or upgrading a theme schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeCompatibilityStatus {
    Compatible,
    AutoMigrated,
    IncompatibleMajor,
}

/// Input parameters for conventional statistical/ML theme recommendation & similarity ranking.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeRecommendationRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_genre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_profession: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similar_to_theme_id: Option<String>,
    #[serde(default)]
    pub style_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

/// Request to roll back a microsite's presentation binding to a prior checkpoint without touching content.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackSiteThemeRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_revision: Option<u64>,
}

/// Complete resolved theme status for a microsite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteThemeStateResponse {
    pub app_id: String,
    pub active_binding: SiteThemeBinding,
    pub resolved_manifest: ThemeManifest,
    pub compatibility: ThemeCompatibilityStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_upgrade_version: Option<String>,
}
