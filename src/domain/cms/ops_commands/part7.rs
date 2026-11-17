// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 7 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
use crate::domain::cms::ops_commands::part2::*;
use crate::domain::cms::ops_commands::part3::*;
use crate::domain::cms::ops_commands::part4::*;
use crate::domain::cms::ops_commands::part5::*;
use crate::domain::cms::ops_commands::part6::*;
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
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RevokeUserSessionsResponse {
    pub user_id: String,
    pub revoked_count: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AddCartItemRequest {
    pub product_id: String,
    #[serde(default)]
    pub variant_id: Option<String>,
    pub quantity: i64,
    #[serde(default)]
    pub storefront_id: Option<String>,
    #[serde(default)]
    pub market: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub selections: std::collections::BTreeMap<String, String>,
}
