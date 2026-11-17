// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 4 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
use crate::domain::cms::ops_commands::part2::*;
use crate::domain::cms::ops_commands::part3::*;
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

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct FulfillOrderRequest {
    pub carrier: String,
    pub tracking_number: String,
    #[serde(default)]
    pub items: Vec<OrderLineInput>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IssueRefundRequest {
    pub amount_cents: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateTicketRequest {
    #[serde(default)]
    pub customer_id: Option<String>,
    #[serde(default)]
    pub order_id: Option<String>,
    #[serde(default)]
    pub shipment_id: Option<String>,
    #[serde(default)]
    pub product_id: Option<String>,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub priority: Option<TicketPriority>,
}
