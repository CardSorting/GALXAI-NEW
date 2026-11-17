// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 5 of `product_domain` (0% I/O).

use crate::domain::cms::product_domain::part1::*;
use crate::domain::cms::product_domain::part2::*;
use crate::domain::cms::product_domain::part3::*;
use crate::domain::cms::product_domain::part4::*;
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductRelationship {
    pub rel_id: String,
    pub source_product_id: String,
    pub target_product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_variant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_variant_id: Option<String>,
    pub kind: ProductRelationshipKind,
    #[serde(default)]
    pub storefront_scope: Vec<String>,
    #[serde(default)]
    pub market_scope: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_from: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub compatibility_conditions: BTreeMap<String, String>,
    #[serde(default)]
    pub evidence: String,
    #[serde(default)]
    pub verification_status: VerificationStatus,
    #[serde(default)]
    pub sponsored: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editorial_owner: Option<String>,
    #[serde(default = "default_rel_version")]
    pub version: u32,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigOptionRule {
    pub option_id: String,
    pub attribute_code: String,
    pub label: String,
    #[serde(default)]
    pub allowed_values: Vec<String>,
    #[serde(default)]
    pub price_deltas_cents: BTreeMap<String, i64>,
    #[serde(default)]
    pub component_skus: BTreeMap<String, String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub requires: BTreeMap<String, String>,
    #[serde(default)]
    pub excludes: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductConfigSchema {
    pub schema_id: String,
    #[serde(default)]
    pub options: Vec<ConfigOptionRule>,
}
