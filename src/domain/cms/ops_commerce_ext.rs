// [LAYER: DOMAIN]
//! Commission 17 Enterprise Commerce extensions: Cart, Checkout, Promotions,
//! Product Variants, Payment Attempts, Fulfillment/Shipment Lifecycles,
//! Return Dispositions, Operational Exceptions, and Pure Business Policy Rules (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::ops_commerce::{CmsOrder, CmsShipment, OrderLineInput, PaymentStatus};
pub use crate::domain::cms::product_domain::CmsProductVariant;
use crate::domain::cms::product_domain::ResolvedConfiguration;
use crate::domain::FabricError;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductLifecycleStatus {
    Draft,
    #[default]
    Active,
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromotionKind {
    PercentBps,
    FixedCents,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsPromotion {
    pub promo_id: String,
    pub code: String,
    pub kind: PromotionKind,
    pub value: i64,
    #[serde(default)]
    pub min_order_cents: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_discount_cents: Option<i64>,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_limit: Option<u32>,
    #[serde(default)]
    pub used_count: u32,
    pub created_at: DateTime<Utc>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CartStatus {
    #[default]
    Active,
    CheckedOut,
    Abandoned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsCartItem {
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub sku: String,
    pub title: String,
    pub unit_price_cents: i64,
    pub quantity: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storefront_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_snapshot: Option<ResolvedConfiguration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_evaluated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsCart {
    pub cart_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest_token_hash: Option<String>,
    #[serde(default)]
    pub items: Vec<CmsCartItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub subtotal_cents: i64,
    #[serde(default)]
    pub item_count: i64,
    #[serde(default)]
    pub estimated_tax_cents: i64,
    #[serde(default)]
    pub estimated_total_cents: i64,
    #[serde(default)]
    pub status: CartStatus,
    pub updated_at: DateTime<Utc>,
}

impl CmsCart {
    /// Recomputes authoritative subtotal, item count, and default estimated tax/total from line items.
    pub fn recompute_totals(&mut self) {
        self.subtotal_cents = self.items.iter().fold(0i64, |acc, item| {
            acc.saturating_add(item.unit_price_cents.saturating_mul(item.quantity.max(0)))
        });
        self.item_count = self
            .items
            .iter()
            .fold(0i64, |acc, item| acc.saturating_add(item.quantity.max(0)));
        self.estimated_tax_cents = if self.subtotal_cents > 0 {
            self.subtotal_cents.saturating_mul(825).saturating_add(5000) / 10_000
        } else {
            0
        };
        self.estimated_total_cents = self.subtotal_cents.saturating_add(self.estimated_tax_cents);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckoutStatus {
    #[default]
    Open,
    PaymentPending,
    Completed,
    Failed,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsCheckoutSession {
    pub checkout_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cart_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_id: Option<String>,
    pub idempotency_key: String,
    pub payment_status: PaymentStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    pub policy_version: String,
    pub total_cents: i64,
    pub status: CheckoutStatus,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsPaymentAttempt {
    pub attempt_id: String,
    pub order_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    pub provider_ref: String,
    pub amount_cents: i64,
    pub status: PaymentStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FulfillmentStatus {
    #[default]
    Pending,
    Picking,
    Packed,
    PartiallyFulfilled,
    Fulfilled,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShipmentStatus {
    #[default]
    LabelCreated,
    InTransit,
    OutForDelivery,
    Delivered,
    Exception,
    Returned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsShipmentEvent {
    pub event_id: String,
    pub status: ShipmentStatus,
    pub detail: String,
    pub occurred_at: DateTime<Utc>,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReturnDisposition {
    Restock,
    WriteOffDamaged,
    Quarantine,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExceptionStatus {
    #[default]
    Open,
    Investigating,
    Escalated,
    Resolved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationalException {
    pub exception_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub category: String,
    pub severity: String,
    pub detected_at: DateTime<Utc>,
    #[serde(default)]
    pub attempt_history: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_user_id: Option<String>,
    pub required_action: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub status: ExceptionStatus,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution_note: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// Evaluates and computes integer-cent discount for a promotion code under server policy.
pub fn calculate_promo_discount_cents(
    promo: &CmsPromotion,
    subtotal_cents: i64,
    now: DateTime<Utc>,
) -> Result<i64, FabricError> {
    if !promo.active {
        return Err(FabricError::BadRequest(format!(
            "promotion '{}' is inactive",
            promo.code
        )));
    }
    if promo.expires_at.is_some_and(|exp| exp <= now) {
        return Err(FabricError::BadRequest(format!(
            "promotion '{}' has expired",
            promo.code
        )));
    }
    if promo.usage_limit.is_some_and(|lim| promo.used_count >= lim) {
        return Err(FabricError::BadRequest(format!(
            "promotion '{}' reached its usage limit",
            promo.code
        )));
    }
    if subtotal_cents < promo.min_order_cents {
        return Err(FabricError::BadRequest(format!(
            "order subtotal {} is below promotion minimum {}",
            subtotal_cents, promo.min_order_cents
        )));
    }
    let raw = match promo.kind {
        PromotionKind::PercentBps => subtotal_cents
            .checked_mul(promo.value.clamp(0, 10_000))
            .and_then(|v| v.checked_add(5_000))
            .map(|v| v / 10_000)
            .ok_or_else(|| FabricError::BadRequest("promotion discount overflow".to_string()))?,
        PromotionKind::FixedCents => promo.value.max(0),
    };
    let capped = match promo.max_discount_cents {
        Some(cap) => raw.min(cap.max(0)),
        None => raw,
    };
    Ok(capped.min(subtotal_cents).max(0))
}

/// Calculates deterministic proportional refund in cents for selected return items,
/// accounting for order-level discount and tax ratios from the original order snapshot.
pub fn allocate_partial_return_refund_cents(
    order: &CmsOrder,
    return_items: &[OrderLineInput],
) -> Result<i64, FabricError> {
    if return_items.is_empty() {
        return Err(FabricError::BadRequest(
            "partial return must specify at least one item".to_string(),
        ));
    }
    if order.subtotal_cents <= 0 {
        return Ok(0);
    }
    let mut returned_gross: i64 = 0;
    for ri in return_items {
        if ri.quantity <= 0 {
            return Err(FabricError::BadRequest(
                "return quantity must be positive".to_string(),
            ));
        }
        let line = order
            .items
            .iter()
            .find(|li| {
                li.product_id == ri.product_id
                    && (ri.variant_id.is_none() || li.variant_id == ri.variant_id)
            })
            .ok_or_else(|| {
                FabricError::BadRequest(format!(
                    "product '{}' (variant {:?}) is not part of order '{}'",
                    ri.product_id, ri.variant_id, order.order_id
                ))
            })?;
        if ri.quantity > line.quantity {
            return Err(FabricError::BadRequest(format!(
                "cannot return {} units of '{}' (ordered {})",
                ri.quantity, ri.product_id, line.quantity
            )));
        }
        returned_gross = returned_gross
            .checked_add(line.unit_price_cents.saturating_mul(ri.quantity))
            .ok_or_else(|| FabricError::BadRequest("return gross overflow".to_string()))?;
    }
    let net_paid_merch = (order.total_cents - order.shipping_cents).max(0);
    let proportional = (returned_gross as i128)
        .checked_mul(net_paid_merch as i128)
        .and_then(|v| v.checked_add((order.subtotal_cents as i128) / 2))
        .map(|v| (v / order.subtotal_cents as i128) as i64)
        .ok_or_else(|| FabricError::BadRequest("return allocation overflow".to_string()))?;
    Ok(proportional.min(order.total_cents).max(0))
}

/// Applies a carrier tracking event idempotently (`event_id` deduplication) and detects
/// contradictory status sequences (e.g. `Delivered` after `Exception` or vice-versa).
pub fn apply_carrier_tracking_event(
    shipment: &mut CmsShipment,
    ev: CmsShipmentEvent,
) -> Option<String> {
    if shipment.events.iter().any(|e| e.event_id == ev.event_id) {
        return None;
    }
    let prev = shipment.shipment_status;
    let next = ev.status;
    let conflict = match (prev, next) {
        (ShipmentStatus::Exception, ShipmentStatus::Delivered) => Some(format!(
            "carrier reported Delivered after earlier shipment Exception on '{}'",
            shipment.shipment_id
        )),
        (ShipmentStatus::Delivered, ShipmentStatus::Exception) => Some(format!(
            "carrier reported Exception after earlier Delivered confirmation on '{}'",
            shipment.shipment_id
        )),
        _ => None,
    };
    shipment.events.push(ev);
    shipment.events.sort_by_key(|e| e.occurred_at);
    if let Some(latest) = shipment.events.last() {
        shipment.shipment_status = latest.status;
        shipment.status = match latest.status {
            ShipmentStatus::LabelCreated => "label_created",
            ShipmentStatus::InTransit => "in_transit",
            ShipmentStatus::OutForDelivery => "out_for_delivery",
            ShipmentStatus::Delivered => "delivered",
            ShipmentStatus::Exception => "exception",
            ShipmentStatus::Returned => "returned",
        }
        .to_string();
    }
    if conflict.is_some() {
        shipment.shipment_status = ShipmentStatus::Exception;
        shipment.status = "exception".to_string();
    }
    conflict
}
