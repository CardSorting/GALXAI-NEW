// [LAYER: DOMAIN]
//! Canonical versioned ThemeManifest schema and SemVer compatibility primitives (0% I/O).

use std::cmp::Ordering;
use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::themes::templates::{ThemeCategory, ThemeComponentSpec, ThemePageTemplate};
use crate::domain::cms::themes::tokens::{ThemeColorPalette, ThemeTypography, ThemeVisualTokens};
use crate::domain::errors::FabricError;

pub const THEME_SCHEMA_VERSION_CURRENT: u32 = 1;
pub const ENGINE_COMPAT_VERSION: &str = "1.0.0";

/// Semantic version triple for theme compatibility & upgrade checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeSemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl ThemeSemVer {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        let trimmed = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
        let parts: Vec<&str> = trimmed.split('.').collect();
        if parts.len() != 3 {
            return Err(FabricError::BadRequest(format!(
                "theme version '{raw}' must follow major.minor.patch SemVer"
            )));
        }
        let major = parts[0]
            .parse::<u32>()
            .map_err(|_| FabricError::BadRequest(format!("invalid major version in '{raw}'")))?;
        let minor = parts[1]
            .parse::<u32>()
            .map_err(|_| FabricError::BadRequest(format!("invalid minor version in '{raw}'")))?;
        let patch = parts[2]
            .parse::<u32>()
            .map_err(|_| FabricError::BadRequest(format!("invalid patch version in '{raw}'")))?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn is_compatible_upgrade_from(&self, previous: &Self) -> bool {
        self.major == previous.major && *self >= *previous
    }
}

impl Ord for ThemeSemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
    }
}

impl PartialOrd for ThemeSemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for ThemeSemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Marketplace taxonomy metadata indexing themes by page genre, profession, and curated collections.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeMarketplaceMeta {
    #[serde(default)]
    pub genre: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub professions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub industry_verticals: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collection_badges: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub use_cases: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub featured_highlights: Vec<String>,
    #[serde(default)]
    pub ideal_team_size: String,
    #[serde(default)]
    pub release_notes: String,
    #[serde(default)]
    pub contrast_ratio_milli: u32,
}

/// Complete portable, structured configuration describing a microsite visual identity and layout templates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeManifest {
    pub theme_id: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub category: ThemeCategory,
    pub schema_version: u32,
    pub version: String,
    pub min_engine_version: String,
    pub author: String,
    pub is_builtin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_tenant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style_traits: Vec<String>,
    #[serde(default)]
    pub marketplace: ThemeMarketplaceMeta,
    pub palette: ThemeColorPalette,
    pub typography: ThemeTypography,
    pub visual: ThemeVisualTokens,
    pub templates: Vec<ThemePageTemplate>,
    pub components: Vec<ThemeComponentSpec>,
    pub overridable_fields: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
