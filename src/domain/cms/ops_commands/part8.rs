// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 8 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
use crate::domain::cms::ops_commands::part2::*;
use crate::domain::cms::ops_commands::part3::*;
use crate::domain::cms::ops_commands::part4::*;
use crate::domain::cms::ops_commands::part5::*;
use crate::domain::cms::ops_commands::part6::*;
use crate::domain::cms::ops_commands::part7::*;
pub use crate::domain::cms::ops_commerce::OrderLineInput;
use crate::domain::cms::ops_commerce::{
    CustomerAddress, OrderStatus, ProductLifecycleStatus, ShipmentStatus,
};
use crate::domain::cms::ops_commerce_ext::{
    CmsProductVariant, ExceptionStatus, PromotionKind, ReturnDisposition,
};
use crate::domain::cms::ops_support::{ReturnStatus, TaskStatus, TicketPriority, TicketStatus};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateCartItemRequest {
    #[serde(default)]
    pub variant_id: Option<String>,
    pub quantity: i64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CheckoutCartRequest {
    #[serde(default)]
    pub guest_email: Option<String>,
    #[serde(default)]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub storefront_id: Option<String>,
    #[serde(default)]
    pub market: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub expected_offer_keys: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub warehouse_id: Option<String>,
    #[serde(default)]
    pub shipping_cents: Option<i64>,
    #[serde(default)]
    pub tax_bps: Option<i64>,
    #[serde(default)]
    pub shipping_address: Option<CustomerAddress>,
    #[serde(default)]
    pub payment_method: Option<String>,
    #[serde(default)]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub simulate_payment_timeout: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreatePromotionRequest {
    pub code: String,
    pub kind: PromotionKind,
    pub value: i64,
    #[serde(default)]
    pub min_order_cents: Option<i64>,
    #[serde(default)]
    pub max_discount_cents: Option<i64>,
    #[serde(default)]
    pub usage_limit: Option<u32>,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
}
