// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 3 of `product_domain` (0% I/O).

use crate::domain::cms::product_domain::part1::*;
use crate::domain::cms::product_domain::part2::*;
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
