// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 5 of `ops_support` (0% I/O).

use crate::domain::cms::ops_auth::{
    permissions_for_role, AccountKind, AuditRecord, CmsPermission, CmsRole, PortalUser,
};
use crate::domain::cms::ops_commerce::{
    CmsCustomer, CmsOrder, CmsPayment, CmsProduct, CmsRefund, CmsShipment, CmsSupplier,
    CmsWarehouse, InventoryLevel, InventoryMovement, OrderLineInput, PaymentStatus,
    StockReservation,
};
use crate::domain::cms::ops_commerce_ext::{
    CmsCart, CmsCheckoutSession, CmsPaymentAttempt, CmsPromotion, OperationalException,
    ReturnDisposition,
};
use crate::domain::cms::ops_support::part1::*;
use crate::domain::cms::ops_support::part2::*;
use crate::domain::cms::ops_support::part3::*;
use crate::domain::cms::ops_support::part4::*;
use crate::domain::cms::product_contracts::{
    CatalogFinding, CatalogImportBatch, ProductDomainEvent, ProductProjectionsState,
    SlugHistoryEntry,
};
use crate::domain::cms::product_domain::{
    CategoryRecord, ProductAttributeDefinition, ProductRelationship, SkuMappingHistory,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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

pub fn redact_product_drafts(product: &CmsProduct) -> CmsProduct {
    let mut clean = product.clone();
    clean.draft_content = None;
    clean.publication_history.clear();
    clean.field_owners.clear();
    if let Some(ref snap) = clean.published_snapshot {
        clean.title = snap.content.title.clone();
        clean.slug = snap.slug.clone();
        clean.price_cents = snap.price_cents;
        clean.currency = snap.currency.clone();
        clean.variants = snap.variants.clone();
        clean.storefront_visibility = snap.storefront_visibility.clone();
    }
    clean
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
        let total_rev: i64 = own_payments
            .iter()
            .filter(|p| {
                matches!(
                    p.status,
                    PaymentStatus::Captured
                        | PaymentStatus::PartiallyRefunded
                        | PaymentStatus::Refunded
                )
            })
            .fold(0i64, |acc, p| acc.saturating_add(p.amount_cents));
        let total_ref: i64 = own_refunds
            .iter()
            .fold(0i64, |acc, r| acc.saturating_add(r.amount_cents));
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
                active_promotions: 0,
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
                    .map(redact_product_drafts)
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
            promotions: Vec::new(),
            payment_attempts: Vec::new(),
            checkouts: Vec::new(),
            exceptions: Vec::new(),
        };
    }

    let total_rev: i64 = state
        .payments
        .iter()
        .filter(|p| {
            matches!(
                p.status,
                PaymentStatus::Captured
                    | PaymentStatus::PartiallyRefunded
                    | PaymentStatus::Refunded
            )
        })
        .fold(0i64, |acc, p| acc.saturating_add(p.amount_cents));
    let total_ref: i64 = state
        .refunds
        .iter()
        .fold(0i64, |acc, r| acc.saturating_add(r.amount_cents));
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
        products: if has(CmsPermission::CatalogWrite) {
            state.products.clone()
        } else if has(CmsPermission::CatalogRead) {
            state.products.iter().map(redact_product_drafts).collect()
        } else {
            let now = chrono::Utc::now();
            state
                .products
                .iter()
                .filter(|p| {
                    p.active
                        && p.publish_state
                            .is_customer_visible(p.scheduled_publish_at, now)
                })
                .map(redact_product_drafts)
                .collect()
        },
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
        tasks: if has(CmsPermission::TasksWrite)
            || has(CmsPermission::OrdersRead)
            || has(CmsPermission::AuditRead)
        {
            state.tasks.clone()
        } else {
            Vec::new()
        },
        users: if has(CmsPermission::UsersRead) {
            state.users.clone()
        } else {
            vec![viewer.clone()]
        },
        activities: if has(CmsPermission::AuditRead)
            || has(CmsPermission::OrdersRead)
            || has(CmsPermission::TicketsRead)
        {
            state.activities.clone()
        } else {
            Vec::new()
        },
        audit_logs: if has(CmsPermission::AuditRead) {
            state.audit_logs.clone()
        } else {
            Vec::new()
        },
        promotions: if has(CmsPermission::ManagePromotions)
            || has(CmsPermission::OrdersRead)
            || has(CmsPermission::AuditRead)
        {
            state.promotions.clone()
        } else {
            Vec::new()
        },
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
