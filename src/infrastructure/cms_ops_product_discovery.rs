// [LAYER: INFRASTRUCTURE]
//! Commission 18 Offer Resolution, Cart Revalidation, Product Pages, URL Resolution,
//! Search, Recommendations, and Projection Rebuild / Reconciliation.

use std::collections::BTreeMap;

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::domain::types::{
    calculate_promo_discount_cents, validate_product_configuration, CartLineValidation,
    CartRevalidationReport, CartRevalidationStatus, CmsProduct, CmsProductVariant, FabricError,
    InventoryLevel, OfferResolutionContext, OpsSiteState, ProductLifecycleStatus,
    ProductPageResponse, ProductQueryContext, ProductSearchResponse, PublishState, ResolvedOffer,
    UrlResolutionOutcome,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

impl CmsOpsStore {
    pub(crate) fn product_storefront_eligible(
        prod: &CmsProduct,
        storefront_id: &str,
        market: &str,
        now: chrono::DateTime<Utc>,
    ) -> Result<(), String> {
        if prod.status != ProductLifecycleStatus::Active || !prod.active {
            return Err("product is archived or inactive".to_string());
        }
        if !prod
            .publish_state
            .is_customer_visible(prod.scheduled_publish_at, now)
        {
            return Err(format!("product is in {:?} state", prod.publish_state));
        }
        if !prod.storefront_visibility.is_empty() {
            let Some(markets) = prod.storefront_visibility.get(storefront_id) else {
                return Err(format!(
                    "product not visible on storefront '{storefront_id}'"
                ));
            };
            if !markets.is_empty()
                && !markets
                    .iter()
                    .any(|m| m == "*" || m.eq_ignore_ascii_case(market))
            {
                return Err(format!(
                    "product not available in market '{market}' for storefront '{storefront_id}'"
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn resolve_offer_on_state(
        state: &OpsSiteState,
        ctx: &OfferResolutionContext,
    ) -> Result<ResolvedOffer, FabricError> {
        let now = Utc::now();
        let prod = state
            .products
            .iter()
            .find(|p| p.product_id == ctx.product_id)
            .ok_or_else(|| FabricError::NotFound("product not found".to_string()))?;

        let pub_snap = prod.published_snapshot.as_ref();
        let mut eligible = true;
        let mut ineligible_reason: Option<String> = None;
        if let Err(msg) =
            Self::product_storefront_eligible(prod, &ctx.storefront_id, &ctx.market, now)
        {
            eligible = false;
            ineligible_reason = Some(msg);
        }

        let (base_price, var_sku, var_ver, min_qty, max_qty) = if let Some(ref vid) = ctx.variant_id
        {
            if let Some(var) = prod.variants.iter().find(|v| v.variant_id == *vid) {
                if var.retired {
                    eligible = false;
                    ineligible_reason = Some(format!("variant '{vid}' has been retired"));
                }
                (
                    var.price_cents,
                    var.sku.clone(),
                    var.version,
                    var.min_qty.max(1),
                    var.max_qty,
                )
            } else {
                eligible = false;
                ineligible_reason = Some(format!("variant '{vid}' not found"));
                (prod.price_cents, prod.sku.clone(), prod.version, 1, None)
            }
        } else {
            let p = pub_snap.map(|s| s.price_cents).unwrap_or(prod.price_cents);
            (p, prod.sku.clone(), prod.version, 1, None)
        };
        let eff_qty = ctx.quantity.max(1);
        if eligible && (eff_qty < min_qty || max_qty.is_some_and(|mx| eff_qty > mx)) {
            eligible = false;
            ineligible_reason = Some(format!(
                "quantity {eff_qty} outside allowed bounds ({min_qty}..={})",
                max_qty.unwrap_or(999)
            ));
        }

        let mut price_cents = base_price;
        let mut currency = pub_snap
            .map(|s| s.currency.clone())
            .unwrap_or_else(|| prod.currency.clone());
        let mut price_basis = "base_catalog".to_string();

        // Precedence rule: best priority PriceBookEntry matching storefront + market + currency + segment
        let target_currency = if ctx.currency.trim().is_empty() {
            currency.as_str()
        } else {
            ctx.currency.trim()
        };
        let mut matching_books: Vec<_> = prod
            .price_books
            .iter()
            .filter(|pb| {
                (pb.storefront_id == ctx.storefront_id || pb.storefront_id == "*")
                    && (pb.market.eq_ignore_ascii_case(&ctx.market) || pb.market == "*")
                    && pb.currency.eq_ignore_ascii_case(target_currency)
                    && (pb.segment.is_none()
                        || pb.segment.as_deref() == ctx.customer_segment.as_deref())
            })
            .collect();
        matching_books.sort_by_key(|pb| {
            (
                std::cmp::Reverse(pb.priority),
                std::cmp::Reverse(pb.storefront_id != "*"),
                std::cmp::Reverse(pb.market != "*"),
            )
        });
        if let Some(best) = matching_books.first() {
            price_cents = best.unit_price_cents;
            currency = best.currency.clone();
            price_basis = format!("price_book:{}", best.price_book_id);
        }

        let config_snap = if let Some(ref schema) = prod.config_schema {
            if !ctx.selections.is_empty() || schema.options.iter().any(|o| o.required) {
                match validate_product_configuration(schema, &ctx.selections, price_cents) {
                    Ok(cfg) => {
                        price_cents = cfg.effective_price_cents;
                        Some(cfg)
                    }
                    Err(err) => {
                        eligible = false;
                        ineligible_reason = Some(err.to_string());
                        None
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        let promo_code = ctx
            .promo_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase());
        let mut promo_discount = 0i64;
        if let Some(ref code) = promo_code {
            let line_sub = price_cents.saturating_mul(ctx.quantity.max(1));
            let promo_eval_sub = ctx.cart_subtotal_cents.unwrap_or(line_sub);
            if let Some(promo) = state
                .promotions
                .iter()
                .find(|p| p.code.eq_ignore_ascii_case(code))
            {
                match calculate_promo_discount_cents(promo, promo_eval_sub, now) {
                    Ok(_) => {
                        if let Ok(line_d) = calculate_promo_discount_cents(
                            &crate::domain::types::CmsPromotion {
                                min_order_cents: 0,
                                ..promo.clone()
                            },
                            line_sub,
                            now,
                        ) {
                            promo_discount = line_d;
                        }
                    }
                    Err(e) => {
                        eligible = false;
                        ineligible_reason = Some(e.to_string());
                    }
                }
            } else {
                eligible = false;
                ineligible_reason = Some(format!("promotion '{code}' not found"));
            }
        }

        let available_qty: i64 = state
            .inventory
            .iter()
            .filter(|l| l.product_id == prod.product_id)
            .map(InventoryLevel::available)
            .sum();
        let availability_confirmed = available_qty >= ctx.quantity.max(1);
        if eligible && !availability_confirmed {
            eligible = false;
            ineligible_reason = Some(format!(
                "insufficient available inventory (available {available_qty}, requested {})",
                ctx.quantity
            ));
        }

        let pub_ver = prod.published_version.unwrap_or(prod.version);
        let offer_key = format!(
            "ofr:{}:{}:{}:{}:{}:{}:v{pub_ver}:vv{var_ver}",
            prod.product_id,
            var_sku,
            ctx.storefront_id,
            ctx.market,
            price_cents,
            promo_code.as_deref().unwrap_or("none")
        );

        Ok(ResolvedOffer {
            offer_key,
            product_id: prod.product_id.clone(),
            variant_id: ctx.variant_id.clone(),
            variant_sku: var_sku,
            variant_version: var_ver,
            storefront_id: ctx.storefront_id.clone(),
            market: ctx.market.clone(),
            currency,
            unit_price_cents: price_cents,
            price_basis,
            tax_treatment: "standard_taxable".to_string(),
            promo_code,
            promo_discount_cents: promo_discount,
            available_qty,
            availability_confirmed,
            min_qty,
            max_qty,
            policy_version: state.policy_version.clone(),
            product_version: pub_ver,
            source_version: state.state_version,
            eligible,
            ineligible_reason,
            evaluated_at: now,
            expires_at: now + Duration::minutes(15),
            config_snapshot: config_snap,
        })
    }

    pub(crate) fn revalidate_cart_on_state(
        state: &OpsSiteState,
        cart: &crate::domain::types::CmsCart,
        storefront_id: &str,
        market: &str,
        currency: &str,
        promo_override: Option<&str>,
    ) -> Result<CartRevalidationReport, FabricError> {
        let now = Utc::now();
        let cart_subtotal: i64 = cart.items.iter().fold(0i64, |acc, it| {
            acc.saturating_add(it.unit_price_cents.saturating_mul(it.quantity.max(1)))
        });
        let customer_segment =
            Self::resolve_cart_customer_segment(state, cart.customer_user_id.as_deref());
        let mut lines = Vec::with_capacity(cart.items.len());
        let mut overall = CartRevalidationStatus::CurrentValid;
        for item in &cart.items {
            let eff_promo = promo_override
                .map(str::to_string)
                .or_else(|| item.promo_code.clone())
                .or_else(|| cart.promo_code.clone());
            let ctx = OfferResolutionContext {
                product_id: item.product_id.clone(),
                variant_id: item.variant_id.clone(),
                storefront_id: item
                    .storefront_id
                    .clone()
                    .unwrap_or_else(|| storefront_id.to_string()),
                market: item.market.clone().unwrap_or_else(|| market.to_string()),
                currency: currency.to_string(),
                customer_segment: customer_segment.clone(),
                quantity: item.quantity,
                promo_code: eff_promo.clone(),
                selections: item
                    .config_snapshot
                    .as_ref()
                    .map(|c| c.selections.clone())
                    .unwrap_or_default(),
                cart_subtotal_cents: Some(cart_subtotal),
            };
            let offer = Self::resolve_offer_on_state(state, &ctx)?;
            let mut status = CartRevalidationStatus::CurrentValid;
            let mut reason = offer.ineligible_reason.clone();
            if !offer.availability_confirmed && offer.available_qty < item.quantity {
                status = CartRevalidationStatus::Unavailable;
            } else if !offer.eligible {
                status = if reason
                    .as_deref()
                    .is_some_and(|r| r.contains("promotion") || r.contains("expired"))
                {
                    CartRevalidationStatus::TermsChangedActionRequired
                } else {
                    CartRevalidationStatus::Ineligible
                };
            } else if offer.unit_price_cents != item.unit_price_cents
                || offer.variant_sku != item.sku
            {
                status = CartRevalidationStatus::TermsChangedActionRequired;
                reason = Some(format!(
                    "offer terms changed (price {} -> {}, sku {} -> {})",
                    item.unit_price_cents, offer.unit_price_cents, item.sku, offer.variant_sku
                ));
            }
            if status != CartRevalidationStatus::CurrentValid {
                overall = status;
            }
            lines.push(CartLineValidation {
                product_id: item.product_id.clone(),
                variant_id: item.variant_id.clone(),
                status,
                reason,
                old_unit_price_cents: item.unit_price_cents,
                new_unit_price_cents: offer.unit_price_cents,
                old_sku: item.sku.clone(),
                new_sku: offer.variant_sku,
            });
        }
        Ok(CartRevalidationReport {
            overall_status: overall,
            lines,
            validated_at: now,
            quote_id: Some(format!("quote_{}", Uuid::new_v4().simple())),
            quote_expires_at: Some(now + Duration::minutes(15)),
        })
    }

    pub(crate) fn resolve_offer_impl(
        &self,
        slug: &str,
        app_id: &str,
        ctx: OfferResolutionContext,
    ) -> Result<ResolvedOffer, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        Self::resolve_offer_on_state(&state, &ctx)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn revalidate_cart_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        storefront_id: &str,
        market: &str,
        currency: &str,
        promo_code: Option<&str>,
    ) -> Result<CartRevalidationReport, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        let cart = state
            .carts
            .iter()
            .find(|c| {
                c.status == crate::domain::types::CartStatus::Active
                    && ((uid.is_some() && c.customer_user_id == uid)
                        || (ghash.is_some() && c.guest_token_hash == ghash))
            })
            .ok_or_else(|| FabricError::NotFound("active cart not found".to_string()))?;
        Self::revalidate_cart_on_state(&state, cart, storefront_id, market, currency, promo_code)
    }

    pub(crate) fn get_product_detail_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        product_id: &str,
    ) -> Result<CmsProduct, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let mut state = self.load_for_write(slug, app_id)?;
        let _ = self.authorize_and_audit(
            slug,
            &mut state,
            token,
            "products.detail.read",
            "product",
            Some(product_id),
            crate::domain::types::CmsPermission::CatalogRead,
        )?;
        state
            .products
            .iter()
            .find(|p| p.product_id == product_id)
            .cloned()
            .ok_or_else(|| FabricError::NotFound("product not found".to_string()))
    }

    pub(crate) fn get_product_page_impl(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        q: ProductQueryContext,
    ) -> Result<ProductPageResponse, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let now = Utc::now();
        let prod = state
            .products
            .iter()
            .find(|p| p.product_id == product_id || p.slug == product_id)
            .ok_or_else(|| FabricError::NotFound("product not found".to_string()))?;
        let sf = q.storefront.as_deref().unwrap_or("default");
        let market = q.market.as_deref().unwrap_or("US");
        if prod.publish_state == PublishState::Retired {
            return Err(FabricError::Gone("product has been retired".to_string()));
        }
        if let Err(msg) = Self::product_storefront_eligible(prod, sf, market, now) {
            return Err(FabricError::NotFound(msg));
        }
        // Serve ONLY the published immutable snapshot, never uncommitted draft content.
        let snap = prod.published_snapshot.as_ref();
        let canon_slug = snap
            .map(|s| s.slug.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| prod.slug.clone());
        let ctx = OfferResolutionContext {
            product_id: prod.product_id.clone(),
            variant_id: None,
            storefront_id: sf.to_string(),
            market: market.to_string(),
            currency: q.currency.unwrap_or_else(|| prod.currency.clone()),
            ..Default::default()
        };
        let offer = Self::resolve_offer_on_state(&state, &ctx)?;
        let title = snap
            .map(|s| s.content.title.clone())
            .unwrap_or_else(|| prod.title.clone());
        let desc = snap
            .map(|s| s.content.description_html.clone())
            .unwrap_or_default();
        let canonical_url = format!("/v1/cms/sites/{slug}/products/{canon_slug}");
        Ok(ProductPageResponse {
            product_id: prod.product_id.clone(),
            slug: canon_slug,
            canonical_url: canonical_url.clone(),
            title: title.clone(),
            description_html: desc,
            category: prod.category.clone(),
            price_cents: offer.unit_price_cents,
            currency: offer.currency.clone(),
            publish_state: format!("{:?}", prod.publish_state),
            published_version: prod.published_version.unwrap_or(prod.version),
            variants: snap
                .map(|s| s.variants.clone())
                .unwrap_or_else(|| prod.variants.clone())
                .into_iter()
                .filter(|v| !v.retired)
                .collect(),
            available_qty: offer.available_qty,
            storefront_id: sf.to_string(),
            market: market.to_string(),
            schema_org_json_ld: serde_json::json!({
                "@context": "https://schema.org",
                "@type": "Product",
                "name": title,
                "sku": prod.sku,
                "url": canonical_url,
                "offers": {
                    "@type": "Offer",
                    "priceCurrency": offer.currency,
                    "price": format!("{:.2}", offer.unit_price_cents as f64 / 100.0),
                    "availability": if offer.available_qty > 0 { "https://schema.org/InStock" } else { "https://schema.org/OutOfStock" }
                }
            }),
            evaluated_at: now,
        })
    }

    pub(crate) fn get_product_variants_impl(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
    ) -> Result<Vec<CmsProductVariant>, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let now = Utc::now();
        let prod = state
            .products
            .iter()
            .find(|p| p.product_id == product_id || p.slug == product_id)
            .ok_or_else(|| FabricError::NotFound("product not found".to_string()))?;
        if prod.status != ProductLifecycleStatus::Active
            || !prod.active
            || !prod
                .publish_state
                .is_customer_visible(prod.scheduled_publish_at, now)
        {
            return Err(FabricError::NotFound(
                "product is not published".to_string(),
            ));
        }
        let source = prod
            .published_snapshot
            .as_ref()
            .map(|s| &s.variants)
            .unwrap_or(&prod.variants);
        Ok(source.iter().filter(|v| !v.retired).cloned().collect())
    }

    pub(crate) fn get_product_availability_impl(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
    ) -> Result<serde_json::Value, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let prod = state
            .products
            .iter()
            .find(|p| p.product_id == product_id || p.slug == product_id)
            .ok_or_else(|| FabricError::NotFound("product not found".to_string()))?;
        let avail: i64 = state
            .inventory
            .iter()
            .filter(|l| l.product_id == prod.product_id)
            .map(InventoryLevel::available)
            .sum();
        Ok(serde_json::json!({
            "product_id": prod.product_id,
            "available_qty": avail,
            "publish_state": prod.publish_state,
            "purchasable": avail > 0 && prod.publish_state.is_customer_visible(prod.scheduled_publish_at, Utc::now()),
            "evaluated_at": Utc::now(),
        }))
    }

    fn follow_retired_chain<'a>(
        products: &'a [CmsProduct],
        mut prod: &'a CmsProduct,
    ) -> &'a CmsProduct {
        let mut visited_ids = vec![prod.product_id.clone()];
        while let Some(ref next_id) = prod.retired_into_product_id {
            if visited_ids.iter().any(|id| id == next_id) || visited_ids.len() >= 16 {
                break;
            }
            if let Some(target) = products.iter().find(|p| &p.product_id == next_id) {
                visited_ids.push(target.product_id.clone());
                prod = target;
            } else {
                break;
            }
        }
        prod
    }

    pub(crate) fn resolve_product_url_impl(
        &self,
        slug: &str,
        app_id: &str,
        target_slug: &str,
        storefront_id: &str,
    ) -> Result<UrlResolutionOutcome, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let norm = crate::domain::types::normalize_product_slug(target_slug)?;
        let Some(entry) = state
            .slug_registry
            .iter()
            .find(|e| e.storefront_id == storefront_id && e.slug == norm)
            .or_else(|| state.slug_registry.iter().find(|e| e.slug == norm))
        else {
            return Ok(UrlResolutionOutcome {
                status: "not_found".to_string(),
                product_id: None,
                canonical_slug: None,
                canonical_url: None,
                http_status: 404,
            });
        };
        let Some(prod) = state
            .products
            .iter()
            .find(|p| p.product_id == entry.product_id)
        else {
            return Ok(UrlResolutionOutcome {
                status: "not_found".to_string(),
                product_id: None,
                canonical_slug: None,
                canonical_url: None,
                http_status: 404,
            });
        };
        let prod = Self::follow_retired_chain(&state.products, prod);
        if prod.publish_state == PublishState::Retired {
            return Ok(UrlResolutionOutcome {
                status: "retired".to_string(),
                product_id: Some(prod.product_id.clone()),
                canonical_slug: Some(prod.slug.clone()),
                canonical_url: None,
                http_status: 410,
            });
        }
        if !prod
            .publish_state
            .is_customer_visible(prod.scheduled_publish_at, Utc::now())
        {
            return Ok(UrlResolutionOutcome {
                status: "unpublished".to_string(),
                product_id: Some(prod.product_id.clone()),
                canonical_slug: Some(prod.slug.clone()),
                canonical_url: None,
                http_status: 404,
            });
        }
        let is_canon = entry.is_canonical && entry.product_id == prod.product_id;
        let canonical_url = format!("/v1/cms/sites/{slug}/products/{}", prod.slug);
        Ok(UrlResolutionOutcome {
            status: if is_canon {
                "canonical".to_string()
            } else {
                "redirect".to_string()
            },
            product_id: Some(prod.product_id.clone()),
            canonical_slug: Some(prod.slug.clone()),
            canonical_url: Some(canonical_url),
            http_status: if is_canon { 200 } else { 301 },
        })
    }

    pub(crate) fn get_product_url_impl(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        storefront_id: &str,
    ) -> Result<UrlResolutionOutcome, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let raw_prod = state
            .products
            .iter()
            .find(|p| p.product_id == product_id || p.slug == product_id)
            .ok_or_else(|| FabricError::NotFound("product not found".to_string()))?;
        let prod = Self::follow_retired_chain(&state.products, raw_prod);
        if prod.publish_state == PublishState::Retired {
            return Ok(UrlResolutionOutcome {
                status: "retired".to_string(),
                product_id: Some(prod.product_id.clone()),
                canonical_slug: Some(prod.slug.clone()),
                canonical_url: None,
                http_status: 410,
            });
        }
        if !prod
            .publish_state
            .is_customer_visible(prod.scheduled_publish_at, Utc::now())
        {
            return Ok(UrlResolutionOutcome {
                status: "unpublished".to_string(),
                product_id: Some(prod.product_id.clone()),
                canonical_slug: Some(prod.slug.clone()),
                canonical_url: None,
                http_status: 404,
            });
        }
        let canon = state
            .slug_registry
            .iter()
            .find(|e| {
                e.product_id == prod.product_id
                    && e.storefront_id == storefront_id
                    && e.is_canonical
            })
            .map(|e| e.slug.clone())
            .unwrap_or_else(|| prod.slug.clone());
        let is_same = raw_prod.product_id == prod.product_id;
        Ok(UrlResolutionOutcome {
            status: if is_same {
                "canonical".to_string()
            } else {
                "redirect".to_string()
            },
            product_id: Some(prod.product_id.clone()),
            canonical_slug: Some(canon.clone()),
            canonical_url: Some(format!("/v1/cms/sites/{slug}/products/{canon}")),
            http_status: if is_same { 200 } else { 301 },
        })
    }

    pub(crate) fn search_products_impl(
        &self,
        slug: &str,
        app_id: &str,
        q: ProductQueryContext,
    ) -> Result<ProductSearchResponse, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let now = Utc::now();
        let sf = q.storefront.as_deref().unwrap_or("default");
        let market = q.market.as_deref().unwrap_or("US");
        let query = q.q.as_deref().unwrap_or("").trim().to_ascii_lowercase();
        let cat_filter = q
            .category
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty());

        let mut categories: BTreeMap<String, usize> = BTreeMap::new();
        let mut eligible_docs = Vec::new();
        for doc in &state.product_projections.search_index {
            // Hard authoritative visibility guard: stale index entries cannot leak unpublished/invisible items (Scenario G/H).
            let Some(prod) = state
                .products
                .iter()
                .find(|p| p.product_id == doc.product_id)
            else {
                continue;
            };
            if Self::product_storefront_eligible(prod, sf, market, now).is_err() {
                continue;
            }
            if !query.is_empty()
                && !doc.title.to_ascii_lowercase().contains(&query)
                && !doc.slug.to_ascii_lowercase().contains(&query)
                && !prod.sku.to_ascii_lowercase().contains(&query)
            {
                continue;
            }
            if let Some(cf) = cat_filter {
                if !doc.category.eq_ignore_ascii_case(cf) {
                    continue;
                }
            }
            *categories.entry(doc.category.clone()).or_insert(0) += 1;
            eligible_docs.push(doc.clone());
        }
        let page = q.page.unwrap_or(1).max(1);
        let page_size = q.page_size.unwrap_or(20).clamp(1, 100);
        let total = eligible_docs.len();
        let start = (page - 1).saturating_mul(page_size).min(total);
        let end = (start + page_size).min(total);
        Ok(ProductSearchResponse {
            items: eligible_docs[start..end].to_vec(),
            total,
            page,
            page_size,
            categories,
            source_version: state.product_projections.source_version,
            stale: state.product_projections.dirty,
        })
    }
}
