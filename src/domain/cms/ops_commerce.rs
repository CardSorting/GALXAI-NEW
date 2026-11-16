// [LAYER: DOMAIN]
//! Relationships, Commerce, Catalog, Order Lifecycle, Inventory, and Fulfillment models (0% I/O).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::ops_commerce_ext::{
    CmsShipmentEvent, FulfillmentStatus, ProductLifecycleStatus, ShipmentStatus,
};
use crate::domain::cms::product_contracts::PriceBookEntry;
use crate::domain::cms::product_domain::{
    CmsProductVariant, ProductConfigSchema, ProductContent, ProductPublicationVersion,
    PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerAddress {
    pub label: String,
    pub line1: String,
    pub city: String,
    pub country: String,
    pub postal_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsCustomer {
    pub customer_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    pub email: String,
    pub name: String,
    pub segment: String,
    pub status: String,
    #[serde(default)]
    pub addresses: Vec<CustomerAddress>,
    #[serde(default)]
    pub internal_notes: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsSupplier {
    pub supplier_id: String,
    pub name: String,
    pub contact_email: String,
    pub lead_time_days: u32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsProduct {
    pub product_id: String,
    pub sku: String,
    pub title: String,
    pub category: String,
    pub price_cents: i64,
    pub currency: String,
    pub active: bool,
    #[serde(default)]
    pub status: ProductLifecycleStatus,
    #[serde(default)]
    pub variants: Vec<CmsProductVariant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_id: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub slug: String,
    #[serde(default = "default_one_u32")]
    pub version: u32,
    #[serde(default = "default_one_u32")]
    pub draft_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_version: Option<u32>,
    #[serde(default)]
    pub publish_state: PublishState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_publish_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_content: Option<ProductContent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_snapshot: Option<ProductPublicationVersion>,
    #[serde(default)]
    pub publication_history: Vec<ProductPublicationVersion>,
    #[serde(default)]
    pub storefront_visibility: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub price_books: Vec<PriceBookEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_schema: Option<ProductConfigSchema>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_into_product_id: Option<String>,
    #[serde(default)]
    pub field_owners: BTreeMap<String, String>,
}

fn default_one_u32() -> u32 {
    1
}

impl Default for CmsProduct {
    fn default() -> Self {
        Self {
            product_id: String::new(),
            sku: String::new(),
            title: String::new(),
            category: "General".to_string(),
            price_cents: 0,
            currency: "USD".to_string(),
            active: true,
            status: ProductLifecycleStatus::Active,
            variants: Vec::new(),
            supplier_id: None,
            created_at: Utc::now(),
            slug: String::new(),
            version: 1,
            draft_version: 1,
            published_version: Some(1),
            publish_state: PublishState::Published,
            scheduled_publish_at: None,
            published_at: None,
            draft_content: None,
            published_snapshot: None,
            publication_history: Vec::new(),
            storefront_visibility: BTreeMap::new(),
            price_books: Vec::new(),
            config_schema: None,
            retired_into_product_id: None,
            field_owners: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsWarehouse {
    pub warehouse_id: String,
    pub code: String,
    pub name: String,
    pub location: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryLevel {
    pub product_id: String,
    pub warehouse_id: String,
    pub on_hand: i64,
    pub reserved: i64,
    #[serde(default)]
    pub committed: i64,
    #[serde(default)]
    pub damaged: i64,
    #[serde(default)]
    pub quarantined: i64,
    #[serde(default)]
    pub in_transit: i64,
    pub updated_at: DateTime<Utc>,
}

impl InventoryLevel {
    pub fn available(&self) -> i64 {
        (self.on_hand - self.reserved - self.damaged - self.quarantined).max(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementKind {
    Restock,
    Reserve,
    Release,
    Fulfill,
    ReturnRestock,
    ManualAdjust,
    TransferOut,
    TransferIn,
    ExpireRelease,
    ReturnWriteOff,
    ReturnQuarantine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryMovement {
    pub movement_id: String,
    pub product_id: String,
    pub warehouse_id: String,
    pub kind: MovementKind,
    pub delta: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_id: Option<String>,
    pub reason: String,
    pub actor_user_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockReservation {
    pub reservation_id: String,
    pub order_id: String,
    pub product_id: String,
    pub warehouse_id: String,
    pub quantity: i64,
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Pending,
    Confirmed,
    Processing,
    Fulfilled,
    Completed,
    Cancelled,
    Refunded,
}

impl OrderStatus {
    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (Self::Pending, Self::Confirmed | Self::Cancelled)
                | (
                    Self::Confirmed,
                    Self::Processing | Self::Fulfilled | Self::Cancelled | Self::Refunded
                )
                | (
                    Self::Processing,
                    Self::Fulfilled | Self::Cancelled | Self::Refunded
                )
                | (Self::Fulfilled, Self::Completed | Self::Refunded)
                | (Self::Completed, Self::Refunded)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Pending,
    Authorized,
    Captured,
    Failed,
    Ambiguous,
    Voided,
    PartiallyRefunded,
    Refunded,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct OrderLineInput {
    pub product_id: String,
    pub quantity: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    #[serde(default)]
    pub selections: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrderLineItem {
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub sku: String,
    pub title: String,
    pub quantity: i64,
    pub unit_price_cents: i64,
    pub line_total_cents: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_snapshot: Option<ResolvedConfiguration>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsOrder {
    pub order_id: String,
    pub customer_id: String,
    pub warehouse_id: String,
    pub items: Vec<OrderLineItem>,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub tax_cents: i64,
    #[serde(default)]
    pub shipping_cents: i64,
    pub total_cents: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub policy_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shipping_address: Option<CustomerAddress>,
    pub status: OrderStatus,
    #[serde(default)]
    pub fulfillment_status: FulfillmentStatus,
    pub payment_status: PaymentStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsPayment {
    pub payment_id: String,
    pub order_id: String,
    pub customer_id: String,
    pub amount_cents: i64,
    pub refunded_cents: i64,
    pub status: PaymentStatus,
    pub method: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsRefund {
    pub refund_id: String,
    pub order_id: String,
    pub payment_id: String,
    pub amount_cents: i64,
    pub reason: String,
    pub approved_by_user_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsShipment {
    pub shipment_id: String,
    pub order_id: String,
    pub customer_id: String,
    pub warehouse_id: String,
    pub carrier: String,
    pub tracking_number: String,
    pub status: String,
    #[serde(default)]
    pub shipment_status: ShipmentStatus,
    #[serde(default)]
    pub shipped_items: Vec<OrderLineItem>,
    #[serde(default)]
    pub events: Vec<CmsShipmentEvent>,
    pub shipped_at: DateTime<Utc>,
}

/// Computes `(subtotal_cents, discount_cents, tax_cents, total_cents)` using integer cents.
pub fn compute_order_totals(
    items: &[OrderLineItem],
    discount_cents: i64,
    tax_bps: i64,
) -> Result<(i64, i64, i64, i64), FabricError> {
    if items.is_empty() {
        return Err(FabricError::BadRequest(
            "order must include at least one item".to_string(),
        ));
    }
    let mut subtotal: i64 = 0;
    for item in items {
        if item.line_total_cents < 0 {
            return Err(FabricError::BadRequest(
                "order line total must be non-negative".to_string(),
            ));
        }
        subtotal = subtotal
            .checked_add(item.line_total_cents)
            .ok_or_else(|| FabricError::BadRequest("order subtotal overflows".to_string()))?;
    }
    if discount_cents < 0 {
        return Err(FabricError::BadRequest(
            "discount_cents must be non-negative".to_string(),
        ));
    }
    if !(0..=5000).contains(&tax_bps) {
        return Err(FabricError::BadRequest(
            "tax_bps must be between 0 and 5000".to_string(),
        ));
    }
    let clamped_discount = discount_cents.min(subtotal);
    let taxable = subtotal - clamped_discount;
    let tax = taxable
        .checked_mul(tax_bps)
        .and_then(|v| v.checked_add(5000))
        .map(|v| v / 10_000)
        .ok_or_else(|| FabricError::BadRequest("order tax calculation overflows".to_string()))?;
    let total = taxable
        .checked_add(tax)
        .ok_or_else(|| FabricError::BadRequest("order total overflows".to_string()))?;
    Ok((subtotal, clamped_discount, tax, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_fsm_and_totals_enforce_invariants() {
        assert!(OrderStatus::Confirmed.can_transition_to(OrderStatus::Fulfilled));
        assert!(!OrderStatus::Cancelled.can_transition_to(OrderStatus::Fulfilled));
        assert!(!OrderStatus::Pending.can_transition_to(OrderStatus::Completed));

        let lines = vec![OrderLineItem {
            product_id: "prod_1".to_string(),
            variant_id: None,
            sku: "SKU-1".to_string(),
            title: "Plan".to_string(),
            quantity: 2,
            unit_price_cents: 2500,
            line_total_cents: 5000,
            ..Default::default()
        }];
        let (sub, disc, tax, total) = compute_order_totals(&lines, 500, 1000).unwrap();
        assert_eq!(sub, 5000);
        assert_eq!(disc, 500);
        assert_eq!(tax, 450);
        assert_eq!(total, 4950);
    }
}
