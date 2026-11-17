// [LAYER: DOMAIN]
//! Commission 18 Product Domain Integrity: Contracts A & B, Configuration Engine,
//! and Typed Product Relationship models (0% I/O).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::FabricError;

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishState {
    Draft,
    Validated,
    Approved,
    Scheduled,
    #[default]
    Published,
    Unpublished,
    Retired,
}

impl PublishState {
    pub fn can_transition_to(self, target: Self) -> bool {
        if self == target {
            return true;
        }
        match (self, target) {
            (
                Self::Draft,
                Self::Validated
                | Self::Approved
                | Self::Scheduled
                | Self::Published
                | Self::Retired,
            ) => true,
            (
                Self::Validated,
                Self::Draft | Self::Approved | Self::Scheduled | Self::Published | Self::Retired,
            ) => true,
            (Self::Approved, Self::Draft | Self::Scheduled | Self::Published | Self::Retired) => {
                true
            }
            (
                Self::Scheduled,
                Self::Draft | Self::Published | Self::Unpublished | Self::Retired,
            ) => true,
            (Self::Published, Self::Unpublished | Self::Retired | Self::Draft) => true,
            (
                Self::Unpublished,
                Self::Draft | Self::Validated | Self::Published | Self::Retired,
            ) => true,
            (Self::Retired, _) => false,
            _ => false,
        }
    }

    pub fn is_customer_visible(
        self,
        scheduled_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> bool {
        match self {
            Self::Published => true,
            Self::Scheduled => scheduled_at.is_some_and(|t| t <= now),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductPublicationVersion {
    pub version: u32,
    pub slug: String,
    pub price_cents: i64,
    pub currency: String,
    pub content: ProductContent,
    #[serde(default)]
    pub variants: Vec<CmsProductVariant>,
    #[serde(default)]
    pub category_ids: Vec<String>,
    #[serde(default)]
    pub storefront_visibility: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<DateTime<Utc>>,
    pub published_at: DateTime<Utc>,
    pub published_by_user_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryRecord {
    pub category_id: String,
    pub slug: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub storefront_scopes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkuMappingHistory {
    pub history_id: String,
    pub product_id: String,
    pub variant_id: String,
    pub old_sku: String,
    pub new_sku: String,
    pub changed_at: DateTime<Utc>,
    pub changed_by: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductRelationshipKind {
    #[default]
    Related,
    CompatibleAccessory,
    Alternative,
    Upgrade,
    FrequentlyBoughtTogether,
    CrossSell,
    UpSell,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    #[default]
    Unverified,
    Verified,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductRelationship {
    pub rel_id: String,
    pub source_product_id: String,
    pub target_product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_variant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_variant_id: Option<String>,
    pub kind: ProductRelationshipKind,
    #[serde(default)]
    pub storefront_scope: Vec<String>,
    #[serde(default)]
    pub market_scope: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_from: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub compatibility_conditions: BTreeMap<String, String>,
    #[serde(default)]
    pub evidence: String,
    #[serde(default)]
    pub verification_status: VerificationStatus,
    #[serde(default)]
    pub sponsored: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editorial_owner: Option<String>,
    #[serde(default = "default_rel_version")]
    pub version: u32,
    pub updated_at: DateTime<Utc>,
}

fn default_rel_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigOptionRule {
    pub option_id: String,
    pub attribute_code: String,
    pub label: String,
    #[serde(default)]
    pub allowed_values: Vec<String>,
    #[serde(default)]
    pub price_deltas_cents: BTreeMap<String, i64>,
    #[serde(default)]
    pub component_skus: BTreeMap<String, String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub requires: BTreeMap<String, String>,
    #[serde(default)]
    pub excludes: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductConfigSchema {
    pub schema_id: String,
    #[serde(default)]
    pub options: Vec<ConfigOptionRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResolvedConfiguration {
    pub selections: BTreeMap<String, String>,
    pub price_delta_cents: i64,
    pub effective_price_cents: i64,
    pub component_skus: Vec<String>,
    pub validated: bool,
}

/// Validates a customer/admin configuration deterministically with zero silent fallbacks.
pub fn validate_product_configuration(
    schema: &ProductConfigSchema,
    selections: &BTreeMap<String, String>,
    base_price_cents: i64,
) -> Result<ResolvedConfiguration, FabricError> {
    for key in selections.keys() {
        if !schema.options.iter().any(|opt| opt.attribute_code == *key) {
            return Err(FabricError::BadRequest(format!(
                "unknown configuration option '{key}'"
            )));
        }
    }
    let mut delta_sum: i64 = 0;
    let mut component_skus = Vec::new();
    for opt in &schema.options {
        let selected = selections.get(&opt.attribute_code);
        if opt.required && selected.is_none_or(|v| v.trim().is_empty()) {
            return Err(FabricError::BadRequest(format!(
                "missing required configuration option '{}'",
                opt.attribute_code
            )));
        }
        if let Some(val) = selected {
            if !opt.allowed_values.is_empty() && !opt.allowed_values.iter().any(|a| a == val) {
                return Err(FabricError::BadRequest(format!(
                    "invalid value '{}' for configuration option '{}'",
                    val, opt.attribute_code
                )));
            }
            for (req_code, req_val) in &opt.requires {
                if selections.get(req_code).map(String::as_str) != Some(req_val.as_str()) {
                    return Err(FabricError::BadRequest(format!(
                        "option '{}={}' requires '{}={}'",
                        opt.attribute_code, val, req_code, req_val
                    )));
                }
            }
            for (ex_code, ex_val) in &opt.excludes {
                if selections.get(ex_code).map(String::as_str) == Some(ex_val.as_str()) {
                    return Err(FabricError::BadRequest(format!(
                        "option '{}={}' is mutually exclusive with '{}={}'",
                        opt.attribute_code, val, ex_code, ex_val
                    )));
                }
            }
            if let Some(d) = opt.price_deltas_cents.get(val) {
                delta_sum = delta_sum
                    .checked_add(*d)
                    .ok_or_else(|| FabricError::BadRequest("config price overflows".to_string()))?;
            }
            if let Some(comp) = opt.component_skus.get(val) {
                component_skus.push(comp.clone());
            }
        }
    }
    let effective = base_price_cents
        .checked_add(delta_sum)
        .filter(|v| *v >= 0)
        .ok_or_else(|| FabricError::BadRequest("configured unit price invalid".to_string()))?;
    Ok(ResolvedConfiguration {
        selections: selections.clone(),
        price_delta_cents: delta_sum,
        effective_price_cents: effective,
        component_skus,
        validated: true,
    })
}
