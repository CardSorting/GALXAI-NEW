// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 1 of `product_domain` (0% I/O).

use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CmsProductVariant {
    pub variant_id: String,
    pub sku: String,
    pub label: String,
    pub price_cents: i64,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    #[serde(default = "default_rel_version")]
    pub version: u32,
    #[serde(default)]
    pub retired: bool,
    #[serde(default = "default_variant_min_qty")]
    pub min_qty: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_qty: Option<i64>,
}

fn default_variant_min_qty() -> i64 {
    1
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeValueType {
    #[default]
    Text,
    Number,
    Enum,
    Boolean,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductAttributeDefinition {
    pub attr_id: String,
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub value_type: AttributeValueType,
    #[serde(default)]
    pub allowed_values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub variant_defining: bool,
    #[serde(default)]
    pub applicable_categories: Vec<String>,
}

pub fn default_rel_version() -> u32 {
    1
}
