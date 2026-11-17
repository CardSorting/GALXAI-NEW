// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 5 of `product_commands` (0% I/O).

use crate::domain::cms::product_commands::part1::*;
use crate::domain::cms::product_commands::part2::*;
use crate::domain::cms::product_commands::part3::*;
use crate::domain::cms::product_commands::part4::*;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductSearchResponse {
    pub items: Vec<SearchProjectionDoc>,
    pub total: usize,
    pub page: usize,
    pub page_size: usize,
    pub categories: BTreeMap<String, usize>,
    pub source_version: u64,
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogQualityReport {
    pub findings: Vec<CatalogFinding>,
    pub projections: ProductProjectionsState,
    pub events_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileReport {
    pub missing_in_projection: Vec<String>,
    pub stale_in_projection: Vec<String>,
    pub unpublished_leaks: Vec<String>,
    pub repaired_count: usize,
    pub projections: ProductProjectionsState,
}
