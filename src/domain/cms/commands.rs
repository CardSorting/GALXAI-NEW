// [LAYER: DOMAIN]
//! Request contracts for multi-tenant CMS creation, HEAV3NS-MICRO updates, and HEAV3NS-PRESS publishing (0% I/O).

use serde::{Deserialize, Serialize};

use crate::domain::cms::models::{CmsPageOverlay, CmsPublishTarget, CmsVisibility};
use crate::domain::cms::runtime::CmsAppFile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCmsAppRequest {
    pub app_id: Option<String>,
    pub name: String,
    pub description: String,
    pub model: String,
    pub pool_id: Option<String>,
    #[serde(default)]
    pub files: Vec<CmsAppFile>,
    #[serde(default)]
    pub pages: Vec<CmsPageOverlay>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicroUpdateRequest {
    pub summary: Option<String>,
    #[serde(default)]
    pub files: Vec<CmsAppFile>,
    #[serde(default)]
    pub pages: Vec<CmsPageOverlay>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishCmsRequest {
    #[serde(default)]
    pub publish_target: CmsPublishTarget,
    pub slug: String,
    #[serde(default)]
    pub visibility: CmsVisibility,
    pub custom_domain: Option<String>,
}
