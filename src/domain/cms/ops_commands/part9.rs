// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 9 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
use crate::domain::cms::ops_commands::part2::*;
use crate::domain::cms::ops_commands::part3::*;
use crate::domain::cms::ops_commands::part4::*;
use crate::domain::cms::ops_commands::part5::*;
use crate::domain::cms::ops_commands::part6::*;
use crate::domain::cms::ops_commands::part7::*;
use crate::domain::cms::ops_commands::part8::*;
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
pub struct ValidatePromoRequest {
    pub code: String,
    pub subtotal_cents: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ValidatePromoResponse {
    pub code: String,
    pub discount_cents: i64,
    pub valid: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TransferInventoryRequest {
    pub product_id: String,
    pub from_warehouse_id: String,
    pub to_warehouse_id: String,
    pub quantity: i64,
    pub reason: String,
}
