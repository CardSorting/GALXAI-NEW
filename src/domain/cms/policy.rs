// [LAYER: DOMAIN]
//! Pure domain invariants for HEAV3NS-PRESS core immutability, slug safety, and tenant isolation (0% I/O).

use crate::domain::cms::runtime::{CmsAppFile, CmsFileLayer, PressRuntimeManifest};
use crate::domain::errors::FabricError;

pub const PRESS_RUNTIME_PATH: &str = "press.runtime.json";
pub const PARENT_CMS_DOMAIN: &str = "galx.ai";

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

/// Validates a published CMS site slug as a DNS-safe label (`1..=63` chars) for `<slug>.galx.ai`.
pub fn validate_cms_slug(raw: &str) -> Result<String, FabricError> {
    let slug = raw.trim().to_ascii_lowercase();
    if slug.is_empty() || slug.len() > 63 {
        return Err(FabricError::BadRequest(
            "CMS slug must be between 1 and 63 characters (RFC 1035 DNS label limit)".to_string(),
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
        "api", "admin", "healthz", "readyz", "metrics", "internal", "v1", "feed", "sitemap", "www",
    ];
    if RESERVED.contains(&slug.as_str()) {
        return Err(FabricError::BadRequest(format!(
            "CMS slug '{}' is reserved by system",
            slug
        )));
    }
    Ok(slug)
}

/// Builds the canonical subdomain `<slug>.galx.ai` for a published CMS app.
pub fn build_app_domain(slug: &str) -> String {
    format!("{slug}.{PARENT_CMS_DOMAIN}")
}

/// Builds the canonical HTTPS URL for a published CMS app (custom domain or `https://<slug>.galx.ai`).
pub fn build_app_url(slug: &str, custom_domain: Option<&str>) -> String {
    match custom_domain.map(str::trim).filter(|d| !d.is_empty()) {
        Some(custom) => format!("https://{custom}"),
        None => format!("https://{}", build_app_domain(slug)),
    }
}

/// Validates and normalizes an optional custom domain (FQDN without scheme, port, or path).
/// Rejects `localhost`, raw IP addresses, and `galx.ai` / `*.galx.ai` to prevent platform spoofing.
pub fn validate_custom_domain(raw: &str) -> Result<String, FabricError> {
    let domain = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty() || domain.len() > 253 {
        return Err(FabricError::BadRequest(
            "custom_domain must be a valid FQDN between 1 and 253 characters".to_string(),
        ));
    }
    if domain.contains("://")
        || domain.contains('/')
        || domain.contains(':')
        || domain.contains('?')
        || domain.contains('#')
        || domain.contains('@')
        || domain.chars().any(char::is_whitespace)
    {
        return Err(FabricError::BadRequest(format!(
            "custom_domain '{}' must be a bare hostname without scheme, port, or path",
            raw.trim()
        )));
    }
    if domain == PARENT_CMS_DOMAIN || domain.ends_with(&format!(".{PARENT_CMS_DOMAIN}")) {
        return Err(FabricError::BadRequest(format!(
            "custom_domain '{}' cannot be under {PARENT_CMS_DOMAIN}; use slug for *.{PARENT_CMS_DOMAIN}",
            domain
        )));
    }
    if domain == "localhost"
        || domain.ends_with(".localhost")
        || domain.ends_with(".local")
        || domain.ends_with(".internal")
    {
        return Err(FabricError::BadRequest(format!(
            "custom_domain '{}' is a reserved local/internal hostname",
            domain
        )));
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return Err(FabricError::BadRequest(format!(
            "custom_domain '{}' must include a valid domain and TLD",
            domain
        )));
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(FabricError::BadRequest(format!(
                "custom_domain '{}' contains an invalid DNS label '{}'",
                domain, label
            )));
        }
    }
    let tld = labels.last().unwrap_or(&"");
    if tld.len() < 2 || !tld.chars().all(|c| c.is_ascii_lowercase()) {
        return Err(FabricError::BadRequest(format!(
            "custom_domain '{}' must end with a valid alphabetic TLD",
            domain
        )));
    }
    Ok(domain)
}

/// Extracts the single-label subdomain from a `<slug>.galx.ai` Host header (ignoring optional `:port`).
pub fn extract_subdomain_from_host(host: &str) -> Option<String> {
    let trimmed = host.trim();
    if trimmed.contains('/') || trimmed.contains("://") || trimmed.chars().any(char::is_whitespace)
    {
        return None;
    }
    let host_only = trimmed
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let suffix = format!(".{PARENT_CMS_DOMAIN}");
    let label = host_only.strip_suffix(&suffix)?;
    if label.is_empty() || label.contains('.') || label == "www" {
        return None;
    }
    validate_cms_slug(label).ok()
}

/// Slugifies an arbitrary app name or identifier into a DNS-safe base label.
pub fn slugify_dns_label(raw: &str, fallback_id: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let base = if trimmed.is_empty() {
        fallback_id
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
    } else {
        trimmed
    };
    let clipped: String = base.chars().take(52).collect();
    let clipped = clipped.trim_matches('-').to_string();
    if clipped.is_empty() || validate_cms_slug(&clipped).is_err() {
        "site".to_string()
    } else {
        clipped
    }
}

/// Allocates a unique `<slug>.galx.ai` label from `desired_or_name`, appending a deterministic
/// `app_id` suffix (and numeric counter if needed) if `is_taken(candidate)` returns true.
pub fn allocate_unique_slug<F>(desired_or_name: &str, app_id: &str, is_taken: F) -> String
where
    F: Fn(&str) -> bool,
{
    let base = slugify_dns_label(desired_or_name, app_id);
    if !is_taken(&base) {
        return base;
    }
    let suffix: String = app_id
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let suffix = if suffix.is_empty() {
        "app".to_string()
    } else {
        suffix
    };
    let head: String = base
        .chars()
        .take(63 - suffix.len() - 1)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string();
    let candidate = format!("{head}-{suffix}");
    if !is_taken(&candidate) {
        return candidate;
    }
    for n in 2..1000u32 {
        let num_suffix = format!("{suffix}{n}");
        let h: String = base
            .chars()
            .take(63usize.saturating_sub(num_suffix.len() + 1))
            .collect::<String>()
            .trim_end_matches('-')
            .to_string();
        let next = format!("{h}-{num_suffix}");
        if !is_taken(&next) {
            return next;
        }
    }
    candidate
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
