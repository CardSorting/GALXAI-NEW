// [LAYER: DOMAIN]
//! RBAC separation between Customer CMS users and Admin/Staff operators (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::FabricError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Customer,
    Staff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CmsRole {
    SiteOwner,
    OpsAdmin,
    CommerceManager,
    SupportAgent,
    WarehouseOperator,
    AuditorReadonly,
    CustomerStandard,
    CustomerVip,
}

impl CmsRole {
    pub fn account_kind(self) -> AccountKind {
        match self {
            Self::CustomerStandard | Self::CustomerVip => AccountKind::Customer,
            Self::SiteOwner
            | Self::OpsAdmin
            | Self::CommerceManager
            | Self::SupportAgent
            | Self::WarehouseOperator
            | Self::AuditorReadonly => AccountKind::Staff,
        }
    }

    pub fn is_staff(self) -> bool {
        self.account_kind() == AccountKind::Staff
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SiteOwner => "Site Owner",
            Self::OpsAdmin => "Operations Admin",
            Self::CommerceManager => "Commerce Manager",
            Self::SupportAgent => "Support Agent",
            Self::WarehouseOperator => "Warehouse Operator",
            Self::AuditorReadonly => "Read-Only Auditor",
            Self::CustomerStandard => "Customer Member",
            Self::CustomerVip => "VIP Customer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CmsPermission {
    CustomersRead,
    CustomersWrite,
    CatalogRead,
    CatalogWrite,
    OrdersRead,
    OrdersWrite,
    PaymentsRefund,
    InventoryRead,
    InventoryAdjust,
    FulfillmentShip,
    TicketsRead,
    TicketsWrite,
    TicketsAssign,
    ReturnsApprove,
    TasksWrite,
    UsersRead,
    UsersWrite,
    RolesAssign,
    AuditRead,
    ManagePromotions,
    ResolveExceptions,
}

impl CmsPermission {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CustomersRead => "customers:read",
            Self::CustomersWrite => "customers:write",
            Self::CatalogRead => "catalog:read",
            Self::CatalogWrite => "catalog:write",
            Self::OrdersRead => "orders:read",
            Self::OrdersWrite => "orders:write",
            Self::PaymentsRefund => "payments:refund",
            Self::InventoryRead => "inventory:read",
            Self::InventoryAdjust => "inventory:adjust",
            Self::FulfillmentShip => "fulfillment:ship",
            Self::TicketsRead => "tickets:read",
            Self::TicketsWrite => "tickets:write",
            Self::TicketsAssign => "tickets:assign",
            Self::ReturnsApprove => "returns:approve",
            Self::TasksWrite => "tasks:write",
            Self::UsersRead => "users:read",
            Self::UsersWrite => "users:write",
            Self::RolesAssign => "roles:assign",
            Self::AuditRead => "audit:read",
            Self::ManagePromotions => "promotions:write",
            Self::ResolveExceptions => "exceptions:resolve",
        }
    }
}

const SITE_OWNER_PERMS: &[CmsPermission] = &[
    CmsPermission::CustomersRead,
    CmsPermission::CustomersWrite,
    CmsPermission::CatalogRead,
    CmsPermission::CatalogWrite,
    CmsPermission::OrdersRead,
    CmsPermission::OrdersWrite,
    CmsPermission::PaymentsRefund,
    CmsPermission::InventoryRead,
    CmsPermission::InventoryAdjust,
    CmsPermission::FulfillmentShip,
    CmsPermission::TicketsRead,
    CmsPermission::TicketsWrite,
    CmsPermission::TicketsAssign,
    CmsPermission::ReturnsApprove,
    CmsPermission::TasksWrite,
    CmsPermission::UsersRead,
    CmsPermission::UsersWrite,
    CmsPermission::RolesAssign,
    CmsPermission::AuditRead,
    CmsPermission::ManagePromotions,
    CmsPermission::ResolveExceptions,
];

const OPS_ADMIN_PERMS: &[CmsPermission] = &[
    CmsPermission::CustomersRead,
    CmsPermission::CustomersWrite,
    CmsPermission::CatalogRead,
    CmsPermission::CatalogWrite,
    CmsPermission::OrdersRead,
    CmsPermission::OrdersWrite,
    CmsPermission::PaymentsRefund,
    CmsPermission::InventoryRead,
    CmsPermission::InventoryAdjust,
    CmsPermission::FulfillmentShip,
    CmsPermission::TicketsRead,
    CmsPermission::TicketsWrite,
    CmsPermission::TicketsAssign,
    CmsPermission::ReturnsApprove,
    CmsPermission::TasksWrite,
    CmsPermission::UsersRead,
    CmsPermission::UsersWrite,
    CmsPermission::RolesAssign,
    CmsPermission::AuditRead,
    CmsPermission::ManagePromotions,
    CmsPermission::ResolveExceptions,
];

const COMMERCE_MANAGER_PERMS: &[CmsPermission] = &[
    CmsPermission::CustomersRead,
    CmsPermission::CustomersWrite,
    CmsPermission::CatalogRead,
    CmsPermission::CatalogWrite,
    CmsPermission::OrdersRead,
    CmsPermission::OrdersWrite,
    CmsPermission::PaymentsRefund,
    CmsPermission::InventoryRead,
    CmsPermission::FulfillmentShip,
    CmsPermission::ReturnsApprove,
    CmsPermission::TasksWrite,
    CmsPermission::ManagePromotions,
    CmsPermission::ResolveExceptions,
];

const SUPPORT_AGENT_PERMS: &[CmsPermission] = &[
    CmsPermission::CustomersRead,
    CmsPermission::CatalogRead,
    CmsPermission::OrdersRead,
    CmsPermission::TicketsRead,
    CmsPermission::TicketsWrite,
    CmsPermission::TicketsAssign,
    CmsPermission::TasksWrite,
    CmsPermission::ResolveExceptions,
];

const WAREHOUSE_OPERATOR_PERMS: &[CmsPermission] = &[
    CmsPermission::CatalogRead,
    CmsPermission::OrdersRead,
    CmsPermission::InventoryRead,
    CmsPermission::InventoryAdjust,
    CmsPermission::FulfillmentShip,
    CmsPermission::ReturnsApprove,
    CmsPermission::TasksWrite,
    CmsPermission::ResolveExceptions,
];

const AUDITOR_READONLY_PERMS: &[CmsPermission] = &[
    CmsPermission::CustomersRead,
    CmsPermission::CatalogRead,
    CmsPermission::OrdersRead,
    CmsPermission::InventoryRead,
    CmsPermission::TicketsRead,
    CmsPermission::UsersRead,
    CmsPermission::AuditRead,
];

/// Returns canonical RBAC permissions granted to a given role.
/// Customer CMS user roles receive ZERO administrative permissions.
pub fn permissions_for_role(role: CmsRole) -> &'static [CmsPermission] {
    match role {
        CmsRole::SiteOwner => SITE_OWNER_PERMS,
        CmsRole::OpsAdmin => OPS_ADMIN_PERMS,
        CmsRole::CommerceManager => COMMERCE_MANAGER_PERMS,
        CmsRole::SupportAgent => SUPPORT_AGENT_PERMS,
        CmsRole::WarehouseOperator => WAREHOUSE_OPERATOR_PERMS,
        CmsRole::AuditorReadonly => AUDITOR_READONLY_PERMS,
        CmsRole::CustomerStandard | CmsRole::CustomerVip => &[],
    }
}

pub fn role_has_permission(role: CmsRole, perm: CmsPermission) -> bool {
    permissions_for_role(role).contains(&perm)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserStatus {
    Active,
    Suspended,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortalUser {
    pub user_id: String,
    pub email: String,
    pub display_name: String,
    pub account_kind: AccountKind,
    pub role: CmsRole,
    pub status: UserStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_id: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortalSession {
    pub session_id: String,
    pub token_hash: String,
    pub user_id: String,
    pub account_kind: AccountKind,
    pub role: CmsRole,
    pub expires_at: DateTime<Utc>,
    pub revoked: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutcome {
    Allowed,
    Denied,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    pub event_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_role: Option<CmsRole>,
    pub action: String,
    pub target_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    pub outcome: AuditOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub fn normalize_email(raw: &str) -> Result<String, FabricError> {
    let clean = raw.trim().to_ascii_lowercase();
    if clean.len() < 5
        || clean.len() > 160
        || clean.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(
                    c,
                    ',' | ';' | '<' | '>' | '(' | ')' | '[' | ']' | '\\' | '"' | '\'' | ':'
                )
        })
    {
        return Err(FabricError::BadRequest(
            "valid single email address is required".to_string(),
        ));
    }
    let Some((local, domain)) = clean.split_once('@') else {
        return Err(FabricError::BadRequest(
            "valid email address is required".to_string(),
        ));
    };
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || !domain.contains('.')
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return Err(FabricError::BadRequest(
            "valid email address is required".to_string(),
        ));
    }
    Ok(clean)
}

pub fn validate_display_name(raw: &str) -> Result<String, FabricError> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    if clean.is_empty() {
        return Err(FabricError::BadRequest(
            "display_name must not be empty".to_string(),
        ));
    }
    Ok(clean)
}

/// Validates and bounds free-text notes, reasons, and ticket bodies (strips control chars except newlines).
pub fn normalize_reason(raw: &str, field: &str, max_len: usize) -> Result<String, FabricError> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max_len)
        .collect();
    if clean.is_empty() {
        return Err(FabricError::BadRequest(format!(
            "{field} must not be empty"
        )));
    }
    Ok(clean)
}

/// Enforces strict separation between Customer CMS users and Staff admin roles.
pub fn authorize_staff(user: &PortalUser, perm: CmsPermission) -> Result<(), FabricError> {
    if user.status != UserStatus::Active {
        return Err(FabricError::Forbidden("account is suspended".to_string()));
    }
    if user.account_kind != AccountKind::Staff || !user.role.is_staff() {
        return Err(FabricError::Forbidden(format!(
            "customer account cannot perform admin action '{}'",
            perm.as_str()
        )));
    }
    if !role_has_permission(user.role, perm) {
        return Err(FabricError::Forbidden(format!(
            "role '{}' lacks permission '{}'",
            user.role.label(),
            perm.as_str()
        )));
    }
    Ok(())
}

/// Prevents privilege escalation by non-owners attempting to grant or modify SiteOwner.
pub fn authorize_role_change(
    actor: &PortalUser,
    target: &PortalUser,
    new_role: CmsRole,
) -> Result<(), FabricError> {
    authorize_staff(actor, CmsPermission::RolesAssign)?;
    if (target.role == CmsRole::SiteOwner || new_role == CmsRole::SiteOwner)
        && actor.role != CmsRole::SiteOwner
    {
        return Err(FabricError::Forbidden(
            "only a Site Owner may assign or revoke the Site Owner role".to_string(),
        ));
    }
    if actor.user_id == target.user_id && new_role != actor.role {
        return Err(FabricError::BadRequest(
            "cannot modify your own role while signed in; use another Site Owner".to_string(),
        ));
    }
    Ok(())
}

/// Ensures a `CmsCustomer` profile exists and mirrors VIP/Standard segment when a user holds a customer role.
pub fn sync_customer_profile_on_role_change(
    customers: &mut Vec<crate::domain::cms::ops_commerce::CmsCustomer>,
    user: &mut PortalUser,
    new_role: CmsRole,
    now: DateTime<Utc>,
) {
    if new_role.account_kind() != AccountKind::Customer {
        return;
    }
    let seg = if new_role == CmsRole::CustomerVip {
        "VIP"
    } else {
        "Standard"
    };
    let cid = user.customer_id.clone();
    if let Some(cust) = customers.iter_mut().find(|c| {
        cid.as_deref() == Some(c.customer_id.as_str())
            || c.user_id.as_deref() == Some(user.user_id.as_str())
            || c.email.eq_ignore_ascii_case(&user.email)
    }) {
        cust.user_id = Some(user.user_id.clone());
        cust.segment = seg.to_string();
        cust.updated_at = now;
        user.customer_id = Some(cust.customer_id.clone());
    } else {
        let new_cid = format!("cust_{}", uuid::Uuid::new_v4().simple());
        customers.push(crate::domain::cms::ops_commerce::CmsCustomer {
            customer_id: new_cid.clone(),
            user_id: Some(user.user_id.clone()),
            email: user.email.clone(),
            name: user.display_name.clone(),
            segment: seg.to_string(),
            status: "active".to_string(),
            addresses: Vec::new(),
            internal_notes: Vec::new(),
            created_at: now,
            updated_at: now,
        });
        user.customer_id = Some(new_cid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_user(role: CmsRole) -> PortalUser {
        PortalUser {
            user_id: "usr_1".to_string(),
            email: "user@example.com".to_string(),
            display_name: "Sample".to_string(),
            account_kind: role.account_kind(),
            role,
            status: UserStatus::Active,
            team: None,
            customer_id: None,
            created_at: Utc::now(),
            last_login_at: None,
        }
    }

    #[test]
    fn strict_customer_vs_admin_role_isolation() {
        let customer = sample_user(CmsRole::CustomerStandard);
        assert_eq!(customer.account_kind, AccountKind::Customer);
        assert!(authorize_staff(&customer, CmsPermission::CustomersRead).is_err());
        assert!(authorize_staff(&customer, CmsPermission::OrdersWrite).is_err());

        let support = sample_user(CmsRole::SupportAgent);
        assert!(authorize_staff(&support, CmsPermission::TicketsWrite).is_ok());
        assert!(authorize_staff(&support, CmsPermission::InventoryAdjust).is_err());
        assert!(authorize_staff(&support, CmsPermission::RolesAssign).is_err());

        let warehouse = sample_user(CmsRole::WarehouseOperator);
        assert!(authorize_staff(&warehouse, CmsPermission::InventoryAdjust).is_ok());
        assert!(authorize_staff(&warehouse, CmsPermission::FulfillmentShip).is_ok());
        assert!(authorize_staff(&warehouse, CmsPermission::PaymentsRefund).is_err());

        let ops_admin = sample_user(CmsRole::OpsAdmin);
        let owner = sample_user(CmsRole::SiteOwner);
        assert!(authorize_role_change(&ops_admin, &owner, CmsRole::SupportAgent).is_err());
    }
}
