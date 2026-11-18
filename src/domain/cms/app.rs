// [LAYER: DOMAIN]
//! Multi-tenant CMS App aggregate, publish record, and syndication feed (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::models::{CmsPageOverlay, CmsPublishTarget, CmsVisibility};
use crate::domain::cms::runtime::{CmsAppFile, PressRuntimeManifest};
use crate::domain::cms::themes::SiteThemeBinding;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmsPublishRecord {
    pub is_published: bool,
    pub publish_target: CmsPublishTarget,
    pub micro_engine: String,
    pub micro_revision: u64,
    pub slug: String,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub published_url: String,
    pub visibility: CmsVisibility,
    pub custom_domain: Option<String>,
    pub bundle_cas_hash: String,
    pub published_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmsAppRecord {
    pub app_id: String,
    pub tenant_id: String,
    pub name: String,
    pub description: String,
    pub model: String,
    pub pool_id: Option<String>,
    pub runtime_manifest: PressRuntimeManifest,
    pub files: Vec<CmsAppFile>,
    pub pages: Vec<CmsPageOverlay>,
    pub micro_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_binding: Option<SiteThemeBinding>,
    pub published: Option<CmsPublishRecord>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmsSyndicationFeed {
    pub runtime: String,
    pub micro_engine: String,
    pub tenant_id: String,
    pub slug: String,
    pub site_title: String,
    pub bundle_cas_hash: String,
    pub items: Vec<CmsPageOverlay>,
    pub generated_at: DateTime<Utc>,
}
