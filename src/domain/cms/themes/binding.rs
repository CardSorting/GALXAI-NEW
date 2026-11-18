// [LAYER: DOMAIN]
//! Per-site theme binding, user-overridable properties, and rollback history snapshots (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Safe presentation overrides owned by the site tenant and preserved across compatible theme updates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeUserOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_secondary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_solid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled_locales: Option<Vec<String>>,
}

/// Historical binding checkpoint captured before applying/customizing a new theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteThemeSnapshot {
    pub revision: u64,
    pub theme_id: String,
    pub theme_version: String,
    pub schema_version: u32,
    pub overrides: ThemeUserOverrides,
    pub captured_at: DateTime<Utc>,
}

/// Active presentation binding attached to a `CmsAppRecord` without owning page content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteThemeBinding {
    pub theme_id: String,
    pub theme_version: String,
    pub schema_version: u32,
    #[serde(default)]
    pub overrides: ThemeUserOverrides,
    pub applied_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rollback_history: Vec<SiteThemeSnapshot>,
}
