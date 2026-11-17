// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 2 of `ops_commerce` (0% I/O).

use crate::domain::cms::ops_commerce::part0::*;
use crate::domain::cms::ops_commerce::part1::*;
use crate::domain::cms::product_contracts::PriceBookEntry;
use crate::domain::cms::product_domain::{
    CmsProductVariant, ProductConfigSchema, ProductContent, ProductPublicationVersion,
    PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsProduct {
    pub product_id: String,
    pub sku: String,
    pub title: String,
    pub category: String,
    pub price_cents: i64,
    pub currency: String,
    pub active: bool,
    #[serde(default)]
    pub status: ProductLifecycleStatus,
    #[serde(default)]
    pub variants: Vec<CmsProductVariant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_id: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub slug: String,
    #[serde(default = "default_one_u32")]
    pub version: u32,
    #[serde(default = "default_one_u32")]
    pub draft_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_version: Option<u32>,
    #[serde(default)]
    pub publish_state: PublishState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_publish_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_content: Option<ProductContent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_snapshot: Option<ProductPublicationVersion>,
    #[serde(default)]
    pub publication_history: Vec<ProductPublicationVersion>,
    #[serde(default)]
    pub storefront_visibility: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub price_books: Vec<PriceBookEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_schema: Option<ProductConfigSchema>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_into_product_id: Option<String>,
    #[serde(default)]
    pub field_owners: BTreeMap<String, String>,
}

fn default_one_u32() -> u32 {
    1
}

impl Default for CmsProduct {
    fn default() -> Self {
        Self {
            product_id: String::new(),
            sku: String::new(),
            title: String::new(),
            category: "General".to_string(),
            price_cents: 0,
            currency: "USD".to_string(),
            active: true,
            status: ProductLifecycleStatus::Active,
            variants: Vec::new(),
            supplier_id: None,
            created_at: Utc::now(),
            slug: String::new(),
            version: 1,
            draft_version: 1,
            published_version: Some(1),
            publish_state: PublishState::Published,
            scheduled_publish_at: None,
            published_at: None,
            draft_content: None,
            published_snapshot: None,
            publication_history: Vec::new(),
            storefront_visibility: BTreeMap::new(),
            price_books: Vec::new(),
            config_schema: None,
            retired_into_product_id: None,
            field_owners: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsWarehouse {
    pub warehouse_id: String,
    pub code: String,
    pub name: String,
    pub location: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryLevel {
    pub product_id: String,
    pub warehouse_id: String,
    pub on_hand: i64,
    pub reserved: i64,
    #[serde(default)]
    pub committed: i64,
    #[serde(default)]
    pub damaged: i64,
    #[serde(default)]
    pub quarantined: i64,
    #[serde(default)]
    pub in_transit: i64,
    pub updated_at: DateTime<Utc>,
}

impl InventoryLevel {
    pub fn available(&self) -> i64 {
        (self.on_hand - self.reserved - self.damaged - self.quarantined).max(0)
    }
}
