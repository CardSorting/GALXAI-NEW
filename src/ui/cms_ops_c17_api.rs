// [LAYER: UI]
//! Commission 17 Enterprise Operations HTTP handlers: Cart, Guest/Auth Checkout,
//! Promotions, Warehouse Transfers, Reservation Expiry, Payment Capture/Webhooks,
//! Carrier Tracking Events, and Operational Exceptions.

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;

use crate::api::map_error;
use crate::domain::cms::{
    AddCartItemRequest, CartSyncRequest, CheckoutCartRequest, CmsAppRecord, CreatePromotionRequest,
    InboundOrderEmailRequest, OrderTrackingQuery, PaymentWebhookRequest,
    RecordShipmentEventRequest, ResolveExceptionRequest, TransferInventoryRequest,
    UpdateCartItemRequest, ValidatePromoRequest,
};
use crate::execution::HeavensFabric;
use crate::plumbing::crypto::{verify_adyen_webhook_hmac, verify_stripe_webhook_signature};
use crate::ui::cms_api::{is_valid_host_header, trust_forwarded_host};
use crate::ui::cms_ops_api::{
    extract_portal_token, ops_json, ops_json_d1, resolve_site_and_token, resolve_site_record,
};

pub fn cms_ops_c17_router() -> Router<HeavensFabric> {
    Router::new()
        .route("/v1/cms/sites/:slug/ops/cart", get(get_cart_handler))
        .route("/v1/cms/sites/:slug/ops/cart/sync", post(sync_cart_handler))
        .route(
            "/v1/cms/sites/:slug/ops/cart/items",
            post(add_cart_item_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/cart/items/:product_id",
            delete(remove_cart_item_handler)
                .put(update_cart_item_handler)
                .patch(update_cart_item_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/cart/checkout",
            post(checkout_cart_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/promotions",
            post(create_promotion_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/promotions/validate",
            post(validate_promotion_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/inventory/transfer",
            post(transfer_inventory_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/inventory/expire-reservations",
            post(expire_reservations_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/orders/:order_id/capture",
            post(capture_payment_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/orders/:order_id/tracking",
            get(get_order_tracking_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/orders/:order_id/reorder",
            post(reorder_into_cart_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/orders/:order_id/request-link",
            post(request_order_tracking_link_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/orders/:order_id/resend-email",
            post(resend_order_email_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/emails",
            get(list_order_emails_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/payments/webhook",
            post(payment_webhook_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/shipments/:shipment_id/events",
            post(record_shipment_event_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/exceptions/:exception_id/resolve",
            post(resolve_exception_handler),
        )
        .route(
            "/internal/cms/ops/expire-reservations",
            post(internal_expire_all_reservations_handler),
        )
        .route(
            "/internal/cms/ops/inbound-email",
            post(internal_inbound_email_handler),
        )
}

pub(crate) fn guest_cart_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-cart-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

pub(crate) fn sync_app_branding(fabric: &HeavensFabric, app: &CmsAppRecord, fallback_slug: &str) {
    let published = app.published.as_ref().filter(|p| p.is_published);
    let public_slug = published
        .filter(|p| !p.slug.trim().is_empty())
        .map(|p| p.slug.trim())
        .unwrap_or(fallback_slug);
    let published_url = published
        .map(|p| p.published_url.as_str())
        .filter(|u| !u.trim().is_empty());
    fabric.cms_ops.ensure_site_branding(
        &app.app_id,
        &app.app_id,
        public_slug,
        &app.name,
        published_url,
    );
}

pub(crate) fn derive_public_base_url(headers: &HeaderMap, app: Option<&CmsAppRecord>) -> String {
    if let Ok(base) = std::env::var("GALXAI_PUBLIC_BASE_URL") {
        let trimmed = base.trim().trim_end_matches('/');
        if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
            && !trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return trimmed.to_string();
        }
    }
    let forwarded_host = if trust_forwarded_host() {
        headers.get("x-forwarded-host")
    } else {
        None
    };
    if let Some(host) = forwarded_host
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|h| is_valid_host_header(h))
    {
        let forwarded_proto = if trust_forwarded_host() {
            headers
                .get("x-forwarded-proto")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.split(',').next())
                .map(str::trim)
                .filter(|p| *p == "http" || *p == "https")
        } else {
            None
        };
        let proto = forwarded_proto.unwrap_or_else(|| {
            if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
                "http"
            } else {
                "https"
            }
        });
        return format!("{proto}://{host}");
    }
    if let Some(pub_url) = app
        .and_then(|a| a.published.as_ref())
        .filter(|p| p.is_published)
        .map(|p| p.published_url.trim().trim_end_matches('/'))
        .filter(|u| {
            (u.starts_with("https://") || u.starts_with("http://"))
                && !u.chars().any(|c| c.is_control() || c.is_whitespace())
        })
    {
        return pub_url.to_string();
    }
    "http://127.0.0.1:8080".to_string()
}

async fn get_cart_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let tok = extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .get_or_create_cart(&site_key, &app.app_id, tok.as_deref(), gtok.as_deref())
    })
    .await
}

async fn add_cart_item_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<AddCartItemRequest>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let tok = extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.add_cart_item(&site_key, &app.app_id, tok.as_deref(), gtok.as_deref(), req)
    })
    .await
}

#[derive(Debug, Default, Deserialize)]
struct RemoveCartItemQuery {
    #[serde(default)]
    variant_id: Option<String>,
}

async fn update_cart_item_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<UpdateCartItemRequest>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let tok = extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.set_cart_item_quantity(
            &site_key,
            &app.app_id,
            tok.as_deref(),
            gtok.as_deref(),
            &product_id,
            req.variant_id.as_deref(),
            req.quantity,
        )
    })
    .await
}

async fn remove_cart_item_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    Query(query): Query<RemoveCartItemQuery>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let tok = extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.remove_cart_item(
            &site_key,
            &app.app_id,
            tok.as_deref(),
            gtok.as_deref(),
            &product_id,
            query.variant_id.as_deref(),
        )
    })
    .await
}

async fn checkout_cart_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<CheckoutCartRequest>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    sync_app_branding(&fabric, &app, &slug);
    let tok = extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::CREATED, ops.clone(), move || {
        ops.checkout_cart(&site_key, &app.app_id, tok.as_deref(), gtok.as_deref(), req)
    })
    .await
}

async fn create_promotion_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<CreatePromotionRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::CREATED, move || {
        fabric.cms_ops.create_promotion(&site_key, &token, req)
    })
    .await
}

async fn validate_promotion_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<ValidatePromoRequest>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .validate_promotion(&site_key, &app.app_id, req)
    })
    .await
}

async fn transfer_inventory_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<TransferInventoryRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.transfer_inventory(&site_key, &token, req)
    })
    .await
}

async fn expire_reservations_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        let released = fabric.cms_ops.expire_reservations(&site_key, &token)?;
        Ok(serde_json::json!({ "released": released }))
    })
    .await
}

async fn capture_payment_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, order_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    sync_app_branding(&fabric, &app, &slug);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.capture_payment(&site_key, &token, &order_id)
    })
    .await
}

fn verify_payment_webhook_headers(headers: &HeaderMap, raw_body: &[u8]) -> Result<(), String> {
    let stripe_sig = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let adyen_sig = headers
        .get("x-adyen-signature")
        .or_else(|| headers.get("hmacsignature"))
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let stripe_secret = std::env::var("GALXAI_STRIPE_WEBHOOK_SECRET")
        .or_else(|_| std::env::var("STRIPE_WEBHOOK_SECRET"))
        .or_else(|_| std::env::var("GALXAI_PAYMENT_WEBHOOK_SECRET"))
        .ok()
        .filter(|s| !s.trim().is_empty());
    let adyen_secret = std::env::var("GALXAI_ADYEN_HMAC_KEY")
        .or_else(|_| std::env::var("ADYEN_HMAC_KEY"))
        .or_else(|_| std::env::var("GALXAI_PAYMENT_WEBHOOK_SECRET"))
        .ok()
        .filter(|s| !s.trim().is_empty());
    let require_sig = std::env::var("GALXAI_REQUIRE_WEBHOOK_SIGNATURE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
        || std::env::var("GALXAI_CLOUDFLARE")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

    if let Some(sig) = stripe_sig {
        let secret = stripe_secret
            .as_deref()
            .ok_or_else(|| "stripe webhook secret not configured".to_string())?;
        return verify_stripe_webhook_signature(secret, sig, raw_body, Utc::now().timestamp(), 300)
            .map_err(|e| e.to_string());
    }
    if let Some(sig) = adyen_sig {
        let secret = adyen_secret
            .as_deref()
            .ok_or_else(|| "adyen hmac key not configured".to_string())?;
        return verify_adyen_webhook_hmac(secret, sig, raw_body).map_err(|e| e.to_string());
    }
    if require_sig || stripe_secret.is_some() || adyen_secret.is_some() {
        return Err(
            "missing Stripe-Signature or X-Adyen-Signature webhook HMAC header".to_string(),
        );
    }
    Ok(())
}

const MAX_WEBHOOK_BODY_BYTES: usize = 256 * 1024;

async fn payment_webhook_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Response {
    if raw_body.len() > MAX_WEBHOOK_BODY_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(serde_json::json!({
                "error": { "code": "payload_too_large", "message": "webhook payload exceeds 256 KiB limit" }
            })),
        )
            .into_response();
    }
    if let Err(reason) = verify_payment_webhook_headers(&headers, &raw_body) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": { "code": "invalid_webhook_signature", "message": reason }
            })),
        )
            .into_response();
    }
    let req: PaymentWebhookRequest = match serde_json::from_slice(&raw_body) {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error": { "code": "invalid_json", "message": format!("invalid webhook JSON: {e}") }
                })),
            )
                .into_response();
        }
    };
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    sync_app_branding(&fabric, &app, &slug);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.process_payment_webhook(&site_key, &app.app_id, req)
    })
    .await
}

async fn internal_expire_all_reservations_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    if !crate::api::verify_internal_secret(&headers) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": { "code": "unauthorized", "message": "unauthorized internal request" }
            })),
        )
            .into_response();
    }
    ops_json(StatusCode::OK, move || {
        let (sites_swept, released) = fabric.cms_ops.expire_all_reservations()?;
        Ok(serde_json::json!({ "sites_swept": sites_swept, "released": released }))
    })
    .await
}

async fn record_shipment_event_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, shipment_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<RecordShipmentEventRequest>,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    sync_app_branding(&fabric, &app, &slug);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.record_shipment_event(&site_key, &token, &shipment_id, req)
    })
    .await
}

async fn resolve_exception_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, exception_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<ResolveExceptionRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .resolve_exception(&site_key, &token, &exception_id, req)
    })
    .await
}

async fn get_order_tracking_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, order_id)): Path<(String, String)>,
    Query(query): Query<OrderTrackingQuery>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let tok = extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.lookup_order_tracking(
            &site_key,
            &app.app_id,
            tok.as_deref(),
            gtok.as_deref(),
            &order_id,
            query,
        )
    })
    .await
}

async fn reorder_into_cart_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, order_id)): Path<(String, String)>,
    Query(mut query): Query<OrderTrackingQuery>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Response {
    if !raw_body.is_empty() {
        match serde_json::from_slice::<OrderTrackingQuery>(&raw_body) {
            Ok(body_q) => {
                if query.email.is_none() {
                    query.email = body_q.email;
                }
                if query.order_token.is_none() {
                    query.order_token = body_q.order_token;
                }
            }
            Err(e) => {
                return map_error(crate::domain::types::FabricError::BadRequest(format!(
                    "invalid JSON payload: {e}"
                )));
            }
        }
    }
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    sync_app_branding(&fabric, &app, &slug);
    let tok = extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.reorder_into_cart(
            &site_key,
            &app.app_id,
            tok.as_deref(),
            gtok.as_deref(),
            &order_id,
            query,
        )
    })
    .await
}

#[derive(Debug, Default, Deserialize)]
struct EmailListQuery {
    #[serde(default)]
    order_id: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct InboundEmailQuery {
    #[serde(default)]
    slug: Option<String>,
}

async fn sync_cart_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<CartSyncRequest>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    sync_app_branding(&fabric, &app, &slug);
    let tok = extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.sync_cart(&site_key, &app.app_id, tok.as_deref(), gtok.as_deref(), req)
    })
    .await
}

async fn request_order_tracking_link_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, order_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    sync_app_branding(&fabric, &app, &slug);
    let base_url = derive_public_base_url(&headers, Some(&app));
    ops_json(StatusCode::ACCEPTED, move || {
        fabric
            .cms_ops
            .request_order_tracking_link(&site_key, &app.app_id, &order_id, &base_url)
    })
    .await
}

async fn resend_order_email_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, order_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    sync_app_branding(&fabric, &app, &slug);
    let base_url = derive_public_base_url(&headers, Some(&app));
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .resend_order_email(&site_key, &app.app_id, &token, &order_id, &base_url)
    })
    .await
}

async fn list_order_emails_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    Query(query): Query<EmailListQuery>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    sync_app_branding(&fabric, &app, &slug);
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .list_order_emails(&site_key, &app.app_id, &token, query.order_id.as_deref())
    })
    .await
}

async fn internal_inbound_email_handler(
    State(fabric): State<HeavensFabric>,
    Query(query): Query<InboundEmailQuery>,
    headers: HeaderMap,
    Json(req): Json<InboundOrderEmailRequest>,
) -> Response {
    if !crate::api::verify_internal_secret(&headers) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": { "code": "unauthorized", "message": "unauthorized internal request" }
            })),
        )
            .into_response();
    }
    let slug = match query
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => s.to_string(),
        None => {
            return map_error(crate::domain::types::FabricError::BadRequest(
                "slug query parameter is required".to_string(),
            ));
        }
    };
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    sync_app_branding(&fabric, &app, &slug);
    let base_url = derive_public_base_url(&headers, Some(&app));
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .ingest_inbound_email(&site_key, &app.app_id, req, &base_url)
    })
    .await
}
