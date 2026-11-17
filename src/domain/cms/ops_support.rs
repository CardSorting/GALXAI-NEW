// [LAYER: DOMAIN]
//! Support Tickets, Returns, Operational Tasks/Approvals, and Unified Site State (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::ops_auth::{
    permissions_for_role, AccountKind, AuditRecord, CmsPermission, CmsRole, PortalUser,
};
use crate::domain::cms::ops_commerce::{
    CmsCustomer, CmsOrder, CmsPayment, CmsProduct, CmsRefund, CmsShipment, CmsSupplier,
    CmsWarehouse, InventoryLevel, InventoryMovement, OrderLineInput, StockReservation,
};
use crate::domain::cms::ops_commerce_ext::{
    CmsCart, CmsCheckoutSession, CmsPaymentAttempt, CmsPromotion, OperationalException,
    ReturnDisposition,
};
use crate::domain::cms::product_contracts::{
    CatalogFinding, CatalogImportBatch, ProductDomainEvent, ProductProjectionsState,
    SlugHistoryEntry,
};
use crate::domain::cms::product_domain::{
    CategoryRecord, ProductAttributeDefinition, ProductRelationship, SkuMappingHistory,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TicketPriority {
    Low,
    Normal,
    High,
    Urgent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TicketStatus {
    Open,
    InProgress,
    WaitingCustomer,
    Resolved,
    Closed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketMessage {
    pub message_id: String,
    pub author_user_id: String,
    pub author_name: String,
    pub author_role: CmsRole,
    pub is_internal: bool,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsTicket {
    pub ticket_id: String,
    pub customer_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shipment_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_id: Option<String>,
    pub subject: String,
    pub priority: TicketPriority,
    pub status: TicketStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee_user_id: Option<String>,
    pub sla_due_at: DateTime<Utc>,
    #[serde(default)]
    pub messages: Vec<TicketMessage>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl CmsTicket {
    /// Returns a customer-safe copy stripping internal staff notes.
    pub fn customer_visible_clone(&self) -> Self {
        let mut copy = self.clone();
        copy.messages.retain(|m| !m.is_internal);
        copy
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReturnStatus {
    Requested,
    Approved,
    Rejected,
    Received,
    Refunded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsReturnRequest {
    pub return_id: String,
    pub order_id: String,
    pub customer_id: String,
    pub reason: String,
    pub refund_amount_cents: i64,
    pub restock: bool,
    #[serde(default)]
    pub items: Vec<OrderLineInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<ReturnDisposition>,
    pub status: ReturnStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Open,
    Approved,
    Rejected,
    Completed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsTaskApproval {
    pub task_id: String,
    pub kind: String,
    pub title: String,
    pub target_type: String,
    pub target_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_to_user_id: Option<String>,
    pub status: TaskStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution_note: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityEvent {
    pub event_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_user_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Tracks failed authentication attempts per email to block credential brute-forcing.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoginFailureRecord {
    pub count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_until: Option<DateTime<Utc>>,
}

/// Persisted per-site operational state uniting all five Commission 16 domains + Auth/RBAC.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpsSiteState {
    pub slug: String,
    pub app_id: String,
    #[serde(default)]
    pub state_version: u64,
    #[serde(default)]
    pub seeded_defaults: bool,
    #[serde(default)]
    pub users: Vec<PortalUser>,
    #[serde(default)]
    pub password_hashes: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub login_failures: std::collections::BTreeMap<String, LoginFailureRecord>,
    #[serde(default)]
    pub sessions: Vec<crate::domain::cms::ops_auth::PortalSession>,
    #[serde(default)]
    pub customers: Vec<CmsCustomer>,
    #[serde(default)]
    pub suppliers: Vec<CmsSupplier>,
    #[serde(default)]
    pub products: Vec<CmsProduct>,
    #[serde(default)]
    pub warehouses: Vec<CmsWarehouse>,
    #[serde(default)]
    pub inventory: Vec<InventoryLevel>,
    #[serde(default)]
    pub movements: Vec<InventoryMovement>,
    #[serde(default)]
    pub reservations: Vec<StockReservation>,
    #[serde(default)]
    pub orders: Vec<CmsOrder>,
    #[serde(default)]
    pub payments: Vec<CmsPayment>,
    #[serde(default)]
    pub refunds: Vec<CmsRefund>,
    #[serde(default)]
    pub shipments: Vec<CmsShipment>,
    #[serde(default)]
    pub tickets: Vec<CmsTicket>,
    #[serde(default)]
    pub returns: Vec<CmsReturnRequest>,
    #[serde(default)]
    pub tasks: Vec<CmsTaskApproval>,
    #[serde(default)]
    pub activities: Vec<ActivityEvent>,
    #[serde(default)]
    pub audit_logs: Vec<AuditRecord>,
    #[serde(default)]
    pub carts: Vec<CmsCart>,
    #[serde(default)]
    pub checkouts: Vec<CmsCheckoutSession>,
    #[serde(default)]
    pub promotions: Vec<CmsPromotion>,
    #[serde(default)]
    pub payment_attempts: Vec<CmsPaymentAttempt>,
    #[serde(default)]
    pub exceptions: Vec<OperationalException>,
    #[serde(default)]
    pub processed_event_ids: Vec<String>,
    #[serde(default = "default_policy_version")]
    pub policy_version: String,
    #[serde(default)]
    pub attribute_definitions: Vec<ProductAttributeDefinition>,
    #[serde(default)]
    pub categories: Vec<CategoryRecord>,
    #[serde(default)]
    pub slug_registry: Vec<SlugHistoryEntry>,
    #[serde(default)]
    pub product_relationships: Vec<ProductRelationship>,
    #[serde(default)]
    pub product_events: Vec<ProductDomainEvent>,
    #[serde(default)]
    pub product_projections: ProductProjectionsState,
    #[serde(default)]
    pub import_batches: Vec<CatalogImportBatch>,
    #[serde(default)]
    pub catalog_findings: Vec<CatalogFinding>,
    #[serde(default)]
    pub sku_history: Vec<SkuMappingHistory>,
}

fn default_policy_version() -> String {
    "c17.v1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSessionView {
    pub token: String,
    pub user: PortalUser,
    pub permissions: Vec<String>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpsOverviewCounters {
    pub total_customers: usize,
    pub total_orders: usize,
    pub total_revenue_cents: i64,
    pub total_refunded_cents: i64,
    pub open_tickets: usize,
    pub pending_returns: usize,
    pub open_tasks: usize,
    pub staff_count: usize,
    pub customer_user_count: usize,
    #[serde(default)]
    pub open_exceptions: usize,
    #[serde(default)]
    pub active_promotions: usize,
}

/// Role-filtered operations snapshot returned to authenticated Portal or Admin UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpsWorkspaceSnapshot {
    pub slug: String,
    pub app_id: String,
    #[serde(default)]
    pub state_version: u64,
    #[serde(default)]
    pub policy_version: String,
    pub viewer: PortalUser,
    pub viewer_permissions: Vec<String>,
    pub counters: OpsOverviewCounters,
    pub customers: Vec<CmsCustomer>,
    pub suppliers: Vec<CmsSupplier>,
    pub products: Vec<CmsProduct>,
    pub warehouses: Vec<CmsWarehouse>,
    pub inventory: Vec<InventoryLevel>,
    pub movements: Vec<InventoryMovement>,
    pub orders: Vec<CmsOrder>,
    pub payments: Vec<CmsPayment>,
    pub refunds: Vec<CmsRefund>,
    pub shipments: Vec<CmsShipment>,
    pub tickets: Vec<CmsTicket>,
    pub returns: Vec<CmsReturnRequest>,
    pub tasks: Vec<CmsTaskApproval>,
    pub users: Vec<PortalUser>,
    pub activities: Vec<ActivityEvent>,
    pub audit_logs: Vec<AuditRecord>,
    #[serde(default)]
    pub promotions: Vec<CmsPromotion>,
    #[serde(default)]
    pub payment_attempts: Vec<CmsPaymentAttempt>,
    #[serde(default)]
    pub checkouts: Vec<CmsCheckoutSession>,
    #[serde(default)]
    pub exceptions: Vec<OperationalException>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerDetailView {
    pub customer: CmsCustomer,
    pub orders: Vec<CmsOrder>,
    pub payments: Vec<CmsPayment>,
    pub refunds: Vec<CmsRefund>,
    pub shipments: Vec<CmsShipment>,
    pub tickets: Vec<CmsTicket>,
    pub returns: Vec<CmsReturnRequest>,
}

/// Builds a strictly scoped snapshot separating Customer CMS users from Staff RBAC roles.
pub fn build_scoped_snapshot(state: &OpsSiteState, viewer: &PortalUser) -> OpsWorkspaceSnapshot {
    let perms: Vec<String> = permissions_for_role(viewer.role)
        .iter()
        .map(|p| p.as_str().to_string())
        .collect();
    let has = |p: CmsPermission| permissions_for_role(viewer.role).contains(&p);

    if viewer.account_kind == AccountKind::Customer {
        let cust_id = viewer.customer_id.as_deref().unwrap_or("");
        let own_customers: Vec<CmsCustomer> = state
            .customers
            .iter()
            .filter(|c| c.customer_id == cust_id || c.user_id.as_deref() == Some(&viewer.user_id))
            .map(|c| {
                let mut copy = c.clone();
                copy.internal_notes.clear();
                copy
            })
            .collect();
        let own_orders: Vec<CmsOrder> = state
            .orders
            .iter()
            .filter(|o| o.customer_id == cust_id)
            .cloned()
            .collect();
        let own_payments: Vec<CmsPayment> = state
            .payments
            .iter()
            .filter(|p| p.customer_id == cust_id)
            .cloned()
            .collect();
        let own_order_ids: Vec<&str> = own_orders.iter().map(|o| o.order_id.as_str()).collect();
        let own_refunds: Vec<CmsRefund> = state
            .refunds
            .iter()
            .filter(|r| own_order_ids.contains(&r.order_id.as_str()))
            .cloned()
            .collect();
        let own_shipments: Vec<CmsShipment> = state
            .shipments
            .iter()
            .filter(|s| s.customer_id == cust_id)
            .cloned()
            .collect();
        let own_tickets: Vec<CmsTicket> = state
            .tickets
            .iter()
            .filter(|t| t.customer_id == cust_id)
            .map(CmsTicket::customer_visible_clone)
            .collect();
        let own_returns: Vec<CmsReturnRequest> = state
            .returns
            .iter()
            .filter(|r| r.customer_id == cust_id)
            .cloned()
            .collect();
        let total_rev: i64 = own_payments.iter().map(|p| p.amount_cents).sum();
        let total_ref: i64 = own_refunds.iter().map(|r| r.amount_cents).sum();
        return OpsWorkspaceSnapshot {
            slug: state.slug.clone(),
            app_id: state.app_id.clone(),
            state_version: state.state_version,
            policy_version: state.policy_version.clone(),
            viewer: viewer.clone(),
            viewer_permissions: perms,
            counters: OpsOverviewCounters {
                total_customers: own_customers.len(),
                total_orders: own_orders.len(),
                total_revenue_cents: total_rev,
                total_refunded_cents: total_ref,
                open_tickets: own_tickets
                    .iter()
                    .filter(|t| !matches!(t.status, TicketStatus::Resolved | TicketStatus::Closed))
                    .count(),
                pending_returns: own_returns
                    .iter()
                    .filter(|r| r.status == ReturnStatus::Requested)
                    .count(),
                open_tasks: 0,
                staff_count: 0,
                customer_user_count: 1,
                open_exceptions: 0,
                active_promotions: state.promotions.iter().filter(|p| p.active).count(),
            },
            customers: own_customers,
            suppliers: Vec::new(),
            products: {
                let now = chrono::Utc::now();
                state
                    .products
                    .iter()
                    .filter(|p| {
                        p.active
                            && p.publish_state
                                .is_customer_visible(p.scheduled_publish_at, now)
                    })
                    .map(|p| {
                        let mut clean = p.clone();
                        clean.draft_content = None;
                        clean
                    })
                    .collect()
            },
            warehouses: Vec::new(),
            inventory: state
                .inventory
                .iter()
                .map(|lvl| InventoryLevel {
                    on_hand: (lvl.on_hand - lvl.damaged - lvl.quarantined).max(0),
                    committed: 0,
                    damaged: 0,
                    quarantined: 0,
                    in_transit: 0,
                    ..lvl.clone()
                })
                .collect(),
            movements: Vec::new(),
            orders: own_orders,
            payments: own_payments,
            refunds: own_refunds,
            shipments: own_shipments,
            tickets: own_tickets,
            returns: own_returns,
            tasks: Vec::new(),
            users: vec![viewer.clone()],
            activities: Vec::new(),
            audit_logs: Vec::new(),
            promotions: state
                .promotions
                .iter()
                .filter(|p| p.active)
                .cloned()
                .collect(),
            payment_attempts: Vec::new(),
            checkouts: Vec::new(),
            exceptions: Vec::new(),
        };
    }

    let total_rev: i64 = state.payments.iter().map(|p| p.amount_cents).sum();
    let total_ref: i64 = state.refunds.iter().map(|r| r.amount_cents).sum();
    OpsWorkspaceSnapshot {
        slug: state.slug.clone(),
        app_id: state.app_id.clone(),
        state_version: state.state_version,
        policy_version: state.policy_version.clone(),
        viewer: viewer.clone(),
        viewer_permissions: perms,
        counters: OpsOverviewCounters {
            total_customers: state.customers.len(),
            total_orders: state.orders.len(),
            total_revenue_cents: total_rev,
            total_refunded_cents: total_ref,
            open_tickets: state
                .tickets
                .iter()
                .filter(|t| !matches!(t.status, TicketStatus::Resolved | TicketStatus::Closed))
                .count(),
            pending_returns: state
                .returns
                .iter()
                .filter(|r| r.status == ReturnStatus::Requested)
                .count(),
            open_tasks: state
                .tasks
                .iter()
                .filter(|t| t.status == TaskStatus::Open)
                .count(),
            staff_count: state.users.iter().filter(|u| u.role.is_staff()).count(),
            customer_user_count: state.users.iter().filter(|u| !u.role.is_staff()).count(),
            open_exceptions: state
                .exceptions
                .iter()
                .filter(|e| {
                    e.status != crate::domain::cms::ops_commerce_ext::ExceptionStatus::Resolved
                })
                .count(),
            active_promotions: state.promotions.iter().filter(|p| p.active).count(),
        },
        customers: if has(CmsPermission::CustomersRead) {
            state.customers.clone()
        } else {
            Vec::new()
        },
        suppliers: if has(CmsPermission::CatalogRead) {
            state.suppliers.clone()
        } else {
            Vec::new()
        },
        products: state.products.clone(),
        warehouses: if has(CmsPermission::InventoryRead) {
            state.warehouses.clone()
        } else {
            Vec::new()
        },
        inventory: if has(CmsPermission::InventoryRead) || has(CmsPermission::CatalogRead) {
            state.inventory.clone()
        } else {
            Vec::new()
        },
        movements: if has(CmsPermission::InventoryRead) {
            state.movements.clone()
        } else {
            Vec::new()
        },
        orders: if has(CmsPermission::OrdersRead) {
            state.orders.clone()
        } else {
            Vec::new()
        },
        payments: if has(CmsPermission::OrdersRead) || has(CmsPermission::PaymentsRefund) {
            state.payments.clone()
        } else {
            Vec::new()
        },
        refunds: if has(CmsPermission::OrdersRead) || has(CmsPermission::PaymentsRefund) {
            state.refunds.clone()
        } else {
            Vec::new()
        },
        shipments: if has(CmsPermission::OrdersRead) || has(CmsPermission::FulfillmentShip) {
            state.shipments.clone()
        } else {
            Vec::new()
        },
        tickets: if has(CmsPermission::TicketsRead) {
            state.tickets.clone()
        } else {
            Vec::new()
        },
        returns: if has(CmsPermission::OrdersRead) || has(CmsPermission::ReturnsApprove) {
            state.returns.clone()
        } else {
            Vec::new()
        },
        tasks: state.tasks.clone(),
        users: if has(CmsPermission::UsersRead) {
            state.users.clone()
        } else {
            vec![viewer.clone()]
        },
        activities: state.activities.clone(),
        audit_logs: if has(CmsPermission::AuditRead) {
            state.audit_logs.clone()
        } else {
            Vec::new()
        },
        promotions: state.promotions.clone(),
        payment_attempts: if has(CmsPermission::OrdersRead) || has(CmsPermission::PaymentsRefund) {
            state.payment_attempts.clone()
        } else {
            Vec::new()
        },
        checkouts: if has(CmsPermission::OrdersRead) {
            state.checkouts.clone()
        } else {
            Vec::new()
        },
        exceptions: if has(CmsPermission::ResolveExceptions)
            || has(CmsPermission::OrdersRead)
            || has(CmsPermission::FulfillmentShip)
        {
            state.exceptions.clone()
        } else {
            Vec::new()
        },
    }
}
