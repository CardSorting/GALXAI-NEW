// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 4 of `product_commands` (0% I/O).

use crate::domain::cms::product_commands::part1::*;
use crate::domain::cms::product_commands::part2::*;
use crate::domain::cms::product_commands::part3::*;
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
pub struct CommitImportBatchRequest {
    #[serde(default)]
    pub fail_after_index: Option<usize>,
    #[serde(default)]
    pub respect_existing_field_owners: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ProductQueryContext {
    #[serde(default)]
    pub storefront: Option<String>,
    #[serde(default)]
    pub market: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub page: Option<usize>,
    #[serde(default)]
    pub page_size: Option<usize>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductPageResponse {
    pub product_id: String,
    pub slug: String,
    pub canonical_url: String,
    pub title: String,
    pub description_html: String,
    pub category: String,
    pub price_cents: i64,
    pub currency: String,
    pub publish_state: String,
    pub published_version: u32,
    pub variants: Vec<CmsProductVariant>,
    pub available_qty: i64,
    pub storefront_id: String,
    pub market: String,
    pub schema_org_json_ld: serde_json::Value,
    pub evaluated_at: DateTime<Utc>,
}
