// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 7 of `ops_commerce` (0% I/O).

use crate::domain::cms::product_contracts::PriceBookEntry;
use crate::domain::cms::product_domain::{
    CmsProductVariant, ProductConfigSchema, ProductContent, ProductPublicationVersion,
    PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FulfillmentStatus {
    #[default]
    Pending,
    Picking,
    Packed,
    PartiallyFulfilled,
    Fulfilled,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShipmentStatus {
    #[default]
    LabelCreated,
    InTransit,
    OutForDelivery,
    Delivered,
    Exception,
    Returned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsShipmentEvent {
    pub event_id: String,
    pub status: ShipmentStatus,
    pub detail: String,
    pub occurred_at: DateTime<Utc>,
    pub source: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductLifecycleStatus {
    Draft,
    #[default]
    Active,
    Archived,
}
