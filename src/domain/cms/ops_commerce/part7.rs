// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 7 of `ops_commerce`: Public Order Status, Lifecycle Stepper, and Tracking Views (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::ops_commerce::part0::{
    CmsShipmentEvent, FulfillmentStatus, ShipmentStatus,
};
use crate::domain::cms::ops_commerce::part1::CustomerAddress;
use crate::domain::cms::ops_commerce::part4::{OrderStatus, PaymentStatus};
use crate::domain::cms::ops_commerce::part5::{CmsOrder, OrderLineItem};
use crate::domain::cms::ops_commerce::part6::CmsShipment;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderLifecycleStep {
    pub key: String,
    pub label: String,
    /// Step state: `"completed"`, `"current"`, `"upcoming"`, or `"issue"`.
    pub state: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrderTrackingQuery {
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub order_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicOrderStatusView {
    pub order_id: String,
    pub status: OrderStatus,
    pub fulfillment_status: FulfillmentStatus,
    pub payment_status: PaymentStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method: Option<String>,
    pub refunded_cents: i64,
    pub items: Vec<OrderLineItem>,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub shipping_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shipping_destination_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shipping_address: Option<CustomerAddress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_email_masked: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracking_token: Option<String>,
    pub steps: Vec<OrderLifecycleStep>,
    pub shipments: Vec<CmsShipment>,
    pub returns_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_return_status: Option<String>,
    pub can_reorder: bool,
    pub can_request_return: bool,
    pub viewer_scope: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Masks a real customer email (`"a***@example.com"`) while hiding ephemeral `@guest.local` placeholders.
pub fn mask_customer_email(email: &str) -> Option<String> {
    let trimmed = email.trim();
    if trimmed.is_empty() || trimmed.to_ascii_lowercase().ends_with("@guest.local") {
        return None;
    }
    let (local, domain) = trimmed.split_once('@')?;
    let first = local.chars().next()?;
    Some(format!("{first}***@{domain}"))
}

/// Formats city, country, and postal code without exposing street line 1 on guest lookups.
pub fn summarize_shipping_destination(addr: &CustomerAddress) -> String {
    let parts: Vec<&str> = [
        addr.city.trim(),
        addr.country.trim(),
        addr.postal_code.trim(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect();
    if parts.is_empty() {
        addr.label.trim().to_string()
    } else {
        parts.join(", ")
    }
}

fn find_event_timestamp(
    shipments: &[CmsShipment],
    target: ShipmentStatus,
) -> Option<DateTime<Utc>> {
    shipments
        .iter()
        .flat_map(|s| s.events.iter())
        .filter(|e| e.status == target)
        .map(|e| e.occurred_at)
        .max()
}

fn find_event_detail(shipments: &[CmsShipment], target: ShipmentStatus) -> Option<String> {
    shipments
        .iter()
        .flat_map(|s| s.events.iter())
        .filter(|e| e.status == target)
        .max_by_key(|e| e.occurred_at)
        .map(|e| e.detail.clone())
}

/// Computes the 5-stage customer-facing lifecycle progression for an order and its shipments.
pub fn build_order_lifecycle_steps(
    order: &CmsOrder,
    shipments: &[CmsShipment],
) -> Vec<OrderLifecycleStep> {
    let is_cancelled = order.status == OrderStatus::Cancelled;
    let is_refunded = matches!(order.status, OrderStatus::Refunded)
        || matches!(order.payment_status, PaymentStatus::Refunded);
    let payment_ok = matches!(
        order.payment_status,
        PaymentStatus::Captured | PaymentStatus::PartiallyRefunded | PaymentStatus::Refunded
    );
    let payment_issue = matches!(
        order.payment_status,
        PaymentStatus::Failed | PaymentStatus::Ambiguous | PaymentStatus::Voided
    );

    let has_shipment = !shipments.is_empty();
    let has_exception = shipments
        .iter()
        .any(|s| s.shipment_status == ShipmentStatus::Exception);
    let any_delivered = shipments
        .iter()
        .any(|s| s.shipment_status == ShipmentStatus::Delivered)
        || find_event_timestamp(shipments, ShipmentStatus::Delivered).is_some();
    let all_delivered = has_shipment
        && shipments.iter().all(|s| {
            s.shipment_status == ShipmentStatus::Delivered
                || s.events
                    .iter()
                    .any(|e| e.status == ShipmentStatus::Delivered)
        });
    let in_transit_or_beyond = any_delivered
        || shipments.iter().any(|s| {
            matches!(
                s.shipment_status,
                ShipmentStatus::InTransit
                    | ShipmentStatus::OutForDelivery
                    | ShipmentStatus::Delivered
            ) || s.events.iter().any(|e| {
                matches!(
                    e.status,
                    ShipmentStatus::InTransit
                        | ShipmentStatus::OutForDelivery
                        | ShipmentStatus::Delivered
                )
            })
        });
    let out_for_delivery_ts = find_event_timestamp(shipments, ShipmentStatus::OutForDelivery);
    let in_transit_ts = find_event_timestamp(shipments, ShipmentStatus::InTransit)
        .or_else(|| shipments.iter().map(|s| s.shipped_at).min());
    let delivered_ts = find_event_timestamp(shipments, ShipmentStatus::Delivered);
    let preparing_done = has_shipment
        || matches!(
            order.fulfillment_status,
            FulfillmentStatus::Packed
                | FulfillmentStatus::PartiallyFulfilled
                | FulfillmentStatus::Fulfilled
        );

    let placed_step = OrderLifecycleStep {
        key: "placed".to_string(),
        label: if is_cancelled {
            "Order Cancelled".to_string()
        } else {
            "Order Placed".to_string()
        },
        state: if is_cancelled {
            "issue".to_string()
        } else {
            "completed".to_string()
        },
        detail: if is_cancelled {
            "This order was cancelled and inventory reservations were released.".to_string()
        } else {
            format!("Order {} received and inventory reserved.", order.order_id)
        },
        timestamp: Some(order.created_at),
    };

    let payment_step = OrderLifecycleStep {
        key: "payment".to_string(),
        label: if is_refunded {
            "Payment Refunded".to_string()
        } else if payment_ok {
            "Payment Confirmed".to_string()
        } else {
            "Awaiting Payment".to_string()
        },
        state: if payment_issue || is_cancelled {
            "issue".to_string()
        } else if payment_ok {
            "completed".to_string()
        } else {
            "current".to_string()
        },
        detail: if is_refunded {
            "Payment has been refunded to the original method.".to_string()
        } else if payment_issue {
            format!(
                "Payment status is {:?}; confirmation needed.",
                order.payment_status
            )
        } else if payment_ok {
            "Payment captured cleanly.".to_string()
        } else {
            "Authorization recorded; awaiting capture before dispatch.".to_string()
        },
        timestamp: payment_ok.then_some(order.updated_at),
    };

    let preparing_step = OrderLifecycleStep {
        key: "preparing".to_string(),
        label: "Preparing & Packed".to_string(),
        state: if is_cancelled {
            "issue".to_string()
        } else if preparing_done {
            "completed".to_string()
        } else if payment_ok {
            "current".to_string()
        } else {
            "upcoming".to_string()
        },
        detail: if is_cancelled {
            "Preparation halted on cancellation.".to_string()
        } else if has_shipment {
            format!(
                "Packed at warehouse '{}' and handed to carrier.",
                order.warehouse_id
            )
        } else if payment_ok {
            format!("Queued for picking at warehouse '{}'.", order.warehouse_id)
        } else {
            "Will begin packing once payment is captured.".to_string()
        },
        timestamp: shipments.iter().map(|s| s.shipped_at).min(),
    };

    let transit_state = if is_cancelled || has_exception {
        "issue"
    } else if all_delivered {
        "completed"
    } else if in_transit_or_beyond {
        "current"
    } else {
        "upcoming"
    };
    let transit_detail = if has_exception {
        find_event_detail(shipments, ShipmentStatus::Exception)
            .unwrap_or_else(|| "Carrier reported a delivery exception.".to_string())
    } else if let Some(detail) = find_event_detail(shipments, ShipmentStatus::OutForDelivery) {
        format!("Out for delivery: {detail}")
    } else if let Some(detail) = find_event_detail(shipments, ShipmentStatus::InTransit) {
        detail
    } else if let Some(first) = shipments.first() {
        format!("Tracking {} via {}", first.tracking_number, first.carrier)
    } else {
        "Tracking number will appear once dispatched.".to_string()
    };
    let transit_step = OrderLifecycleStep {
        key: "in_transit".to_string(),
        label: if out_for_delivery_ts.is_some() && !all_delivered {
            "Out for Delivery".to_string()
        } else {
            "In Transit".to_string()
        },
        state: transit_state.to_string(),
        detail: transit_detail,
        timestamp: out_for_delivery_ts.or(in_transit_ts),
    };

    let delivered_step = OrderLifecycleStep {
        key: "delivered".to_string(),
        label: "Delivered".to_string(),
        state: if is_cancelled {
            "issue".to_string()
        } else if all_delivered
            || (any_delivered && order.fulfillment_status == FulfillmentStatus::Fulfilled)
        {
            "completed".to_string()
        } else {
            "upcoming".to_string()
        },
        detail: if let Some(detail) = find_event_detail(shipments, ShipmentStatus::Delivered) {
            detail
        } else if all_delivered {
            "Package delivered.".to_string()
        } else {
            "Awaiting final delivery confirmation.".to_string()
        },
        timestamp: delivered_ts,
    };

    vec![
        placed_step,
        payment_step,
        preparing_step,
        transit_step,
        delivered_step,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_masking_and_steps_progress_cleanly() {
        assert_eq!(
            mask_customer_email("alice@example.com").as_deref(),
            Some("a***@example.com")
        );
        assert_eq!(mask_customer_email("guest-123@guest.local"), None);

        let now = Utc::now();
        let ord = CmsOrder {
            order_id: "ord_test".to_string(),
            customer_id: "cust_1".to_string(),
            warehouse_id: "wh-main".to_string(),
            items: Vec::new(),
            subtotal_cents: 1000,
            discount_cents: 0,
            tax_cents: 0,
            shipping_cents: 0,
            total_cents: 1000,
            promo_code: None,
            policy_version: "2026.1".to_string(),
            idempotency_key: None,
            tracking_token: Some("otk_123".to_string()),
            guest_token_hash: None,
            shipping_address: Some(CustomerAddress {
                label: "Home".to_string(),
                line1: "123 Secret St".to_string(),
                city: "San Francisco".to_string(),
                country: "US".to_string(),
                postal_code: "94107".to_string(),
            }),
            status: OrderStatus::Fulfilled,
            fulfillment_status: FulfillmentStatus::Fulfilled,
            payment_status: PaymentStatus::Captured,
            created_at: now,
            updated_at: now,
        };
        let summary = summarize_shipping_destination(ord.shipping_address.as_ref().unwrap());
        assert!(!summary.contains("Secret"));
        assert!(summary.contains("San Francisco"));

        let shp = CmsShipment {
            shipment_id: "shp_1".to_string(),
            order_id: "ord_test".to_string(),
            customer_id: "cust_1".to_string(),
            warehouse_id: "wh-main".to_string(),
            carrier: "FedEx Priority".to_string(),
            tracking_number: "TRK-1".to_string(),
            status: "delivered".to_string(),
            shipment_status: ShipmentStatus::Delivered,
            shipped_items: Vec::new(),
            events: vec![CmsShipmentEvent {
                event_id: "ev_1".to_string(),
                status: ShipmentStatus::Delivered,
                detail: "Left at front porch".to_string(),
                occurred_at: now,
                source: "carrier".to_string(),
            }],
            shipped_at: now,
        };
        let steps = build_order_lifecycle_steps(&ord, &[shp]);
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[4].state, "completed");
        assert_eq!(steps[4].detail, "Left at front porch");
    }
}
