// [LAYER: DOMAIN]
//! Immutable HEAV3NS-PRESS runtime manifest and layered CMS file types (0% I/O).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CmsFileLayer {
    PressCore,
    MicroOverlay,
    ReactClient,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmsAppFile {
    pub path: String,
    pub content: String,
    pub language: String,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default = "default_client_layer")]
    pub layer: CmsFileLayer,
}

fn default_client_layer() -> CmsFileLayer {
    CmsFileLayer::ReactClient
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PressRuntimeManifest {
    pub runtime: String,
    pub version: String,
    pub core_immutable: bool,
    pub site_title: String,
    pub storage: Vec<String>,
    pub syndication: Vec<String>,
    pub customization_engine: String,
    pub client_stack: String,
}

impl PressRuntimeManifest {
    pub fn for_site(site_title: impl Into<String>) -> Self {
        Self {
            runtime: "HEAV3NS-PRESS".to_string(),
            version: "1.0.0".to_string(),
            core_immutable: true,
            site_title: site_title.into(),
            storage: vec!["CAS-SHA256".to_string(), "WAL-AppendOnly".to_string()],
            syndication: vec![
                "Atom".to_string(),
                "RSS".to_string(),
                "Sitemap".to_string(),
                "llms.txt".to_string(),
            ],
            customization_engine: "HEAV3NS-MICRO".to_string(),
            client_stack: "React 19 + TypeScript".to_string(),
        }
    }
}
