// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 3 of `ops_commerce` (0% I/O).

use crate::domain::cms::ops_commerce::part0::*;
use crate::domain::cms::ops_commerce::part1::*;
use crate::domain::cms::ops_commerce::part2::*;
use crate::domain::cms::product_contracts::PriceBookEntry;
use crate::domain::cms::product_domain::{
    CmsProductVariant, ProductConfigSchema, ProductContent, ProductPublicationVersion,
    PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementKind {
    Restock,
    Reserve,
    Release,
    Fulfill,
    ReturnRestock,
    ManualAdjust,
    TransferOut,
    TransferIn,
    ExpireRelease,
    ReturnWriteOff,
    ReturnQuarantine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryMovement {
    pub movement_id: String,
    pub product_id: String,
    pub warehouse_id: String,
    pub kind: MovementKind,
    pub delta: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_id: Option<String>,
    pub reason: String,
    pub actor_user_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockReservation {
    pub reservation_id: String,
    pub order_id: String,
    pub product_id: String,
    pub warehouse_id: String,
    pub quantity: i64,
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}
