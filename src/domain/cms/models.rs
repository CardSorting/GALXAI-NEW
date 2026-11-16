// [LAYER: DOMAIN]
//! CMS publishing target, visibility, and HEAV3NS-MICRO page overlay models (0% I/O).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::i18n::LocalizedPageCopy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CmsVisibility {
    #[default]
    Public,
    Workspace,
    Private,
}

/// HEAV3NS-PRESS is the sole publishable CMS container target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CmsPublishTarget {
    #[default]
    Heav3nsPress,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmsPageOverlay {
    pub slug: String,
    pub title: String,
    pub badge: String,
    pub summary: String,
    pub body: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nav_placement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nav_group: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, LocalizedPageCopy>,
    #[serde(default = "default_page_version")]
    pub version: u64,
    #[serde(default)]
    pub sha256_hash: String,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
}

fn default_page_version() -> u64 {
    1
}
