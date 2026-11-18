// [LAYER: DOMAIN]
//! Canonical GALXAI platform RBAC roles, route permissions, and pure auth input validation.

use serde::{Deserialize, Serialize};

use crate::domain::errors::FabricError;

pub const ALL_PLATFORM_PERMISSIONS: &[&str] = &[
    "accounts:read",
    "accounts:write",
    "members:read",
    "members:write",
    "tokens:read",
    "tokens:write",
    "shards:read",
    "shards:write",
    "pools:read",
    "pools:write",
    "runs:read",
    "runs:execute",
    "artifacts:read",
    "artifacts:write",
    "usage:read",
    "cache:read",
    "cache:write",
    "audit:read",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformRoleInfo {
    pub role_id: String,
    pub description: String,
    pub permissions: Vec<String>,
}

const SECURITY_ADMIN_PERMS: &[&str] = &[
    "accounts:read",
    "accounts:write",
    "members:read",
    "members:write",
    "tokens:read",
    "tokens:write",
    "shards:read",
    "audit:read",
];

const PLATFORM_OPERATOR_PERMS: &[&str] = &[
    "accounts:read",
    "shards:read",
    "shards:write",
    "pools:read",
    "pools:write",
    "runs:read",
    "usage:read",
    "cache:read",
    "cache:write",
];

const INFERENCE_DEVELOPER_PERMS: &[&str] = &[
    "accounts:read",
    "pools:read",
    "runs:read",
    "runs:execute",
    "artifacts:read",
    "artifacts:write",
    "usage:read",
    "cache:read",
];

const AUDITOR_READONLY_PERMS: &[&str] = &[
    "accounts:read",
    "members:read",
    "tokens:read",
    "shards:read",
    "pools:read",
    "runs:read",
    "usage:read",
    "cache:read",
    "audit:read",
];

const SERVICE_WORKER_PERMS: &[&str] = &["runs:read", "runs:execute", "artifacts:read"];

pub fn permissions_for_platform_role(role_id: &str) -> Option<Vec<String>> {
    let slice: &[&str] = match role_id.trim() {
        "tenant_owner" => ALL_PLATFORM_PERMISSIONS,
        "security_admin" => SECURITY_ADMIN_PERMS,
        "platform_operator" => PLATFORM_OPERATOR_PERMS,
        "inference_developer" => INFERENCE_DEVELOPER_PERMS,
        "auditor_readonly" => AUDITOR_READONLY_PERMS,
        "service_worker" => SERVICE_WORKER_PERMS,
        _ => return None,
    };
    Some(slice.iter().map(|s| (*s).to_string()).collect())
}

pub fn list_platform_role_definitions() -> Vec<PlatformRoleInfo> {
    let defs: &[(&str, &str)] = &[
        (
            "auditor_readonly",
            "Read-only access to runs, usage attribution, infra topology, and audit logs",
        ),
        (
            "inference_developer",
            "Submits inference runs and reads results/artifacts without modifying infra or IAM",
        ),
        (
            "platform_operator",
            "Manages provider shards, workload pools, and JoyRide cache without IAM/token access",
        ),
        (
            "security_admin",
            "Manages API tokens, member roles, and security audit logs without submitting runs",
        ),
        (
            "service_worker",
            "Non-human machine role scoped strictly to run execution and artifact retrieval",
        ),
        (
            "tenant_owner",
            "Full tenant governance, billing, membership, and emergency override",
        ),
    ];
    defs.iter()
        .map(|(role_id, desc)| PlatformRoleInfo {
            role_id: (*role_id).to_string(),
            description: (*desc).to_string(),
            permissions: permissions_for_platform_role(role_id).unwrap_or_default(),
        })
        .collect()
}

/// Returns `true` when `pathname` is a public CMS storefront, portal, or chat route
/// that uses either open visibility or site-scoped `cusr_`/`cadm_` portal tokens.
pub fn is_public_cms_route(pathname: &str) -> bool {
    if pathname.starts_with("/v1/cms/resolve/") {
        return true;
    }
    let Some(rest_with_slug) = pathname.strip_prefix("/v1/cms/sites/") else {
        return false;
    };
    let rest = match rest_with_slug.find('/') {
        Some(idx) => &rest_with_slug[idx..],
        None => "",
    };
    if rest.is_empty() || rest == "/" {
        return true;
    }
    if rest == "/auth/owner-sso" || rest == "/admin" {
        return false;
    }
    matches!(
        rest,
        "/preview"
            | "/bio"
            | "/portal"
            | "/qr.svg"
            | "/contact.vcf"
            | "/feed.json"
            | "/sitemap.xml"
            | "/robots.txt"
            | "/atom.xml"
            | "/rss.xml"
            | "/llms.txt"
            | "/product-url/resolve"
            | "/search/products"
            | "/auth/register"
            | "/auth/login"
            | "/auth/logout"
            | "/auth/me"
            | "/auth/password"
    ) || rest.starts_with("/go/")
        || rest.starts_with("/pages/")
        || rest.starts_with("/assets/")
        || rest.starts_with("/products/")
        || rest.starts_with("/categories/")
        || rest.starts_with("/chat/")
        || rest.starts_with("/ops/")
}

/// Method-aware public CMS route check covering storefront routes plus public theme browsing/preview/recommendation.
/// Note: `/v1/cms/themes/favorites` and mutating community endpoints ALWAYS require authentication.
pub fn is_public_cms_request(method: &str, pathname: &str) -> bool {
    if is_public_cms_route(pathname) {
        return true;
    }
    let is_read = matches!(method, "GET" | "HEAD");
    if is_read
        && pathname != "/v1/cms/themes/favorites"
        && !pathname.starts_with("/v1/cms/themes/favorites/")
        && (pathname == "/v1/cms/themes"
            || pathname == "/v1/cms/themes/clusters"
            || pathname.starts_with("/v1/cms/themes/"))
    {
        return true;
    }
    method == "POST" && pathname == "/v1/cms/themes/recommend"
}

/// Maps HTTP method + path to the required GALXAI platform RBAC permission.
/// Returns `None` when authenticated identity alone suffices.
pub fn required_platform_permission(method: &str, pathname: &str) -> Option<&'static str> {
    let is_read = matches!(method, "GET" | "HEAD");
    match pathname {
        "/v1/auth/me" | "/v1/auth/roles" | "/v1/auth/logout" => None,
        "/v1/auth/audit" => Some("audit:read"),
        "/v1/auth/tokens" => Some(if is_read {
            "tokens:read"
        } else {
            "tokens:write"
        }),
        "/v1/auth/tokens/revoke" => Some("tokens:write"),
        "/v1/shards" => Some(if is_read {
            "shards:read"
        } else {
            "shards:write"
        }),
        "/v1/pools" => Some(if is_read { "pools:read" } else { "pools:write" }),
        "/v1/runs" => Some(if is_read { "runs:read" } else { "runs:execute" }),
        "/v1/usage" | "/v1/quotas" => Some("usage:read"),
        "/v1/quotas/tier" => Some("accounts:write"),
        "/v1/cache/invalidate" => Some("cache:write"),
        "/v1/compress" => Some("runs:execute"),
        _ if pathname.starts_with("/v1/shards/") && pathname.ends_with("/quota") => {
            Some("shards:write")
        }
        _ if pathname.starts_with("/v1/runs/")
            && (pathname.ends_with("/result") || pathname.ends_with("/manifest")) =>
        {
            Some("artifacts:read")
        }
        _ if pathname.starts_with("/v1/runs/") => Some("runs:read"),
        _ if pathname.starts_with("/v1/cache/") => Some("cache:read"),
        _ if pathname.starts_with("/v1/cas") => Some(if is_read {
            "artifacts:read"
        } else {
            "artifacts:write"
        }),
        _ if pathname.starts_with("/v1/cms/sites/") && pathname.ends_with("/auth/owner-sso") => {
            Some("accounts:write")
        }
        _ if pathname.starts_with("/v1/cms/sites/") && pathname.ends_with("/admin") => {
            Some("accounts:read")
        }
        _ if pathname == "/v1/cms/themes/recommend" => None,
        _ if pathname == "/v1/cms/themes" || pathname.starts_with("/v1/cms/themes/") => {
            Some(if is_read {
                "accounts:read"
            } else {
                "accounts:write"
            })
        }
        _ if pathname.starts_with("/v1/cms/apps/") && pathname.ends_with("/theme/preview") => {
            Some("accounts:read")
        }
        _ if pathname == "/v1/cms/apps" || pathname.starts_with("/v1/cms/apps/") => {
            Some(if is_read {
                "accounts:read"
            } else {
                "accounts:write"
            })
        }
        _ if pathname.starts_with("/v1/isolation/") => Some(if is_read {
            "accounts:read"
        } else {
            "accounts:write"
        }),
        _ => Some(if is_read {
            "runs:read"
        } else {
            "accounts:write"
        }),
    }
}

pub fn normalize_and_validate_email(raw: &str) -> Result<String, FabricError> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 254 {
        return Err(FabricError::BadRequest(
            "email must be between 1 and 254 characters".to_string(),
        ));
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err(FabricError::BadRequest(
            "email must contain a valid '@' address".to_string(),
        ));
    };
    if local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(FabricError::BadRequest(
            "email address format is invalid".to_string(),
        ));
    }
    Ok(trimmed)
}

pub fn slugify_tenant_name(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in name.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 40 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "workspace".to_string()
    } else {
        trimmed
    }
}
