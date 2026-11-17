// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 2 of `ops_commands` (0% I/O).

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commands::part1::*;
pub use crate::domain::cms::ops_commerce::OrderLineInput;
use crate::domain::cms::ops_commerce::{
    CustomerAddress, OrderStatus, ProductLifecycleStatus, ShipmentStatus,
};
use crate::domain::cms::ops_commerce_ext::{
    CmsProductVariant, ExceptionStatus, PromotionKind, ReturnDisposition,
};
use crate::domain::cms::ops_support::{ReturnStatus, TaskStatus, TicketPriority, TicketStatus};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateCustomerRequest {
    pub email: String,
    pub name: String,
    #[serde(default)]
    pub segment: Option<String>,
    #[serde(default)]
    pub address: Option<CustomerAddress>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateSupplierRequest {
    pub name: String,
    pub contact_email: String,
    #[serde(default)]
    pub lead_time_days: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreateProductRequest {
    pub sku: String,
    pub title: String,
    #[serde(default)]
    pub category: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub supplier_id: Option<String>,
    #[serde(default)]
    pub initial_stock: Option<i64>,
    #[serde(default)]
    pub status: Option<ProductLifecycleStatus>,
    #[serde(default)]
    pub variants: Vec<CmsProductVariant>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub description_html: Option<String>,
    #[serde(default)]
    pub media: Vec<crate::domain::cms::product_domain::ProductMedia>,
    #[serde(default)]
    pub publish_state: Option<crate::domain::cms::product_domain::PublishState>,
    #[serde(default)]
    pub storefront_visibility: Option<std::collections::BTreeMap<String, Vec<String>>>,
    #[serde(default)]
    pub price_books: Vec<crate::domain::cms::product_contracts::PriceBookEntry>,
    #[serde(default)]
    pub config_schema: Option<crate::domain::cms::product_domain::ProductConfigSchema>,
}
