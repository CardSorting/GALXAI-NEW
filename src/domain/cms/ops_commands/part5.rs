// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 5 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
use crate::domain::cms::ops_commands::part2::*;
use crate::domain::cms::ops_commands::part3::*;
use crate::domain::cms::ops_commands::part4::*;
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
pub struct AddTicketMessageRequest {
    pub body: String,
    #[serde(default)]
    pub is_internal: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateTicketRequest {
    #[serde(default)]
    pub status: Option<TicketStatus>,
    #[serde(default)]
    pub priority: Option<TicketPriority>,
    #[serde(default)]
    pub assignee_user_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreateReturnRequest {
    pub order_id: String,
    pub reason: String,
    #[serde(default)]
    pub refund_amount_cents: i64,
    #[serde(default)]
    pub restock: bool,
    #[serde(default)]
    pub items: Vec<OrderLineInput>,
}
