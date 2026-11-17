// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 10 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
use crate::domain::cms::ops_commands::part2::*;
use crate::domain::cms::ops_commands::part3::*;
use crate::domain::cms::ops_commands::part4::*;
use crate::domain::cms::ops_commands::part5::*;
use crate::domain::cms::ops_commands::part6::*;
use crate::domain::cms::ops_commands::part7::*;
use crate::domain::cms::ops_commands::part8::*;
use crate::domain::cms::ops_commands::part9::*;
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
pub struct PaymentWebhookRequest {
    pub event_id: String,
    pub order_id: String,
    pub provider_ref: String,
    pub outcome: String,
    #[serde(default)]
    pub amount_cents: Option<i64>,
    #[serde(default)]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RecordShipmentEventRequest {
    #[serde(default)]
    pub event_id: String,
    pub status: ShipmentStatus,
    pub detail: String,
    #[serde(default)]
    pub source: Option<String>,
}

fn default_resolved_exception_status() -> ExceptionStatus {
    ExceptionStatus::Resolved
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ResolveExceptionRequest {
    #[serde(default = "default_resolved_exception_status")]
    pub status: ExceptionStatus,
    pub resolution_note: String,
}
