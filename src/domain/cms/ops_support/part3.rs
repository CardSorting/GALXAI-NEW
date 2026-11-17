// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 3 of `ops_support` (0% I/O).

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
