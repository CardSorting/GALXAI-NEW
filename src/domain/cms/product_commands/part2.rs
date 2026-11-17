// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 2 of `product_commands` (0% I/O).

use crate::domain::cms::product_commands::part1::*;
use crate::domain::cms::product_contracts::{
    CatalogFinding, PriceBookEntry, ProductProjectionsState, ProductRecommendationItem,
    SearchProjectionDoc, StagedImportItem,
};
use crate::domain::cms::product_domain::{
    CmsProductVariant, ProductAttributeDefinition, ProductConfigSchema, ProductContent,
    ProductRelationshipKind, VerificationStatus,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PublishProductRequest {
    #[serde(default)]
    pub expected_version: Option<u32>,
    #[serde(default)]
    pub storefront_visibility: Option<BTreeMap<String, Vec<String>>>,
    #[serde(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RollbackProductRequest {
    pub target_version: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RetireProductRequest {
    #[serde(default)]
    pub replacement_product_id: Option<String>,
    #[serde(default)]
    pub reason: String,
}
