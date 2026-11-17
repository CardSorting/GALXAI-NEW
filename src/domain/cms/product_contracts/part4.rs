// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 4 of `product_contracts` (0% I/O).

use crate::domain::cms::product_contracts::part1::*;
use crate::domain::cms::product_contracts::part2::*;
use crate::domain::cms::product_contracts::part3::*;
use crate::domain::cms::product_domain::{
    ProductRelationshipKind, PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductEventKind {
    ProductCreated,
    ProductDraftUpdated,
    ProductPublished,
    ProductUnpublished,
    ProductRetired,
    ProductSlugChanged,
    ProductVariantChanged,
    ProductRelationshipChanged,
    ProductPriceChanged,
    ProductAvailabilityChanged,
    OfferPolicyChanged,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductDomainEvent {
    pub event_id: String,
    pub seq: u64,
    pub kind: ProductEventKind,
    pub product_id: String,
    pub entity_version: u32,
    pub summary: String,
    pub correlation_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchProjectionDoc {
    pub product_id: String,
    pub slug: String,
    pub title: String,
    pub category: String,
    pub price_cents: i64,
    pub currency: String,
    pub publish_state: PublishState,
    #[serde(default)]
    pub storefront_visibility: BTreeMap<String, Vec<String>>,
    pub available_qty: i64,
    pub source_version: u32,
    pub updated_at: DateTime<Utc>,
}
