// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 3 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
use crate::domain::cms::ops_commands::part2::*;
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
pub struct AdjustInventoryRequest {
    pub product_id: String,
    #[serde(default)]
    pub warehouse_id: Option<String>,
    pub delta: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreateOrderRequest {
    #[serde(default)]
    pub customer_id: Option<String>,
    #[serde(default)]
    pub warehouse_id: Option<String>,
    pub items: Vec<OrderLineInput>,
    #[serde(default)]
    pub discount_cents: Option<i64>,
    #[serde(default)]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub tax_bps: Option<i64>,
    #[serde(default)]
    pub shipping_cents: Option<i64>,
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
pub struct TransitionOrderRequest {
    pub status: OrderStatus,
}
