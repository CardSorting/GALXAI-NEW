// [LAYER: DOMAIN]
//! Application registration and installation provisioning DTOs (0% I/O).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::domain::isolation::boundaries::ApplicationResourceBudget;
use crate::domain::isolation::faults::SharedDependencyKind;
use crate::domain::isolation::lifecycle::InstallationResourceLimits;
use crate::domain::shard::{Capability, ProviderKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterApplicationRequest {
    pub application_id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_app_version")]
    pub version: String,
    #[serde(default)]
    pub required_capabilities: BTreeSet<Capability>,
    #[serde(default)]
    pub allowed_providers: BTreeSet<ProviderKind>,
    #[serde(default)]
    pub dependencies: BTreeSet<SharedDependencyKind>,
    #[serde(default)]
    pub resource_budget: Option<ApplicationResourceBudget>,
}

fn default_app_version() -> String {
    "1.0.0".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateInstallationRequest {
    #[serde(default)]
    pub tenant_application_id: Option<String>,
    pub application_id: String,
    #[serde(default)]
    pub linked_cms_app_id: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub config: BTreeMap<String, String>,
    #[serde(default)]
    pub allowed_pool_ids: Vec<String>,
    #[serde(default)]
    pub resource_limits: Option<InstallationResourceLimits>,
    #[serde(default = "default_auto_activate")]
    pub auto_activate: bool,
}

fn default_auto_activate() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateInstallationConfigRequest {
    #[serde(default)]
    pub config: BTreeMap<String, String>,
    #[serde(default)]
    pub allowed_pool_ids: Option<Vec<String>>,
    #[serde(default)]
    pub resource_limits: Option<InstallationResourceLimits>,
}
