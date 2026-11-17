// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 1 of `ops_commerce` (0% I/O).

use crate::domain::cms::ops_commerce::part0::*;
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
pub struct CustomerAddress {
    pub label: String,
    pub line1: String,
    pub city: String,
    pub country: String,
    pub postal_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsCustomer {
    pub customer_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    pub email: String,
    pub name: String,
    pub segment: String,
    pub status: String,
    #[serde(default)]
    pub addresses: Vec<CustomerAddress>,
    #[serde(default)]
    pub internal_notes: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsSupplier {
    pub supplier_id: String,
    pub name: String,
    pub contact_email: String,
    pub lead_time_days: u32,
    pub created_at: DateTime<Utc>,
}
