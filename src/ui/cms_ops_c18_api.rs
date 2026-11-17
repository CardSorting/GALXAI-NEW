// [LAYER: UI]
//! Commission 18 Product Domain Integrity HTTP endpoints:
//! Authoritative Product Pages, Storefront Offer Resolution, Cart Revalidation,
//! Canonical Slug URL Resolution (200/301/404/410), Search & Category Discovery,
//! Compatibility/Cross-Sell Recommendations, Versioned Draft/Publish/Rollback/Retire/Merge,
//! Staged Resumable Imports, Projections Rebuild/Reconcile, and Data Quality Reports.

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::api::map_error;
use crate::domain::types::{
    ChangeProductSlugRequest, CommitImportBatchRequest, ConfigureVariantsRequest,
    CreateRelationshipRequest, MergeProductsRequest, OfferResolutionContext, ProductQueryContext,
    PublishProductRequest, RetireProductRequest, RollbackProductRequest, StageImportBatchRequest,
    UpdateProductDraftRequest,
};
use crate::execution::HeavensFabric;
use crate::ui::cms_ops_api::{ops_json, resolve_site_and_token, resolve_site_record};
use crate::ui::cms_ops_c17_api::guest_cart_token;

#[derive(Debug, Default, Deserialize)]
pub struct C18StorefrontQuery {
    #[serde(default)]
    pub storefront_id: Option<String>,
    #[serde(default)]
    pub market: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub page: Option<usize>,
    #[serde(default)]
    pub page_size: Option<usize>,
    #[serde(default)]
    pub limit: Option<usize>,
}

impl From<C18StorefrontQuery> for ProductQueryContext {
    fn from(v: C18StorefrontQuery) -> Self {
        Self {
            storefront: v.storefront_id,
            market: v.market,
            currency: v.currency,
            q: v.q,
            category: v.category,
            slug: v.slug,
            page: v.page,
            page_size: v.page_size,
            limit: v.limit,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ResolveSlugQuery {
    pub slug: String,
    #[serde(default)]
    pub storefront_id: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RevalidateCartQuery {
    #[serde(default)]
    pub storefront_id: Option<String>,
    #[serde(default)]
    pub market: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub promo_code: Option<String>,
}

pub fn cms_ops_c18_router() -> Router<HeavensFabric> {
    Router::new()
        // Customer Storefront / Discovery / Offer / URL Read Surfaces
        .route(
            "/v1/cms/sites/:slug/products/:product_id",
            get(get_product_page_handler),
        )
        .route(
            "/v1/cms/sites/:slug/products/:product_id/page",
            get(get_product_page_handler),
        )
        .route(
            "/v1/cms/sites/:slug/products/:product_id/variants",
            get(get_product_variants_handler),
        )
        .route(
            "/v1/cms/sites/:slug/products/:product_id/availability",
            get(get_product_availability_handler),
        )
        .route(
            "/v1/cms/sites/:slug/products/:product_id/recommendations",
            get(get_product_recommendations_handler),
        )
        .route(
            "/v1/cms/sites/:slug/products/:product_id/url",
            get(get_product_url_handler),
        )
        .route(
            "/v1/cms/sites/:slug/product-url/resolve",
            get(resolve_product_url_handler),
        )
        .route(
            "/v1/cms/sites/:slug/search/products",
            get(search_products_handler),
        )
        .route(
            "/v1/cms/sites/:slug/categories/:category_id/products",
            get(list_category_products_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/offers/resolve",
            post(resolve_offer_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/cart/revalidate",
            post(revalidate_cart_handler),
        )
        // Admin Catalog Authoring, Publication, Relationships, Imports & Projections
        .route(
            "/v1/cms/sites/:slug/ops/products/:product_id",
            get(get_admin_product_detail_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/draft",
            post(update_product_draft_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/quality",
            get(get_catalog_quality_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/merge",
            post(merge_products_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/:product_id/variants",
            post(configure_variants_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/:product_id/slug",
            post(change_product_slug_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/:product_id/publish",
            post(publish_product_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/:product_id/unpublish",
            post(unpublish_product_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/:product_id/rollback",
            post(rollback_product_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products/:product_id/retire",
            post(retire_product_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/relationships",
            post(create_relationship_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/imports/stage",
            post(stage_import_batch_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/imports/:batch_id/commit",
            post(commit_import_batch_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/projections/rebuild",
            post(rebuild_projections_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/projections/reconcile",
            post(reconcile_projections_handler),
        )
}

async fn get_product_page_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    Query(query): Query<C18StorefrontQuery>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let display_slug = app
        .published
        .as_ref()
        .filter(|p| p.is_published && !p.slug.trim().is_empty())
        .map(|p| p.slug.clone())
        .unwrap_or(slug);
    ops_json(StatusCode::OK, move || {
        let mut page =
            fabric
                .cms_ops
                .get_product_page(&site_key, &app.app_id, &product_id, query.into())?;
        page.canonical_url = format!("/v1/cms/sites/{display_slug}/products/{}", page.slug);
        if let Some(obj) = page.schema_org_json_ld.as_object_mut() {
            obj.insert(
                "url".to_string(),
                serde_json::Value::String(page.canonical_url.clone()),
            );
        }
        Ok(page)
    })
    .await
}

async fn get_product_variants_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .get_product_variants(&site_key, &app.app_id, &product_id)
    })
    .await
}

async fn get_product_availability_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .get_product_availability(&site_key, &app.app_id, &product_id)
    })
    .await
}

async fn get_product_recommendations_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    Query(query): Query<C18StorefrontQuery>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let sf = query.storefront_id.unwrap_or_else(|| "default".to_string());
    let mkt = query.market.unwrap_or_else(|| "US".to_string());
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .get_product_recommendations(&site_key, &app.app_id, &product_id, &sf, &mkt)
    })
    .await
}

async fn url_resolution_response<F>(display_slug: String, op: F) -> Response
where
    F: FnOnce() -> Result<crate::domain::types::UrlResolutionOutcome, crate::domain::FabricError>
        + Send
        + 'static,
{
    let res = tokio::task::spawn_blocking(move || {
        let mut out = op()?;
        if out.canonical_url.is_some() {
            if let Some(ref cslug) = out.canonical_slug {
                out.canonical_url = Some(format!("/v1/cms/sites/{display_slug}/products/{cslug}"));
            }
        }
        Ok(out)
    })
    .await;
    match res {
        Ok(Ok(outcome)) => {
            let status = StatusCode::from_u16(outcome.http_status).unwrap_or(StatusCode::OK);
            if outcome.http_status == 301 {
                if let Some(ref loc) = outcome.canonical_url {
                    if let Ok(hv) = header::HeaderValue::from_str(loc) {
                        return (
                            status,
                            [
                                (header::LOCATION, hv),
                                (
                                    header::CACHE_CONTROL,
                                    header::HeaderValue::from_static("no-store"),
                                ),
                            ],
                            Json(outcome),
                        )
                            .into_response();
                    }
                }
            }
            (status, [(header::CACHE_CONTROL, "no-store")], Json(outcome)).into_response()
        }
        Ok(Err(e)) => map_error(e),
        Err(je) => map_error(crate::domain::FabricError::Internal(format!(
            "ops execution task panicked: {je}"
        ))),
    }
}

async fn get_product_url_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    Query(query): Query<C18StorefrontQuery>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let display_slug = app
        .published
        .as_ref()
        .filter(|p| p.is_published && !p.slug.trim().is_empty())
        .map(|p| p.slug.clone())
        .unwrap_or(slug);
    let sf = query.storefront_id.unwrap_or_else(|| "default".to_string());
    url_resolution_response(display_slug, move || {
        fabric
            .cms_ops
            .get_product_url(&site_key, &app.app_id, &product_id, &sf)
    })
    .await
}

async fn resolve_product_url_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ResolveSlugQuery>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let display_slug = app
        .published
        .as_ref()
        .filter(|p| p.is_published && !p.slug.trim().is_empty())
        .map(|p| p.slug.clone())
        .unwrap_or(slug);
    let sf = query.storefront_id.unwrap_or_else(|| "default".to_string());
    let target = query.slug;
    url_resolution_response(display_slug, move || {
        fabric
            .cms_ops
            .resolve_product_url(&site_key, &app.app_id, &target, &sf)
    })
    .await
}

async fn search_products_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Query(query): Query<C18StorefrontQuery>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .search_products(&site_key, &app.app_id, query.into())
    })
    .await
}

async fn list_category_products_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, category_id)): Path<(String, String)>,
    headers: HeaderMap,
    Query(query): Query<C18StorefrontQuery>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .list_category_products(&site_key, &app.app_id, &category_id, query.into())
    })
    .await
}

async fn resolve_offer_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(ctx): Json<OfferResolutionContext>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.resolve_offer(&site_key, &app.app_id, ctx)
    })
    .await
}

async fn revalidate_cart_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    body: Option<Json<RevalidateCartQuery>>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let tok = crate::ui::cms_ops_api::extract_portal_token(&headers).ok();
    let gtok = guest_cart_token(&headers);
    let q = body.map(|b| b.0).unwrap_or_default();
    let sf = q.storefront_id.unwrap_or_else(|| "default".to_string());
    let mkt = q.market.unwrap_or_else(|| "US".to_string());
    let cur = q.currency.unwrap_or_else(|| "USD".to_string());
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.revalidate_cart(
            &site_key,
            &app.app_id,
            tok.as_deref(),
            gtok.as_deref(),
            &sf,
            &mkt,
            &cur,
            q.promo_code.as_deref(),
        )
    })
    .await
}

async fn get_admin_product_detail_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .get_product_detail(&site_key, &app.app_id, &token, &product_id)
    })
    .await
}

async fn update_product_draft_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<UpdateProductDraftRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.update_product_draft(&site_key, &token, req)
    })
    .await
}

async fn configure_variants_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<ConfigureVariantsRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .configure_variants(&site_key, &token, &product_id, req)
    })
    .await
}

async fn change_product_slug_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<ChangeProductSlugRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .change_product_slug(&site_key, &token, &product_id, req)
    })
    .await
}

async fn publish_product_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    body: Option<Json<PublishProductRequest>>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let req = body.map(|b| b.0).unwrap_or_default();
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .publish_product(&site_key, &token, &product_id, req)
    })
    .await
}

async fn unpublish_product_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .unpublish_product(&site_key, &token, &product_id)
    })
    .await
}

async fn rollback_product_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<RollbackProductRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .rollback_product(&site_key, &token, &product_id, req)
    })
    .await
}

async fn retire_product_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, product_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<RetireProductRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .retire_product(&site_key, &token, &product_id, req)
    })
    .await
}

async fn merge_products_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<MergeProductsRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.merge_products(&site_key, &token, req)
    })
    .await
}

async fn create_relationship_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<CreateRelationshipRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::CREATED, move || {
        fabric
            .cms_ops
            .create_product_relationship(&site_key, &token, req)
    })
    .await
}

async fn stage_import_batch_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<StageImportBatchRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::CREATED, move || {
        fabric.cms_ops.stage_import_batch(&site_key, &token, req)
    })
    .await
}

async fn commit_import_batch_handler(
    State(fabric): State<HeavensFabric>,
    Path((slug, batch_id)): Path<(String, String)>,
    headers: HeaderMap,
    body: Option<Json<CommitImportBatchRequest>>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let req = body.map(|b| b.0).unwrap_or_default();
    ops_json(StatusCode::OK, move || {
        fabric
            .cms_ops
            .commit_import_batch(&site_key, &token, &batch_id, req)
    })
    .await
}

async fn rebuild_projections_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.rebuild_projections(&site_key, &token)
    })
    .await
}

async fn reconcile_projections_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.reconcile_projections(&site_key, &token)
    })
    .await
}

async fn get_catalog_quality_handler(
    State(fabric): State<HeavensFabric>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    ops_json(StatusCode::OK, move || {
        fabric.cms_ops.get_catalog_quality(&site_key, &token)
    })
    .await
}
