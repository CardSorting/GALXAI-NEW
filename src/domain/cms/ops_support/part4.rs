// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 4 of `ops_support` (0% I/O).

use crate::domain::cms::ops_auth::{
    permissions_for_role, AccountKind, AuditRecord, CmsPermission, CmsRole, PortalUser,
};
use crate::domain::cms::ops_commerce::{
    CmsCustomer, CmsEmailRecord, CmsOrder, CmsPayment, CmsProduct, CmsRefund, CmsShipment,
    CmsSupplier, CmsWarehouse, InventoryLevel, InventoryMovement, OrderLineInput, PaymentStatus,
    StockReservation,
};
use crate::domain::cms::ops_commerce_ext::{
    CmsCart, CmsCheckoutSession, CmsPaymentAttempt, CmsPromotion, OperationalException,
    ReturnDisposition,
};
use crate::domain::cms::ops_support::part1::*;
use crate::domain::cms::ops_support::part2::*;
use crate::domain::cms::ops_support::part3::*;
use crate::domain::cms::product_contracts::{
    CatalogFinding, CatalogImportBatch, ProductDomainEvent, ProductProjectionsState,
    SlugHistoryEntry,
};
use crate::domain::cms::product_domain::{
    CategoryRecord, ProductAttributeDefinition, ProductRelationship, SkuMappingHistory,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub public_slug: Option<String>,
    #[serde(default)]
    pub site_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_url: Option<String>,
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
    #[serde(default)]
    pub email_messages: Vec<CmsEmailRecord>,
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
