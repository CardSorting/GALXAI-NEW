// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 6 of `product_commands` (0% I/O).

use crate::domain::cms::product_commands::part1::*;
use crate::domain::cms::product_commands::part2::*;
use crate::domain::cms::product_commands::part3::*;
use crate::domain::cms::product_commands::part4::*;
use crate::domain::cms::product_commands::part5::*;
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
pub struct RecommendationsResponse {
    pub items: Vec<ProductRecommendationItem>,
    pub rejected_count: usize,
    pub evaluated_at: DateTime<Utc>,
}
