// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 1 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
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
pub struct RegisterPortalUserRequest {
    pub email: String,
    pub display_name: String,
    pub password: String,
    #[serde(default)]
    pub role: Option<CmsRole>,
    #[serde(default)]
    pub team: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoginPortalRequest {
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub required_portal: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateUserRoleRequest {
    #[serde(default)]
    pub role: Option<CmsRole>,
    #[serde(default)]
    pub status: Option<UserStatus>,
    #[serde(default)]
    pub team: Option<String>,
}
