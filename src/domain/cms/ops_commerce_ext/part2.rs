// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 2 of `ops_commerce_ext` (0% I/O).

use crate::domain::cms::ops_commerce::{
    CmsOrder, CmsShipment, CmsShipmentEvent, OrderLineInput, PaymentStatus, ShipmentStatus,
};
use crate::domain::cms::ops_commerce_ext::part1::*;
pub use crate::domain::cms::product_domain::CmsProductVariant;
use crate::domain::cms::product_domain::ResolvedConfiguration;
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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
