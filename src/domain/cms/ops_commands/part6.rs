// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 6 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
use crate::domain::cms::ops_commands::part2::*;
use crate::domain::cms::ops_commands::part3::*;
use crate::domain::cms::ops_commands::part4::*;
use crate::domain::cms::ops_commands::part5::*;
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
pub struct ProcessReturnRequest {
    pub status: ReturnStatus,
    #[serde(default)]
    pub approve_refund: bool,
    #[serde(default)]
    pub disposition: Option<ReturnDisposition>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateTaskRequest {
    pub kind: String,
    pub title: String,
    pub target_type: String,
    pub target_id: String,
    #[serde(default)]
    pub assigned_to_user_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ResolveTaskRequest {
    pub status: TaskStatus,
    #[serde(default)]
    pub resolution_note: Option<String>,
}
