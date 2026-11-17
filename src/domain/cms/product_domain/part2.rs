// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 2 of `product_domain` (0% I/O).

use crate::domain::cms::product_domain::part1::*;
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AttributeAssignment {
    pub code: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProductMedia {
    pub media_id: String,
    pub url: String,
    pub alt_text: String,
    #[serde(default)]
    pub sort_order: u32,
    #[serde(default)]
    pub is_private: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProductContent {
    pub title: String,
    #[serde(default)]
    pub description_html: String,
    #[serde(default)]
    pub seo_title: String,
    #[serde(default)]
    pub seo_description: String,
    #[serde(default)]
    pub media: Vec<ProductMedia>,
    #[serde(default)]
    pub attributes: Vec<AttributeAssignment>,
}
