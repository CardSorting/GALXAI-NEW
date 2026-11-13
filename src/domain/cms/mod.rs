// [LAYER: DOMAIN]
//! Multi-tenant CMS domain module uniting HEAV3NS-PRESS core immutability,
//! HEAV3NS-MICRO page overlays, and React + TypeScript client bundles.

pub mod app;
pub mod commands;
pub mod models;
pub mod policy;
pub mod runtime;

pub use app::{CmsAppRecord, CmsPublishRecord, CmsSyndicationFeed};
pub use commands::{CreateCmsAppRequest, MicroUpdateRequest, PublishCmsRequest};
pub use models::{CmsPageOverlay, CmsPublishTarget, CmsVisibility};
pub use policy::{
    build_immutable_press_manifest_file, validate_cms_slug, validate_micro_files,
    validate_tenant_ownership, PRESS_RUNTIME_PATH,
};
pub use runtime::{CmsAppFile, CmsFileLayer, PressRuntimeManifest};
