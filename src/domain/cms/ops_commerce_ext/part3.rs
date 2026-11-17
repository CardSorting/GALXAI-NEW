// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 3 of `ops_commerce_ext` (0% I/O).

use crate::domain::cms::ops_commerce::{
    CmsOrder, CmsShipment, CmsShipmentEvent, OrderLineInput, PaymentStatus, ShipmentStatus,
};
use crate::domain::cms::ops_commerce_ext::part1::*;
use crate::domain::cms::ops_commerce_ext::part2::*;
pub use crate::domain::cms::product_domain::CmsProductVariant;
use crate::domain::cms::product_domain::ResolvedConfiguration;
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReturnDisposition {
    Restock,
    WriteOffDamaged,
    Quarantine,
}
