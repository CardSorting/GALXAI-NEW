// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 4 of `ops_commerce` (0% I/O).

use crate::domain::cms::ops_commerce::part0::*;
use crate::domain::cms::ops_commerce::part1::*;
use crate::domain::cms::ops_commerce::part2::*;
use crate::domain::cms::ops_commerce::part3::*;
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
pub enum OrderStatus {
    Pending,
    Confirmed,
    Processing,
    Fulfilled,
    Completed,
    Cancelled,
    Refunded,
}

impl OrderStatus {
    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (Self::Pending, Self::Confirmed | Self::Cancelled)
                | (
                    Self::Confirmed,
                    Self::Processing | Self::Fulfilled | Self::Cancelled | Self::Refunded
                )
                | (
                    Self::Processing,
                    Self::Fulfilled | Self::Cancelled | Self::Refunded
                )
                | (Self::Fulfilled, Self::Completed | Self::Refunded)
                | (Self::Completed, Self::Refunded)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Pending,
    Authorized,
    Captured,
    Failed,
    Ambiguous,
    Voided,
    PartiallyRefunded,
    Refunded,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct OrderLineInput {
    pub product_id: String,
    pub quantity: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    #[serde(default)]
    pub selections: BTreeMap<String, String>,
}
