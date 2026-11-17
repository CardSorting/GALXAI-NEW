// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 4 of `product_domain` (0% I/O).

use crate::domain::cms::product_domain::part1::*;
use crate::domain::cms::product_domain::part2::*;
use crate::domain::cms::product_domain::part3::*;
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkuMappingHistory {
    pub history_id: String,
    pub product_id: String,
    pub variant_id: String,
    pub old_sku: String,
    pub new_sku: String,
    pub changed_at: DateTime<Utc>,
    pub changed_by: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductRelationshipKind {
    #[default]
    Related,
    CompatibleAccessory,
    Alternative,
    Upgrade,
    FrequentlyBoughtTogether,
    CrossSell,
    UpSell,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    #[default]
    Unverified,
    Verified,
    Rejected,
}
