// [LAYER: DOMAIN]
//! Pure domain invariants for HEAV3NS-PRESS core immutability, slug safety, and tenant isolation (0% I/O).

use crate::domain::cms::runtime::{CmsAppFile, CmsFileLayer, PressRuntimeManifest};
use crate::domain::errors::FabricError;

pub const PRESS_RUNTIME_PATH: &str = "press.runtime.json";

/// Builds the locked, read-only HEAV3NS-PRESS core runtime file for a tenant CMS app.
pub fn build_immutable_press_manifest_file(manifest: &PressRuntimeManifest) -> CmsAppFile {
    let content = serde_json::to_string_pretty(manifest).unwrap_or_else(|_| "{}".to_string());
    CmsAppFile {
        path: PRESS_RUNTIME_PATH.to_string(),
        content,
        language: "json".to_string(),
        read_only: true,
        layer: CmsFileLayer::PressCore,
    }
}

/// Ensures file paths are safe, relative, and do not attempt to mutate the HEAV3NS-PRESS core runtime.
pub fn validate_micro_files(
    files: &[CmsAppFile],
    existing_core: Option<&CmsAppFile>,
) -> Result<(), FabricError> {
    if files.len() > 64 {
        return Err(FabricError::BadRequest(
            "CMS bundle exceeds maximum of 64 files".to_string(),
        ));
    }
    for file in files {
        let path = file.path.trim();
        if path.is_empty()
            || path.starts_with('/')
            || path.contains("..")
            || path.contains('\\')
            || path.len() > 160
        {
            return Err(FabricError::BadRequest(format!(
                "invalid CMS file path: '{}'",
                file.path
            )));
        }
        if file.content.len() > 512 * 1024 {
            return Err(FabricError::BadRequest(format!(
                "CMS file '{}' exceeds 512 KiB limit",
                file.path
            )));
        }
        let is_core_path = path == PRESS_RUNTIME_PATH || file.layer == CmsFileLayer::PressCore;
        if is_core_path {
            if let Some(core) = existing_core {
                if file.content != core.content {
                    return Err(FabricError::BadRequest(
                        "HEAV3NS-PRESS core runtime (press.runtime.json) is immutable; publish customizations via HEAV3NS-MICRO".to_string(),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Validates a published CMS site slug for URL safety and reserved-route protection.
pub fn validate_cms_slug(raw: &str) -> Result<String, FabricError> {
    let slug = raw.trim().to_ascii_lowercase();
    if slug.is_empty() || slug.len() > 80 {
        return Err(FabricError::BadRequest(
            "CMS slug must be between 1 and 80 characters".to_string(),
        ));
    }
    if slug.starts_with('-') || slug.ends_with('-') || slug.contains("--") {
        return Err(FabricError::BadRequest(format!(
            "CMS slug '{}' cannot start/end with '-' or contain '--'",
            slug
        )));
    }
    if !slug
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(FabricError::BadRequest(format!(
            "CMS slug '{}' may only contain lowercase ASCII letters, digits, and '-'",
            slug
        )));
    }
    const RESERVED: &[&str] = &[
        "api", "admin", "healthz", "readyz", "metrics", "internal", "v1", "feed", "sitemap",
    ];
    if RESERVED.contains(&slug.as_str()) {
        return Err(FabricError::BadRequest(format!(
            "CMS slug '{}' is reserved by system",
            slug
        )));
    }
    Ok(slug)
}

/// Enforces strict tenant ownership of a CMS app record.
pub fn validate_tenant_ownership(
    expected_tenant: &str,
    actual_tenant: &str,
) -> Result<(), FabricError> {
    if expected_tenant != actual_tenant {
        return Err(FabricError::CrossTenantAccess {
            expected: expected_tenant.to_string(),
            actual: actual_tenant.to_string(),
        });
    }
    Ok(())
}
