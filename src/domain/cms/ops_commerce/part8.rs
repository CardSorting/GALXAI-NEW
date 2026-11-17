// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 8 of `ops_commerce`: Cloud-Native Email Operations Contracts,
//! Cart Rehydration Payloads, and Transactional Email Rendering (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::ops_commerce::part4::OrderLineInput;
use crate::domain::cms::ops_commerce::part5::CmsOrder;
use crate::domain::cms::ops_commerce::part6::CmsShipment;
use crate::plumbing::escape_html;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmsEmailRecord {
    pub message_id: String,
    pub site_slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket_id: Option<String>,
    /// `"outbound"` or `"inbound"`.
    pub direction: String,
    pub template_kind: String,
    pub sender_email: String,
    pub recipient_email: String,
    pub subject: String,
    pub text_preview: String,
    /// `"sent_cloudflare"`, `"sent_worker_binding"`, `"queued_local"`, `"failed"`, or `"received"`.
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_detail: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CartSyncRequest {
    #[serde(default)]
    pub items: Vec<OrderLineInput>,
    #[serde(default)]
    pub promo_code: Option<String>,
    /// `"if_empty"` (default: only restore if active server cart is empty) or `"merge"`.
    #[serde(default)]
    pub merge_mode: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InboundOrderEmailRequest {
    #[serde(default)]
    pub from_email: String,
    #[serde(default)]
    pub to_email: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub text_body: String,
    #[serde(default)]
    pub order_id: Option<String>,
    #[serde(default)]
    pub provider_message_id: Option<String>,
    #[serde(default)]
    pub auto_replied_at_edge: bool,
}

fn format_cents_usd(cents: i64) -> String {
    let abs = cents.unsigned_abs();
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}${}.{:02}", abs / 100, abs % 100)
}

/// Extracts the first `ord_<alnum>` identifier mentioned in an email subject or body.
pub fn extract_order_id_from_text(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        if &bytes[i..i + 4] == b"ord_" {
            let boundary_ok =
                i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_');
            if boundary_ok {
                let mut end = i + 4;
                while end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
                    end += 1;
                }
                if end - i >= 10 && end - i <= 68 {
                    return Some(input[i..end].to_string());
                }
            }
        }
        i += 1;
    }
    None
}

/// Renders `(subject, text_body, html_body)` for Cloudflare Email Service transactional notifications.
pub fn render_order_email_content(
    site_title: &str,
    slug: &str,
    public_base_url: &str,
    template_kind: &str,
    order: &CmsOrder,
    shipments: &[CmsShipment],
) -> (String, String, String) {
    let strip_ctrl = |s: &str| -> String { s.trim().chars().filter(|c| !c.is_control()).collect() };
    let clean_slug = strip_ctrl(slug);
    let clean_order_id = strip_ctrl(&order.order_id);
    let safe_site = {
        let candidate = strip_ctrl(site_title);
        if candidate.is_empty() {
            clean_slug.clone()
        } else {
            candidate
        }
    };
    let token_qs = order
        .tracking_token
        .as_deref()
        .map(strip_ctrl)
        .filter(|s| !s.is_empty())
        .map(|t| format!("&order_token={t}"))
        .unwrap_or_default();
    let base = strip_ctrl(public_base_url)
        .trim_end_matches('/')
        .to_string();
    let portal_path =
        format!("/v1/cms/sites/{clean_slug}/portal?view=order&order_id={clean_order_id}{token_qs}");
    let tracking_url = if base.is_empty() {
        portal_path
    } else {
        format!("{base}{portal_path}")
    };

    let heading = match template_kind {
        "order_confirmation" => "Order Confirmed",
        "order_tracking_link" => "Your Order Status & Tracking Link",
        "shipment_dispatched" => "Your Order Has Shipped",
        "shipment_milestone" => "Delivery Milestone Update",
        "auto_status_reply" => "Automated Order Status Reply",
        _ => "Order Status Update",
    };

    let subject = format!("{heading} — {clean_order_id} ({safe_site})");
    let total_str = format_cents_usd(order.total_cents);

    let mut ship_lines_text = Vec::new();
    let mut ship_lines_html = Vec::new();
    for shp in shipments {
        let st_lbl = match shp.shipment_status {
            crate::domain::cms::ops_commerce::part0::ShipmentStatus::LabelCreated => {
                "label_created"
            }
            crate::domain::cms::ops_commerce::part0::ShipmentStatus::InTransit => "in_transit",
            crate::domain::cms::ops_commerce::part0::ShipmentStatus::OutForDelivery => {
                "out_for_delivery"
            }
            crate::domain::cms::ops_commerce::part0::ShipmentStatus::Delivered => "delivered",
            crate::domain::cms::ops_commerce::part0::ShipmentStatus::Exception => "exception",
            crate::domain::cms::ops_commerce::part0::ShipmentStatus::Returned => "returned",
        };
        let latest = shp.events.last().map(|ev| ev.detail.as_str()).unwrap_or("");
        if latest.is_empty() {
            ship_lines_text.push(format!(
                "- Carrier: {} · Tracking #: {} · Status: {st_lbl}",
                shp.carrier, shp.tracking_number
            ));
            ship_lines_html.push(format!(
                "<li><strong>{}</strong> ({}) — Status: {}</li>",
                escape_html(&shp.carrier),
                escape_html(&shp.tracking_number),
                escape_html(st_lbl)
            ));
        } else {
            ship_lines_text.push(format!(
                "- Carrier: {} · Tracking #: {} · Status: {st_lbl} — {latest}",
                shp.carrier, shp.tracking_number
            ));
            ship_lines_html.push(format!(
                "<li><strong>{}</strong> ({}) — Status: {} — {}</li>",
                escape_html(&shp.carrier),
                escape_html(&shp.tracking_number),
                escape_html(st_lbl),
                escape_html(latest)
            ));
        }
    }

    let items_summary_text: String = order
        .items
        .iter()
        .map(|it| format!("- {}x {} ({})", it.quantity, it.title, it.sku))
        .collect::<Vec<_>>()
        .join("\n");
    let items_summary_html: String = order
        .items
        .iter()
        .map(|it| {
            format!(
                "<li>{}x {} <span style=\"color:#64748b\">({})</span></li>",
                it.quantity,
                escape_html(&it.title),
                escape_html(&it.sku)
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let ship_block_text = if ship_lines_text.is_empty() {
        String::new()
    } else {
        format!("\nShipments:\n{}\n", ship_lines_text.join("\n"))
    };
    let ship_block_html = if ship_lines_html.is_empty() {
        String::new()
    } else {
        format!(
            "<h3>Shipment Tracking</h3><ul>{}</ul>",
            ship_lines_html.join("")
        )
    };

    let text_body = format!(
        "{heading} ({safe_site})\n\
         Order ID: {}\n\
         Status: {:?} | Payment: {:?} | Fulfillment: {:?}\n\
         Total: {total_str}\n\n\
         Items:\n{items_summary_text}\
         {ship_block_text}\n\
         View live order status & tracking:\n{tracking_url}\n",
        order.order_id, order.status, order.payment_status, order.fulfillment_status,
    );

    let esc_url = escape_html(&tracking_url);
    let html_body = format!(
        "<div style=\"font-family:system-ui,-apple-system,sans-serif;max-width:600px;margin:0 auto;padding:20px;border:1px solid #e2e8f0;border-radius:12px;\">\
         <h2 style=\"margin:0 0 8px;color:#0f172a;\">{heading}</h2>\
         <p style=\"margin:0 0 12px;color:#475569;font-size:14px;\">Storefront: <strong>{}</strong> · Order <code>{}</code></p>\
         <p style=\"margin:0 0 12px;font-size:14px;\">Status: <strong>{:?}</strong> · Payment: <strong>{:?}</strong> · Fulfillment: <strong>{:?}</strong> · Total: <strong>{}</strong></p>\
         <h3 style=\"margin:14px 0 6px;font-size:14px;\">Items</h3>\
         <ul style=\"margin:0 0 12px;padding-left:18px;font-size:13px;\">{items_summary_html}</ul>\
         {ship_block_html}\
         <p style=\"margin:18px 0 0;\"><a href=\"{esc_url}\" style=\"display:inline-block;padding:10px 16px;background:#4f46e5;color:#ffffff;text-decoration:none;border-radius:8px;font-weight:600;font-size:13px;\">View Live Order &amp; Tracking</a></p>\
         <p style=\"margin:12px 0 0;font-size:11px;color:#64748b;\">Direct link: {esc_url}</p>\
         </div>",
        escape_html(&safe_site),
        escape_html(&order.order_id),
        order.status,
        order.payment_status,
        order.fulfillment_status,
        escape_html(&total_str),
    );

    (subject, text_body, html_body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::cms::ops_commerce::{
        FulfillmentStatus, OrderLineItem, OrderStatus, PaymentStatus,
    };

    #[test]
    fn email_rendering_escapes_html_and_extracts_order_id() {
        let now = Utc::now();
        let order = CmsOrder {
            order_id: "ord_alpha123456".to_string(),
            customer_id: "cust_1".to_string(),
            warehouse_id: "wh_1".to_string(),
            items: vec![OrderLineItem {
                product_id: "prod_1".to_string(),
                variant_id: None,
                sku: "SKU-1".to_string(),
                title: "Widget <Pro>".to_string(),
                quantity: 2,
                unit_price_cents: 2500,
                line_total_cents: 5000,
                offer_key: None,
                product_version: None,
                config_snapshot: None,
            }],
            subtotal_cents: 5000,
            discount_cents: 0,
            tax_cents: 413,
            shipping_cents: 1200,
            total_cents: 6613,
            promo_code: None,
            policy_version: "c17.v1".to_string(),
            idempotency_key: None,
            tracking_token: Some("otk_secret_token_999".to_string()),
            guest_token_hash: None,
            shipping_address: None,
            status: OrderStatus::Confirmed,
            fulfillment_status: FulfillmentStatus::Pending,
            payment_status: PaymentStatus::Authorized,
            created_at: now,
            updated_at: now,
        };
        let (subj, text, html) = render_order_email_content(
            "ACME <Store> & Co",
            "acme",
            "https://shop.example.com",
            "order_confirmation",
            &order,
            &[],
        );
        assert!(subj.contains("ord_alpha123456"));
        assert!(text.contains("otk_secret_token_999"));
        assert!(text.contains("$66.13"));
        assert!(html.contains("ACME &lt;Store&gt; &amp; Co"));
        assert!(html.contains("Widget &lt;Pro&gt;"));
        assert!(!html.contains("<Store>"));
        assert_eq!(
            extract_order_id_from_text("Hi, status on ord_alpha123456 please?"),
            Some("ord_alpha123456".to_string())
        );
        assert_eq!(extract_order_id_from_text("ord_short"), None);
    }
}
