// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 5 of `product_contracts` (0% I/O).

use crate::domain::cms::product_contracts::part1::*;
use crate::domain::cms::product_contracts::part2::*;
use crate::domain::cms::product_contracts::part3::*;
use crate::domain::cms::product_contracts::part4::*;
use crate::domain::cms::product_domain::{
    ProductRelationshipKind, PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductProjectionsState {
    #[serde(default)]
    pub source_version: u64,
    #[serde(default)]
    pub last_event_seq: u64,
    #[serde(default)]
    pub dirty: bool,
    #[serde(default)]
    pub search_index: Vec<SearchProjectionDoc>,
    #[serde(default)]
    pub quarantined_events: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebuilt_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogFindingSeverity {
    Critical,
    PolicyDependent,
    #[default]
    Warning,
    Informational,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogFinding {
    pub finding_id: String,
    pub product_id: String,
    pub severity: CatalogFindingSeverity,
    pub category: String,
    pub message: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiver_until: Option<DateTime<Utc>>,
}
