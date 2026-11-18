// [LAYER: UI]
//! Hardened CMS site resolution with Tenant, Application, and Installation boundary checks.

use std::collections::BTreeMap;

use axum::{
    http::{header, HeaderMap},
    response::Response,
};

use crate::api::map_error;
use crate::domain::cms::CmsAppRecord;
use crate::domain::types::{
    CreateInstallationRequest, FabricError, FailureClassification, InstallationLifecycleState,
    IsolationBoundaryKind, RecoveryStatus, APP_ID_CMS_PRESS,
};
use crate::execution::HeavensFabric;
use crate::ui::auth_api::extract_principal_with_permission;

pub(crate) fn linked_cms_installation_id(app_id: &str) -> String {
    format!("inst_cms_{app_id}")
}

pub(crate) fn ensure_linked_cms_installation(fabric: &HeavensFabric, app: &CmsAppRecord) {
    let inst_id = linked_cms_installation_id(&app.app_id);
    if fabric
        .isolation
        .get_installation(&app.tenant_id, &inst_id)
        .is_ok()
    {
        return;
    }
    let tier = fabric.ledger.get_tenant_tier(&app.tenant_id).tier;
    let _ = fabric.isolation.create_installation(
        &app.tenant_id,
        tier,
        CreateInstallationRequest {
            tenant_application_id: Some(inst_id),
            application_id: APP_ID_CMS_PRESS.to_string(),
            linked_cms_app_id: Some(app.app_id.clone()),
            version: None,
            config: BTreeMap::new(),
            allowed_pool_ids: Vec::new(),
            resource_limits: None,
            auto_activate: true,
        },
    );
}

pub(crate) fn verify_cms_boundary_liveness(
    fabric: &HeavensFabric,
    app: &CmsAppRecord,
    context: &str,
) -> Result<(), FabricError> {
    let tenant_status = fabric.ledger.get_tenant_status(&app.tenant_id);
    if !tenant_status.is_executable() {
        fabric.isolation.record_attribution_event(
            &app.tenant_id,
            Some(APP_ID_CMS_PRESS),
            None,
            None,
            None,
            IsolationBoundaryKind::Tenant,
            FailureClassification::TenantRestrictedOrSuspended,
            RecoveryStatus::AwaitingReconciliation,
            context,
            "rejected",
            &format!(
                "CMS access rejected: tenant '{}' status is {}",
                app.tenant_id,
                tenant_status.as_str()
            ),
        );
        return Err(FabricError::BoundaryUnavailable {
            boundary: "tenant".to_string(),
            entity_id: app.tenant_id.clone(),
            state: tenant_status.as_str().to_string(),
            detail: format!("tenant '{}' is {}", app.tenant_id, tenant_status.as_str()),
        });
    }

    if let Ok(app_def) = fabric.isolation.get_application(APP_ID_CMS_PRESS) {
        if !app_def.status.is_executable() {
            return Err(FabricError::BoundaryUnavailable {
                boundary: "application".to_string(),
                entity_id: APP_ID_CMS_PRESS.to_string(),
                state: app_def.status.as_str().to_string(),
                detail: format!(
                    "application '{}' is {}",
                    APP_ID_CMS_PRESS,
                    app_def.status.as_str()
                ),
            });
        }
    }

    let inst_id = linked_cms_installation_id(&app.app_id);
    if let Ok(inst) = fabric.isolation.get_installation(&app.tenant_id, &inst_id) {
        if !inst.lifecycle_state.is_executable() {
            let class = match inst.lifecycle_state {
                InstallationLifecycleState::Quarantined => {
                    FailureClassification::InstallationQuarantined
                }
                InstallationLifecycleState::Suspended => {
                    FailureClassification::InstallationSuspended
                }
                _ => FailureClassification::InstallationMisconfigured,
            };
            fabric.isolation.record_attribution_event(
                &app.tenant_id,
                Some(&inst.application_id),
                Some(&inst.tenant_application_id),
                None,
                None,
                IsolationBoundaryKind::TenantApplication,
                class,
                RecoveryStatus::QuarantinedPendingOperator,
                context,
                "rejected",
                &format!(
                    "linked CMS installation '{}' is {}",
                    inst_id,
                    inst.lifecycle_state.as_str()
                ),
            );
            return Err(FabricError::BoundaryUnavailable {
                boundary: "tenant_application".to_string(),
                entity_id: inst_id.clone(),
                state: inst.lifecycle_state.as_str().to_string(),
                detail: format!(
                    "installation '{}' is {}",
                    inst_id,
                    inst.lifecycle_state.as_str()
                ),
            });
        }
    }

    Ok(())
}

pub(crate) fn verify_published_slug_liveness(
    fabric: &HeavensFabric,
    slug: &str,
    viewer_tenant: Option<&str>,
    context: &str,
) -> Result<Option<String>, FabricError> {
    if let Ok(app) = fabric.cms_bridge.get_published_by_slug(slug, viewer_tenant) {
        verify_cms_boundary_liveness(fabric, &app, context)?;
        return Ok(Some(app.tenant_id));
    }
    Ok(None)
}

pub(crate) fn optional_viewer_tenant(
    headers: &HeaderMap,
    fabric: &HeavensFabric,
) -> Option<String> {
    extract_principal_with_permission(headers, fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id)
}

pub(crate) fn verify_published_slug_from_headers(
    fabric: &HeavensFabric,
    headers: &HeaderMap,
    slug: &str,
    context: &str,
) -> Result<(Option<String>, Option<String>), FabricError> {
    let viewer_tenant = optional_viewer_tenant(headers, fabric);
    let site_tid = verify_published_slug_liveness(fabric, slug, viewer_tenant.as_deref(), context)?;
    Ok((viewer_tenant, site_tid))
}

pub(crate) fn get_published_live_by_slug(
    fabric: &HeavensFabric,
    slug: &str,
    viewer_tenant: Option<&str>,
    context: &str,
) -> Result<CmsAppRecord, FabricError> {
    let app = fabric
        .cms_bridge
        .get_published_by_slug(slug, viewer_tenant)?;
    verify_cms_boundary_liveness(fabric, &app, context)?;
    Ok(app)
}

pub(crate) fn get_published_live_from_headers(
    fabric: &HeavensFabric,
    headers: &HeaderMap,
    slug: &str,
    context: &str,
) -> Result<(Option<String>, CmsAppRecord), FabricError> {
    let viewer_tenant = optional_viewer_tenant(headers, fabric);
    let app = get_published_live_by_slug(fabric, slug, viewer_tenant.as_deref(), context)?;
    Ok((viewer_tenant, app))
}

pub(crate) fn resolve_live_site_by_host(
    fabric: &HeavensFabric,
    host: &str,
    viewer_tenant: Option<&str>,
    context: &str,
) -> Result<CmsAppRecord, FabricError> {
    let app = fabric
        .cms_bridge
        .resolve_site_by_host(host, viewer_tenant)?;
    verify_cms_boundary_liveness(fabric, &app, context)?;
    Ok(app)
}

pub(crate) fn check_cms_app_mutable(
    fabric: &HeavensFabric,
    tenant_id: &str,
    app_id: &str,
    context: &str,
) -> Result<(), FabricError> {
    if let Ok(existing) = fabric.cms_bridge.get_app(tenant_id, app_id) {
        verify_cms_boundary_liveness(fabric, &existing, context)?;
    }
    Ok(())
}

pub(crate) fn verify_cms_boundary_executable(
    fabric: &HeavensFabric,
    app: &CmsAppRecord,
    context: &str,
) -> Result<(), FabricError> {
    verify_cms_boundary_liveness(fabric, app, context)?;
    fabric
        .cms_ops
        .bind_site_tenant(&app.app_id, &app.app_id, &app.tenant_id)?;
    Ok(())
}

pub(crate) fn resolve_site_record(
    fabric: &HeavensFabric,
    headers: &HeaderMap,
    site_ref: &str,
) -> Result<(String, CmsAppRecord), FabricError> {
    let principal = extract_principal_with_permission(headers, fabric, "accounts:read").ok();
    let viewer_tenant = principal.as_ref().map(|p| p.tenant_id.clone());
    let app = match fabric
        .cms_bridge
        .get_published_by_slug(site_ref, viewer_tenant.as_deref())
    {
        Ok(app) => app,
        Err(orig_err) => {
            if let Some(ref tid) = viewer_tenant {
                if let Ok(app) = fabric.cms_bridge.get_app(tid, site_ref) {
                    app
                } else {
                    return Err(orig_err);
                }
            } else {
                return Err(orig_err);
            }
        }
    };

    if let Some(ref p) = principal {
        if p.tenant_id == app.tenant_id {
            if let Some(ref pinned_app) = p.application_id {
                if pinned_app != APP_ID_CMS_PRESS {
                    return Err(FabricError::CrossApplicationAccess {
                        tenant_id: p.tenant_id.clone(),
                        expected_app: pinned_app.clone(),
                        actual_app: APP_ID_CMS_PRESS.to_string(),
                    });
                }
            }
            if let Some(ref pinned_inst) = p.tenant_application_id {
                let expected_inst = linked_cms_installation_id(&app.app_id);
                if pinned_inst != &expected_inst {
                    return Err(FabricError::CrossApplicationAccess {
                        tenant_id: p.tenant_id.clone(),
                        expected_app: pinned_inst.clone(),
                        actual_app: expected_inst,
                    });
                }
            }
        }
    }

    verify_cms_boundary_executable(fabric, &app, "cms.site.resolve")?;
    Ok((app.app_id.clone(), app))
}

pub(crate) fn extract_portal_token(headers: &HeaderMap) -> Result<String, FabricError> {
    if let Some(val) = headers
        .get("x-portal-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(val.to_string());
    }
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(FabricError::Unauthorized)?;
    let token = auth
        .strip_prefix("Bearer ")
        .or_else(|| auth.strip_prefix("bearer "))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(FabricError::Unauthorized)?;
    Ok(token.to_string())
}

pub(crate) fn resolve_site_and_token(
    fabric: &HeavensFabric,
    headers: &HeaderMap,
    site_ref: &str,
) -> Result<(String, CmsAppRecord, String), Box<Response>> {
    let (site_key, app) =
        resolve_site_record(fabric, headers, site_ref).map_err(|e| Box::new(map_error(e)))?;
    let token = extract_portal_token(headers).map_err(|e| Box::new(map_error(e)))?;
    Ok((site_key, app, token))
}
