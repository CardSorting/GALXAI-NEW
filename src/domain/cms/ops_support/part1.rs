// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 1 of `ops_support` (0% I/O).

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
use crate::domain::cms::product_contracts::{
    CatalogFinding, CatalogImportBatch, ProductDomainEvent, ProductProjectionsState,
    SlugHistoryEntry,
};
use crate::domain::cms::product_domain::{
    CategoryRecord, ProductAttributeDefinition, ProductRelationship, SkuMappingHistory,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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
