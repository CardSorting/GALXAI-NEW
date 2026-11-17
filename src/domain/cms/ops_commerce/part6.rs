// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 6 of `ops_commerce` (0% I/O).

use crate::domain::cms::ops_commerce::part0::*;
use crate::domain::cms::ops_commerce::part1::*;
use crate::domain::cms::ops_commerce::part2::*;
use crate::domain::cms::ops_commerce::part3::*;
use crate::domain::cms::ops_commerce::part4::*;
use crate::domain::cms::ops_commerce::part5::*;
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
pub struct CmsRefund {
    pub refund_id: String,
    pub order_id: String,
    pub payment_id: String,
    pub amount_cents: i64,
    pub reason: String,
    pub approved_by_user_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsShipment {
    pub shipment_id: String,
    pub order_id: String,
    pub customer_id: String,
    pub warehouse_id: String,
    pub carrier: String,
    pub tracking_number: String,
    pub status: String,
    #[serde(default)]
    pub shipment_status: ShipmentStatus,
    #[serde(default)]
    pub shipped_items: Vec<OrderLineItem>,
    #[serde(default)]
    pub events: Vec<CmsShipmentEvent>,
    pub shipped_at: DateTime<Utc>,
}

/// Computes `(subtotal_cents, discount_cents, tax_cents, total_cents)` using integer cents.
pub fn compute_order_totals(
    items: &[OrderLineItem],
    discount_cents: i64,
    tax_bps: i64,
) -> Result<(i64, i64, i64, i64), FabricError> {
    if items.is_empty() {
        return Err(FabricError::BadRequest(
            "order must include at least one item".to_string(),
        ));
    }
    let mut subtotal: i64 = 0;
    for item in items {
        if item.line_total_cents < 0 {
            return Err(FabricError::BadRequest(
                "order line total must be non-negative".to_string(),
            ));
        }
        subtotal = subtotal
            .checked_add(item.line_total_cents)
            .ok_or_else(|| FabricError::BadRequest("order subtotal overflows".to_string()))?;
    }
    if discount_cents < 0 {
        return Err(FabricError::BadRequest(
            "discount_cents must be non-negative".to_string(),
        ));
    }
    if !(0..=5000).contains(&tax_bps) {
        return Err(FabricError::BadRequest(
            "tax_bps must be between 0 and 5000".to_string(),
        ));
    }
    let clamped_discount = discount_cents.min(subtotal);
    let taxable = subtotal - clamped_discount;
    let tax = taxable
        .checked_mul(tax_bps)
        .and_then(|v| v.checked_add(5000))
        .map(|v| v / 10_000)
        .ok_or_else(|| FabricError::BadRequest("order tax calculation overflows".to_string()))?;
    let total = taxable
        .checked_add(tax)
        .ok_or_else(|| FabricError::BadRequest("order total overflows".to_string()))?;
    Ok((subtotal, clamped_discount, tax, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_fsm_and_totals_enforce_invariants() {
        assert!(OrderStatus::Confirmed.can_transition_to(OrderStatus::Fulfilled));
        assert!(!OrderStatus::Cancelled.can_transition_to(OrderStatus::Fulfilled));
        assert!(!OrderStatus::Pending.can_transition_to(OrderStatus::Completed));

        let lines = vec![OrderLineItem {
            product_id: "prod_1".to_string(),
            variant_id: None,
            sku: "SKU-1".to_string(),
            title: "Plan".to_string(),
            quantity: 2,
            unit_price_cents: 2500,
            line_total_cents: 5000,
            ..Default::default()
        }];
        let (sub, disc, tax, total) = compute_order_totals(&lines, 500, 1000).unwrap();
        assert_eq!(sub, 5000);
        assert_eq!(disc, 500);
        assert_eq!(tax, 450);
        assert_eq!(total, 4950);
    }
}
