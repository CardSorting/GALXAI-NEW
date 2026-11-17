// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 1 of `product_commands` (0% I/O).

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
pub struct UpdateProductDraftRequest {
    pub product_id: String,
    pub expected_version: u32,
    #[serde(default)]
    pub content: Option<ProductContent>,
    #[serde(default)]
    pub price_cents: Option<i64>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub storefront_visibility: Option<BTreeMap<String, Vec<String>>>,
    #[serde(default)]
    pub price_books: Option<Vec<PriceBookEntry>>,
    #[serde(default)]
    pub config_schema: Option<ProductConfigSchema>,
    #[serde(default)]
    pub attribute_definitions: Option<Vec<ProductAttributeDefinition>>,
    #[serde(default)]
    pub field_owner: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConfigureVariantsRequest {
    pub expected_version: u32,
    pub variants: Vec<CmsProductVariant>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ChangeProductSlugRequest {
    pub new_slug: String,
    #[serde(default)]
    pub storefront_id: Option<String>,
    pub expected_version: u32,
}
