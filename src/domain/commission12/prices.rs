// [LAYER: DOMAIN]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderPriceSchedule {
    pub provider: String,
    pub model: String,
    pub input_usd_per_million_tokens: f64,
    pub output_usd_per_million_tokens: f64,
    pub price_checked_on: String,
    pub price_source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct D1PriceSchedule {
    pub monthly_included_read_rows: u64,
    pub usd_per_million_read_rows: f64,
    pub monthly_included_write_rows: u64,
    pub usd_per_million_write_rows: f64,
    pub included_storage_gb: f64,
    pub usd_per_gb_month_after_included: f64,
    pub source: String,
    pub checked_on: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct R2PriceSchedule {
    pub usd_per_million_class_a: f64,
    pub usd_per_million_class_b: f64,
    pub usd_per_gb_month: f64,
    pub usd_per_gb_egress: f64,
    pub source: String,
    pub checked_on: String,
}
