// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 3 of `product_contracts` (0% I/O).

use crate::domain::cms::product_contracts::part1::*;
use crate::domain::cms::product_contracts::part2::*;
use crate::domain::cms::product_domain::{
    ProductRelationshipKind, PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CartRevalidationStatus {
    CurrentValid,
    RevalidationRequired,
    TermsChangedActionRequired,
    Unavailable,
    Ineligible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CartLineValidation {
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub status: CartRevalidationStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub old_unit_price_cents: i64,
    pub new_unit_price_cents: i64,
    pub old_sku: String,
    pub new_sku: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CartRevalidationReport {
    pub overall_status: CartRevalidationStatus,
    pub lines: Vec<CartLineValidation>,
    pub validated_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_expires_at: Option<DateTime<Utc>>,
}
