// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 2 of `product_contracts` (0% I/O).

use crate::domain::cms::product_contracts::part1::*;
use crate::domain::cms::product_domain::{
    ProductRelationshipKind, PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlugHistoryEntry {
    pub slug: String,
    pub storefront_id: String,
    pub product_id: String,
    pub is_canonical: bool,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UrlResolutionOutcome {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_url: Option<String>,
    pub http_status: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductRecommendationItem {
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub title: String,
    pub slug: String,
    pub price_cents: i64,
    pub currency: String,
    pub relationship_kind: ProductRelationshipKind,
    pub source_product_id: String,
    pub compatibility_evaluated: bool,
    pub eligible: bool,
    pub sponsored: bool,
    pub policy_version: String,
    pub storefront_id: String,
    pub market: String,
    pub evaluated_at: DateTime<Utc>,
}
