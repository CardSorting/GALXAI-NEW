// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 2 of `ops_support` (0% I/O).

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
