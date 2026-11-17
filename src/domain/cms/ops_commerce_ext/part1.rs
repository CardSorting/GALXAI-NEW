// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 1 of `ops_commerce_ext` (0% I/O).

use crate::domain::cms::ops_commerce::{
    CmsOrder, CmsShipment, CmsShipmentEvent, OrderLineInput, PaymentStatus, ShipmentStatus,
};
pub use crate::domain::cms::product_domain::CmsProductVariant;
use crate::domain::cms::product_domain::ResolvedConfiguration;
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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
