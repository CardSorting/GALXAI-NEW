// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 6 of `product_domain` (0% I/O).

use crate::domain::cms::product_domain::part1::*;
use crate::domain::cms::product_domain::part2::*;
use crate::domain::cms::product_domain::part3::*;
use crate::domain::cms::product_domain::part4::*;
use crate::domain::cms::product_domain::part5::*;
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
