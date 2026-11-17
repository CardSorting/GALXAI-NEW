// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 3 of `product_commands` (0% I/O).

use crate::domain::cms::product_commands::part1::*;
use crate::domain::cms::product_commands::part2::*;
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

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MergeProductsRequest {
    pub source_product_id: String,
    pub target_product_id: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateRelationshipRequest {
    pub source_product_id: String,
    pub target_product_id: String,
    #[serde(default)]
    pub source_variant_id: Option<String>,
    #[serde(default)]
    pub target_variant_id: Option<String>,
    pub kind: ProductRelationshipKind,
    #[serde(default)]
    pub storefront_scope: Vec<String>,
    #[serde(default)]
    pub market_scope: Vec<String>,
    #[serde(default)]
    pub effective_from: Option<DateTime<Utc>>,
    #[serde(default)]
    pub effective_until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub compatibility_conditions: BTreeMap<String, String>,
    #[serde(default)]
    pub evidence: String,
    #[serde(default)]
    pub verification_status: Option<VerificationStatus>,
    #[serde(default)]
    pub sponsored: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StageImportBatchRequest {
    pub source_system: String,
    pub transform_version: String,
    pub items: Vec<StagedImportItem>,
}
