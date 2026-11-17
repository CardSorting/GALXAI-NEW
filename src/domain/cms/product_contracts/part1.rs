// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 1 of `product_contracts` (0% I/O).

use crate::domain::cms::product_domain::{
    ProductRelationshipKind, PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceBookEntry {
    pub price_book_id: String,
    pub storefront_id: String,
    pub market: String,
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment: Option<String>,
    pub unit_price_cents: i64,
    #[serde(default)]
    pub priority: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OfferResolutionContext {
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    #[serde(default = "default_storefront")]
    pub storefront_id: String,
    #[serde(default = "default_market")]
    pub market: String,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_segment: Option<String>,
    #[serde(default = "default_one")]
    pub quantity: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub selections: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cart_subtotal_cents: Option<i64>,
}

fn default_storefront() -> String {
    "default".to_string()
}

fn default_market() -> String {
    "US".to_string()
}

fn default_currency() -> String {
    "USD".to_string()
}

fn default_one() -> i64 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedOffer {
    pub offer_key: String,
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub variant_sku: String,
    pub variant_version: u32,
    pub storefront_id: String,
    pub market: String,
    pub currency: String,
    pub unit_price_cents: i64,
    pub price_basis: String,
    pub tax_treatment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    pub promo_discount_cents: i64,
    pub available_qty: i64,
    pub availability_confirmed: bool,
    pub min_qty: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_qty: Option<i64>,
    pub policy_version: String,
    pub product_version: u32,
    pub source_version: u64,
    pub eligible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ineligible_reason: Option<String>,
    pub evaluated_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_snapshot: Option<ResolvedConfiguration>,
}
