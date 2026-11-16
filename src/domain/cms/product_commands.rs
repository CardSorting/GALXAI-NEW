// [LAYER: DOMAIN]
//! Command DTOs and API responses for Commission 18 Product Domain Integrity (0% I/O).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::product_contracts::{
    CatalogFinding, PriceBookEntry, ProductProjectionsState, ProductRecommendationItem,
    SearchProjectionDoc, StagedImportItem,
};
use crate::domain::cms::product_domain::{
    CmsProductVariant, ProductAttributeDefinition, ProductConfigSchema, ProductContent,
    ProductRelationshipKind, VerificationStatus,
};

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendationsResponse {
    pub items: Vec<ProductRecommendationItem>,
    pub rejected_count: usize,
    pub evaluated_at: DateTime<Utc>,
}
