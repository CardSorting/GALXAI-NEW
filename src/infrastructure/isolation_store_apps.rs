// [LAYER: INFRASTRUCTURE]
//! Application registry and Tenant-Application installation lifecycle methods for `IsolationStore`.

use std::collections::BTreeMap;

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    validate_identifier, ApplicationDefinition, ApplicationHealthReport,
    ApplicationLifecycleStatus, ApplicationOwnerScope, CreateInstallationRequest, FabricError,
    FailureClassification, InferenceTierKind, InstallationHealthReport,
    InstallationLifecycleAction, InstallationLifecycleState, IsolationBoundaryKind, RecoveryStatus,
    RegisterApplicationRequest, TenantApplicationInstallation, TenantResourceLimits,
    UpdateInstallationConfigRequest,
};
use crate::infrastructure::isolation_store::IsolationStore;

impl IsolationStore {
    pub(crate) fn register_application_impl(
        &self,
        owner: ApplicationOwnerScope,
        req: RegisterApplicationRequest,
    ) -> Result<ApplicationDefinition, FabricError> {
        let app_id = validate_identifier("application_id", &req.application_id)?;
        let name = req.name.trim();
        if name.is_empty() || name.len() > 120 {
            return Err(FabricError::BadRequest(
                "application name must be between 1 and 120 characters".to_string(),
            ));
        }
        let ver = req.version.trim();
        if ver.is_empty() || ver.len() > 64 {
            return Err(FabricError::BadRequest(
                "application version must be between 1 and 64 characters".to_string(),
            ));
        }
        let now = Utc::now();
        let mut guard = self.state.write();
        if let Some(existing) = guard.applications.get(&app_id) {
            match (&existing.owner_scope, &owner) {
                (
                    ApplicationOwnerScope::TenantOwned {
                        owner_tenant_id: et,
                    },
                    ApplicationOwnerScope::TenantOwned {
                        owner_tenant_id: at,
                    },
                ) if et != at => {
                    let expected_tid = et.clone();
                    let actual_tid = at.clone();
                    Self::push_event_locked(
                        &mut guard,
                        &actual_tid,
                        Some(&app_id),
                        None,
                        None,
                        None,
                        IsolationBoundaryKind::Application,
                        FailureClassification::IsolationViolation,
                        RecoveryStatus::Healthy,
                        "application.register",
                        "denied",
                        "attempted cross-tenant application id collision",
                    );
                    return Err(FabricError::CrossTenantAccess {
                        expected: expected_tid,
                        actual: actual_tid,
                    });
                }
                (
                    ApplicationOwnerScope::Platform,
                    ApplicationOwnerScope::TenantOwned {
                        owner_tenant_id: at,
                    },
                ) => {
                    return Err(FabricError::CrossTenantAccess {
                        expected: "platform".to_string(),
                        actual: at.clone(),
                    });
                }
                _ => {
                    return Err(FabricError::Conflict(format!(
                        "application '{app_id}' already exists"
                    )));
                }
            }
        }
        let def = ApplicationDefinition {
            application_id: app_id.clone(),
            name: name.to_string(),
            description: req.description.trim().to_string(),
            owner_scope: owner,
            status: ApplicationLifecycleStatus::Active,
            current_version: ver.to_string(),
            published_versions: vec![ver.to_string()],
            required_capabilities: req.required_capabilities,
            allowed_providers: req.allowed_providers,
            dependencies: req.dependencies,
            resource_budget: req.resource_budget.unwrap_or_default(),
            created_at: now,
            updated_at: now,
        };
        guard.applications.insert(app_id, def.clone());
        self.persist_locked(&guard);
        Ok(def)
    }

    pub(crate) fn get_application_impl(
        &self,
        application_id: &str,
    ) -> Result<ApplicationDefinition, FabricError> {
        let guard = self.state.read();
        guard
            .applications
            .get(application_id.trim())
            .cloned()
            .ok_or_else(|| FabricError::NotFound(format!("application '{application_id}'")))
    }

    pub(crate) fn list_applications_impl(
        &self,
        caller_tenant_id: &str,
    ) -> Vec<ApplicationDefinition> {
        let guard = self.state.read();
        let mut items: Vec<ApplicationDefinition> = guard
            .applications
            .values()
            .filter(|a| match &a.owner_scope {
                ApplicationOwnerScope::Platform => true,
                ApplicationOwnerScope::TenantOwned { owner_tenant_id } => {
                    owner_tenant_id == caller_tenant_id
                }
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| a.application_id.cmp(&b.application_id));
        items
    }

    pub(crate) fn set_application_status_impl(
        &self,
        application_id: &str,
        actor_tenant_id: Option<&str>,
        is_platform_admin: bool,
        status: ApplicationLifecycleStatus,
        reason: Option<&str>,
    ) -> Result<ApplicationDefinition, FabricError> {
        let mut guard = self.state.write();
        let app = guard
            .applications
            .get_mut(application_id.trim())
            .ok_or_else(|| FabricError::NotFound(format!("application '{application_id}'")))?;
        match &app.owner_scope {
            ApplicationOwnerScope::Platform => {
                if !is_platform_admin {
                    return Err(FabricError::Forbidden(
                        "platform internal secret required to change platform application status"
                            .to_string(),
                    ));
                }
            }
            ApplicationOwnerScope::TenantOwned { owner_tenant_id } => {
                if !is_platform_admin && actor_tenant_id != Some(owner_tenant_id.as_str()) {
                    let actual = actor_tenant_id.unwrap_or("anonymous").to_string();
                    let expected = owner_tenant_id.clone();
                    Self::push_event_locked(
                        &mut guard,
                        &actual,
                        Some(application_id),
                        None,
                        None,
                        None,
                        IsolationBoundaryKind::Application,
                        FailureClassification::IsolationViolation,
                        RecoveryStatus::Healthy,
                        "application.status",
                        "denied",
                        "cross-tenant application status change rejected",
                    );
                    return Err(FabricError::CrossTenantAccess { expected, actual });
                }
            }
        }
        app.status = status;
        app.updated_at = Utc::now();
        let updated = app.clone();
        if status == ApplicationLifecycleStatus::Active {
            if let Some(tracker) = guard.app_circuits.get_mut(application_id.trim()) {
                tracker.reset();
            }
        }
        if let Some(tid) = actor_tenant_id {
            Self::push_event_locked(
                &mut guard,
                tid,
                Some(&updated.application_id),
                None,
                None,
                None,
                IsolationBoundaryKind::Application,
                if status.is_executable() {
                    FailureClassification::None
                } else {
                    FailureClassification::ApplicationUnavailable
                },
                RecoveryStatus::Healthy,
                "application.status",
                status.as_str(),
                reason.unwrap_or("application status updated"),
            );
        }
        self.persist_locked(&guard);
        Ok(updated)
    }

    pub(crate) fn get_application_health_impl(
        &self,
        application_id: &str,
    ) -> Result<ApplicationHealthReport, FabricError> {
        let guard = self.state.read();
        let app = guard
            .applications
            .get(application_id.trim())
            .ok_or_else(|| FabricError::NotFound(format!("application '{application_id}'")))?;
        let now = Utc::now();
        let today = Self::today_key(now);
        let insts: Vec<&TenantApplicationInstallation> = guard
            .installations
            .values()
            .filter(|i| i.application_id == app.application_id)
            .collect();
        let total_installations = insts.len();
        let active_installations = insts
            .iter()
            .filter(|i| i.lifecycle_state.is_executable())
            .count();
        let quarantined_installations = insts
            .iter()
            .filter(|i| i.lifecycle_state == InstallationLifecycleState::Quarantined)
            .count();
        let tracker = guard.app_circuits.get(&app.application_id);
        let daily_runs_used = guard
            .daily_app_usage
            .get(&(app.application_id.clone(), today))
            .map(|(r, _)| *r)
            .unwrap_or(0);
        Ok(ApplicationHealthReport {
            application_id: app.application_id.clone(),
            name: app.name.clone(),
            status: app.status,
            current_version: app.current_version.clone(),
            owner_scope: app.owner_scope.clone(),
            active_concurrent_runs: *guard.active_app_runs.get(&app.application_id).unwrap_or(&0),
            total_installations,
            active_installations,
            quarantined_installations,
            circuit: tracker.map(|t| t.view_at(now)).unwrap_or_default(),
            consecutive_failures: tracker.map(|t| t.consecutive_failures).unwrap_or(0),
            total_failures: tracker.map(|t| t.total_failures).unwrap_or(0),
            daily_runs_used,
            budget: app.resource_budget.clone(),
        })
    }

    pub(crate) fn create_installation_impl(
        &self,
        tenant_id: &str,
        tier: InferenceTierKind,
        req: CreateInstallationRequest,
    ) -> Result<TenantApplicationInstallation, FabricError> {
        let clean_tid = validate_identifier("tenant_id", tenant_id)?;
        let app_id = validate_identifier("application_id", &req.application_id)?;
        let inst_id = match req.tenant_application_id {
            Some(ref raw) if !raw.trim().is_empty() => {
                validate_identifier("tenant_application_id", raw)?
            }
            _ => format!("inst_{}", &Uuid::new_v4().simple().to_string()[..16]),
        };
        let now = Utc::now();
        let mut guard = self.state.write();
        let app = guard
            .applications
            .get(&app_id)
            .cloned()
            .ok_or_else(|| FabricError::NotFound(format!("application '{app_id}'")))?;
        if let Err(err) = Self::ensure_app_visible(&app, &clean_tid) {
            Self::push_event_locked(
                &mut guard,
                &clean_tid,
                Some(&app_id),
                Some(&inst_id),
                None,
                None,
                IsolationBoundaryKind::Application,
                FailureClassification::IsolationViolation,
                RecoveryStatus::Healthy,
                "installation.create",
                "denied",
                "cross-tenant private application installation denied",
            );
            return Err(err);
        }
        if app.status == ApplicationLifecycleStatus::Retired {
            return Err(FabricError::BoundaryUnavailable {
                boundary: "application".to_string(),
                entity_id: app_id,
                state: "retired".to_string(),
                detail: "retired applications cannot be installed".to_string(),
            });
        }
        let tenant_limits = TenantResourceLimits::for_tier(tier);
        let existing_for_tenant = guard
            .installations
            .values()
            .filter(|i| {
                i.tenant_id == clean_tid
                    && i.lifecycle_state != InstallationLifecycleState::Uninstalled
            })
            .count();
        if let Some(existing) = guard
            .installations
            .get(&(clean_tid.clone(), inst_id.clone()))
        {
            if existing.lifecycle_state != InstallationLifecycleState::Uninstalled {
                return Err(FabricError::Conflict(format!(
                    "installation '{inst_id}' already exists for tenant '{clean_tid}'"
                )));
            }
        }
        if existing_for_tenant >= tenant_limits.max_installations {
            return Err(FabricError::QuotaExceeded {
                scope: "tenant_installations".to_string(),
                detail: format!(
                    "tenant '{clean_tid}' reached limit of {} active installations",
                    tenant_limits.max_installations
                ),
            });
        }
        let version = req
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&app.current_version)
            .to_string();
        let mut limits = req.resource_limits.unwrap_or_default();
        limits.max_concurrency = limits
            .max_concurrency
            .max(1)
            .min(app.resource_budget.max_per_installation_concurrency.max(1));
        let initial_state = if req.auto_activate {
            InstallationLifecycleState::Active
        } else if !req.config.is_empty() || !req.allowed_pool_ids.is_empty() {
            InstallationLifecycleState::Configured
        } else {
            InstallationLifecycleState::Installed
        };
        let inst = TenantApplicationInstallation {
            tenant_application_id: inst_id.clone(),
            tenant_id: clean_tid.clone(),
            application_id: app_id.clone(),
            linked_cms_app_id: req.linked_cms_app_id,
            lifecycle_state: initial_state,
            installed_version: version,
            previous_version: None,
            config: req.config,
            previous_config_snapshot: None,
            allowed_pool_ids: req.allowed_pool_ids,
            resource_limits: limits,
            generation_epoch: 1,
            consecutive_failures: 0,
            total_failures: 0,
            recovery_attempts: 0,
            last_failure_classification: None,
            last_failure_reason: None,
            recovery_status: RecoveryStatus::Healthy,
            created_at: now,
            updated_at: now,
        };
        guard
            .installations
            .insert((clean_tid.clone(), inst_id.clone()), inst.clone());
        Self::push_event_locked(
            &mut guard,
            &clean_tid,
            Some(&app_id),
            Some(&inst_id),
            None,
            None,
            IsolationBoundaryKind::TenantApplication,
            FailureClassification::None,
            RecoveryStatus::Healthy,
            "installation.create",
            initial_state.as_str(),
            "tenant-application installation created",
        );
        self.persist_locked(&guard);
        Ok(inst)
    }

    pub(crate) fn get_installation_impl(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
    ) -> Result<TenantApplicationInstallation, FabricError> {
        let mut guard = self.state.write();
        if let Some(inst) = guard
            .installations
            .get(&(tenant_id.to_string(), tenant_application_id.to_string()))
        {
            return Ok(inst.clone());
        }
        Err(Self::check_foreign_installation_error(
            &mut guard,
            tenant_id,
            tenant_application_id,
            "installation.read",
        ))
    }

    pub(crate) fn list_installations_impl(
        &self,
        tenant_id: &str,
    ) -> Vec<TenantApplicationInstallation> {
        let guard = self.state.read();
        let mut items: Vec<TenantApplicationInstallation> = guard
            .installations
            .values()
            .filter(|i| i.tenant_id == tenant_id)
            .cloned()
            .collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        items
    }

    pub(crate) fn update_installation_config_impl(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
        req: UpdateInstallationConfigRequest,
    ) -> Result<TenantApplicationInstallation, FabricError> {
        let mut guard = self.state.write();
        if !guard
            .installations
            .contains_key(&(tenant_id.to_string(), tenant_application_id.to_string()))
        {
            return Err(Self::check_foreign_installation_error(
                &mut guard,
                tenant_id,
                tenant_application_id,
                "installation.configure",
            ));
        }
        let now = Utc::now();
        let inst = guard
            .installations
            .get_mut(&(tenant_id.to_string(), tenant_application_id.to_string()))
            .expect("verified key");
        inst.apply_action(
            &InstallationLifecycleAction::Configure,
            Some(req.config),
            req.allowed_pool_ids,
            now,
        )?;
        if let Some(limits) = req.resource_limits {
            inst.resource_limits = limits;
        }
        let updated = inst.clone();
        Self::push_event_locked(
            &mut guard,
            tenant_id,
            Some(&updated.application_id),
            Some(&updated.tenant_application_id),
            None,
            None,
            IsolationBoundaryKind::TenantApplication,
            FailureClassification::None,
            updated.recovery_status,
            "installation.configure",
            updated.lifecycle_state.as_str(),
            "installation configuration updated",
        );
        self.persist_locked(&guard);
        Ok(updated)
    }

    pub(crate) fn transition_installation_impl(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
        action: InstallationLifecycleAction,
        config: Option<BTreeMap<String, String>>,
        allowed_pool_ids: Option<Vec<String>>,
    ) -> Result<(TenantApplicationInstallation, bool), FabricError> {
        let mut guard = self.state.write();
        if !guard
            .installations
            .contains_key(&(tenant_id.to_string(), tenant_application_id.to_string()))
        {
            return Err(Self::check_foreign_installation_error(
                &mut guard,
                tenant_id,
                tenant_application_id,
                "installation.lifecycle",
            ));
        }
        let now = Utc::now();
        let inst = guard
            .installations
            .get_mut(&(tenant_id.to_string(), tenant_application_id.to_string()))
            .expect("verified key");
        let mutated = inst.apply_action(&action, config, allowed_pool_ids, now)?;
        let updated = inst.clone();
        Self::push_event_locked(
            &mut guard,
            tenant_id,
            Some(&updated.application_id),
            Some(&updated.tenant_application_id),
            None,
            None,
            IsolationBoundaryKind::TenantApplication,
            FailureClassification::None,
            updated.recovery_status,
            &format!("installation.{:?}", updated.lifecycle_state).to_ascii_lowercase(),
            if mutated {
                "transitioned"
            } else {
                "idempotent_noop"
            },
            &format!(
                "epoch={} state={}",
                updated.generation_epoch,
                updated.lifecycle_state.as_str()
            ),
        );
        self.persist_locked(&guard);
        Ok((updated, mutated))
    }

    pub(crate) fn get_installation_health_impl(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
    ) -> Result<InstallationHealthReport, FabricError> {
        let inst = self.get_installation_impl(tenant_id, tenant_application_id)?;
        let guard = self.state.read();
        let today = Self::today_key(Utc::now());
        let (daily_runs_used, daily_tokens_used) = guard
            .daily_inst_usage
            .get(&(
                tenant_id.to_string(),
                tenant_application_id.to_string(),
                today,
            ))
            .copied()
            .unwrap_or((0, 0));
        Ok(InstallationHealthReport {
            tenant_application_id: inst.tenant_application_id,
            tenant_id: inst.tenant_id,
            application_id: inst.application_id,
            lifecycle_state: inst.lifecycle_state,
            installed_version: inst.installed_version,
            previous_version: inst.previous_version,
            generation_epoch: inst.generation_epoch,
            active_concurrent_runs: *guard
                .active_inst_runs
                .get(&(tenant_id.to_string(), tenant_application_id.to_string()))
                .unwrap_or(&0),
            queue_depth: 0,
            daily_runs_used,
            daily_tokens_used,
            consecutive_failures: inst.consecutive_failures,
            total_failures: inst.total_failures,
            recovery_attempts: inst.recovery_attempts,
            last_failure_classification: inst.last_failure_classification,
            last_failure_reason: inst.last_failure_reason,
            recovery_status: inst.recovery_status,
            limits: inst.resource_limits,
            updated_at: inst.updated_at,
        })
    }
}
