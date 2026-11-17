// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 5 of `ops_commerce` (0% I/O).

use crate::domain::cms::ops_commerce::part0::*;
use crate::domain::cms::ops_commerce::part1::*;
use crate::domain::cms::ops_commerce::part2::*;
use crate::domain::cms::ops_commerce::part3::*;
use crate::domain::cms::ops_commerce::part4::*;
use crate::domain::cms::product_contracts::PriceBookEntry;
use crate::domain::cms::product_domain::{
    CmsProductVariant, ProductConfigSchema, ProductContent, ProductPublicationVersion,
    PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    pub tracking_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest_token_hash: Option<String>,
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
