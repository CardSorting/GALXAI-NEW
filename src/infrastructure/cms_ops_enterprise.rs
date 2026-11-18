// [LAYER: INFRASTRUCTURE]
//! Commission 17 Enterprise Operations for `CmsOpsStore`:
//! Persistent Carts, Guest/Auth Checkout, Promotions, Warehouse Transfers,
//! Reservation Expiry, Payment Capture/Webhook Reconciliation, Carrier Tracking Events,
//! and Operational Exception Management.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    AddCartItemRequest, CartRevalidationStatus, CartStatus, CheckoutCartRequest, CmsCart,
    CmsCartItem, CmsCustomer, CmsOrder, CreateOrderRequest, FabricError, OfferResolutionContext,
    OrderLineInput,
};
use crate::infrastructure::cms_ops::CmsOpsStore;
use crate::plumbing::crypto::sha256_hex;

impl CmsOpsStore {
    pub(crate) fn cart_identity(
        state: &crate::domain::types::OpsSiteState,
        token: Option<&str>,
        guest_token: Option<&str>,
    ) -> Result<(Option<String>, Option<String>), FabricError> {
        if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
            let user = Self::resolve_session_user(state, tok)?;
            return Ok((Some(user.user_id), None));
        }
        if let Some(gt) = guest_token.map(str::trim).filter(|t| !t.is_empty()) {
            if gt.len() < 12 {
                return Err(FabricError::Unauthorized);
            }
            return Ok((None, Some(sha256_hex(gt.as_bytes()))));
        }
        Err(FabricError::Unauthorized)
    }

    pub(crate) fn resolve_cart_customer_segment(
        state: &crate::domain::types::OpsSiteState,
        user_id: Option<&str>,
    ) -> Option<String> {
        let u_id = user_id?;
        state
            .users
            .iter()
            .find(|u| u.user_id == u_id)
            .and_then(|u| u.customer_id.as_ref())
            .and_then(|cid| state.customers.iter().find(|c| c.customer_id == *cid))
            .map(|c| c.segment.clone())
    }

    pub(crate) fn find_or_init_cart_mut<'a>(
        state: &'a mut crate::domain::types::OpsSiteState,
        user_id: &Option<String>,
        guest_hash: &Option<String>,
    ) -> &'a mut CmsCart {
        let now = Utc::now();
        let pos = state.carts.iter().position(|c| {
            c.status == CartStatus::Active
                && ((user_id.is_some() && c.customer_user_id == *user_id)
                    || (guest_hash.is_some() && c.guest_token_hash == *guest_hash))
        });
        if let Some(idx) = pos {
            return &mut state.carts[idx];
        }
        if state.carts.len() >= 500 {
            let cutoff = now - chrono::Duration::days(7);
            state
                .carts
                .retain(|c| c.status == CartStatus::Active && c.updated_at >= cutoff);
            if state.carts.len() >= 500 {
                state.carts.truncate(400);
            }
        }
        state.carts.insert(
            0,
            CmsCart {
                cart_id: format!("cart_{}", Uuid::new_v4().simple()),
                customer_user_id: user_id.clone(),
                guest_token_hash: guest_hash.clone(),
                items: Vec::new(),
                promo_code: None,
                subtotal_cents: 0,
                item_count: 0,
                estimated_tax_cents: 0,
                estimated_total_cents: 0,
                status: CartStatus::Active,
                updated_at: now,
            },
        );
        &mut state.carts[0]
    }

    pub(crate) fn get_or_create_cart_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
    ) -> Result<CmsCart, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        if let Some(existing) = state.carts.iter().find(|c| {
            c.status == CartStatus::Active
                && ((uid.is_some() && c.customer_user_id == uid)
                    || (ghash.is_some() && c.guest_token_hash == ghash))
        }) {
            let mut out = existing.clone();
            out.recompute_totals();
            return Ok(out);
        }
        Ok(CmsCart {
            cart_id: format!("cart_{}", Uuid::new_v4().simple()),
            customer_user_id: uid,
            guest_token_hash: ghash,
            items: Vec::new(),
            promo_code: None,
            subtotal_cents: 0,
            item_count: 0,
            estimated_tax_cents: 0,
            estimated_total_cents: 0,
            status: CartStatus::Active,
            updated_at: Utc::now(),
        })
    }

    pub(crate) fn apply_cart_item_on_state(
        state: &mut crate::domain::types::OpsSiteState,
        uid: &Option<String>,
        ghash: &Option<String>,
        req: AddCartItemRequest,
    ) -> Result<(), FabricError> {
        let storefront_id = req
            .storefront_id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "default".to_string());
        let market = req
            .market
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "US".to_string());
        let currency = req
            .currency
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "USD".to_string());
        let customer_segment = Self::resolve_cart_customer_segment(state, uid.as_deref());
        let offer_ctx = OfferResolutionContext {
            product_id: req.product_id.clone(),
            variant_id: req.variant_id.clone(),
            storefront_id,
            market,
            currency,
            customer_segment,
            quantity: req.quantity,
            promo_code: req.promo_code.clone(),
            selections: req.selections.clone(),
            cart_subtotal_cents: None,
        };
        let offer = Self::resolve_offer_on_state(state, &offer_ctx)?;
        if !offer.eligible {
            return Err(FabricError::Conflict(
                offer
                    .ineligible_reason
                    .unwrap_or_else(|| "offer is not eligible for purchase".to_string()),
            ));
        }
        if req.quantity < offer.min_qty || offer.max_qty.is_some_and(|mx| req.quantity > mx) {
            return Err(FabricError::BadRequest(format!(
                "quantity must satisfy variant bounds ({}..={})",
                offer.min_qty,
                offer.max_qty.unwrap_or(999)
            )));
        }
        let prod = state
            .products
            .iter()
            .find(|p| p.product_id == offer.product_id)
            .cloned()
            .ok_or_else(|| FabricError::NotFound("product not found".to_string()))?;
        let base_title = prod
            .published_snapshot
            .as_ref()
            .map(|s| s.content.title.as_str())
            .unwrap_or(&prod.title);
        let title = match offer.variant_id.as_deref() {
            Some(vid) => {
                let lbl = prod
                    .variants
                    .iter()
                    .find(|v| v.variant_id == vid)
                    .map(|v| v.label.as_str())
                    .unwrap_or(vid);
                format!("{base_title} ({lbl})")
            }
            None => base_title.to_string(),
        };

        let existing_qty = state
            .carts
            .iter()
            .find(|c| {
                c.status == CartStatus::Active
                    && ((uid.is_some() && c.customer_user_id == *uid)
                        || (ghash.is_some() && c.guest_token_hash == *ghash))
            })
            .and_then(|c| {
                c.items
                    .iter()
                    .find(|i| i.product_id == offer.product_id && i.variant_id == offer.variant_id)
                    .map(|i| i.quantity)
            })
            .unwrap_or(0);
        let combined_qty = existing_qty.saturating_add(req.quantity);
        if combined_qty > 999 || offer.max_qty.is_some_and(|mx| combined_qty > mx) {
            return Err(FabricError::BadRequest(
                "cart line quantity exceeds maximum limit".to_string(),
            ));
        }
        if existing_qty > 0 {
            let recheck = Self::resolve_offer_on_state(
                state,
                &OfferResolutionContext {
                    quantity: combined_qty,
                    ..offer_ctx
                },
            )?;
            if !recheck.eligible {
                return Err(FabricError::Conflict(
                    recheck
                        .ineligible_reason
                        .unwrap_or_else(|| "combined cart quantity unavailable".to_string()),
                ));
            }
        }

        let cart = Self::find_or_init_cart_mut(state, uid, ghash);
        if let Some(existing) = cart
            .items
            .iter_mut()
            .find(|i| i.product_id == offer.product_id && i.variant_id == offer.variant_id)
        {
            existing.quantity = combined_qty;
            existing.sku = offer.variant_sku;
            existing.title = title;
            existing.unit_price_cents = offer.unit_price_cents;
            existing.offer_key = Some(offer.offer_key);
            existing.storefront_id = Some(offer.storefront_id);
            existing.market = Some(offer.market);
            existing.promo_code = offer.promo_code;
            existing.config_snapshot = offer.config_snapshot;
            existing.offer_evaluated_at = Some(offer.evaluated_at);
        } else {
            if cart.items.len() >= 50 {
                return Err(FabricError::BadRequest(
                    "cart item limit (50) reached".to_string(),
                ));
            }
            cart.items.push(CmsCartItem {
                product_id: offer.product_id,
                variant_id: offer.variant_id,
                sku: offer.variant_sku,
                title,
                unit_price_cents: offer.unit_price_cents,
                quantity: req.quantity,
                offer_key: Some(offer.offer_key),
                storefront_id: Some(offer.storefront_id),
                market: Some(offer.market),
                promo_code: offer.promo_code,
                config_snapshot: offer.config_snapshot,
                offer_evaluated_at: Some(offer.evaluated_at),
            });
        }
        cart.updated_at = Utc::now();
        cart.recompute_totals();
        Ok(())
    }

    pub(crate) fn add_cart_item_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: AddCartItemRequest,
    ) -> Result<CmsCart, FabricError> {
        if req.quantity <= 0 || req.quantity > 999 {
            return Err(FabricError::BadRequest(
                "cart quantity must be between 1 and 999".to_string(),
            ));
        }
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        Self::apply_cart_item_on_state(&mut state, &uid, &ghash, req)?;
        let out = Self::find_or_init_cart_mut(&mut state, &uid, &ghash).clone();
        let d1_state = self.d1_client.is_some().then(|| state.clone());
        self.save_state(slug, state)?;
        if let Some(ref st) = d1_state {
            self.mirror_cart_to_d1_on_state(st, slug, token, guest_token, &out);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn set_cart_item_quantity_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        product_id: &str,
        variant_id: Option<&str>,
        quantity: i64,
    ) -> Result<CmsCart, FabricError> {
        if quantity == 0 {
            return self.remove_cart_item_impl(
                slug,
                app_id,
                token,
                guest_token,
                product_id,
                variant_id,
            );
        }
        if !(1..=999).contains(&quantity) {
            return Err(FabricError::BadRequest(
                "cart quantity must be between 0 and 999".to_string(),
            ));
        }
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        let req_var = variant_id.map(str::trim).filter(|s| !s.is_empty());

        let (item_idx, cur_item) = {
            let active = state
                .carts
                .iter()
                .find(|c| {
                    c.status == CartStatus::Active
                        && ((uid.is_some() && c.customer_user_id == uid)
                            || (ghash.is_some() && c.guest_token_hash == ghash))
                })
                .ok_or_else(|| FabricError::NotFound("active cart item not found".to_string()))?;
            let idx = active
                .items
                .iter()
                .position(|i| {
                    i.product_id == product_id
                        && match req_var {
                            Some(v) => i.variant_id.as_deref() == Some(v),
                            None => i.variant_id.is_none(),
                        }
                })
                .or_else(|| {
                    if req_var.is_none()
                        && active
                            .items
                            .iter()
                            .filter(|i| i.product_id == product_id)
                            .count()
                            == 1
                    {
                        active.items.iter().position(|i| i.product_id == product_id)
                    } else {
                        None
                    }
                })
                .ok_or_else(|| FabricError::NotFound("cart item not found".to_string()))?;
            (idx, active.items[idx].clone())
        };

        let customer_segment = Self::resolve_cart_customer_segment(&state, uid.as_deref());
        let offer = Self::resolve_offer_on_state(
            &state,
            &OfferResolutionContext {
                product_id: cur_item.product_id.clone(),
                variant_id: cur_item.variant_id.clone(),
                storefront_id: cur_item
                    .storefront_id
                    .clone()
                    .unwrap_or_else(|| "default".to_string()),
                market: cur_item.market.clone().unwrap_or_else(|| "US".to_string()),
                currency: "USD".to_string(),
                customer_segment,
                quantity,
                promo_code: cur_item.promo_code.clone(),
                selections: cur_item
                    .config_snapshot
                    .as_ref()
                    .map(|c| c.selections.clone())
                    .unwrap_or_default(),
                cart_subtotal_cents: None,
            },
        )?;
        if !offer.eligible {
            return Err(FabricError::Conflict(
                offer
                    .ineligible_reason
                    .unwrap_or_else(|| "requested quantity is not eligible".to_string()),
            ));
        }
        if quantity < offer.min_qty || offer.max_qty.is_some_and(|mx| quantity > mx) {
            return Err(FabricError::BadRequest(format!(
                "quantity must satisfy variant bounds ({}..={})",
                offer.min_qty,
                offer.max_qty.unwrap_or(999)
            )));
        }

        let cart = Self::find_or_init_cart_mut(&mut state, &uid, &ghash);
        if let Some(target) = cart.items.get_mut(item_idx) {
            target.quantity = quantity;
            target.unit_price_cents = offer.unit_price_cents;
            target.sku = offer.variant_sku;
            target.offer_key = Some(offer.offer_key);
            target.offer_evaluated_at = Some(offer.evaluated_at);
        }
        cart.updated_at = Utc::now();
        cart.recompute_totals();
        let out = cart.clone();
        let d1_state = self.d1_client.is_some().then(|| state.clone());
        self.save_state(slug, state)?;
        if let Some(ref st) = d1_state {
            self.mirror_cart_to_d1_on_state(st, slug, token, guest_token, &out);
        }
        Ok(out)
    }

    pub(crate) fn remove_cart_item_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        product_id: &str,
        variant_id: Option<&str>,
    ) -> Result<CmsCart, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        let var_filter = variant_id.map(str::trim).filter(|s| !s.is_empty());
        let cart = Self::find_or_init_cart_mut(&mut state, &uid, &ghash);
        if let Some(vid) = var_filter {
            cart.items
                .retain(|i| !(i.product_id == product_id && i.variant_id.as_deref() == Some(vid)));
        } else {
            cart.items.retain(|i| i.product_id != product_id);
        }
        cart.updated_at = Utc::now();
        cart.recompute_totals();
        let out = cart.clone();
        let d1_state = self.d1_client.is_some().then(|| state.clone());
        self.save_state(slug, state)?;
        if let Some(ref st) = d1_state {
            self.mirror_cart_to_d1_on_state(st, slug, token, guest_token, &out);
        }
        Ok(out)
    }

    pub(crate) fn checkout_cart_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: CheckoutCartRequest,
    ) -> Result<CmsOrder, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        let cart = Self::find_or_init_cart_mut(&mut state, &uid, &ghash).clone();
        if cart.items.is_empty() {
            return Err(FabricError::BadRequest(
                "shopping cart is empty".to_string(),
            ));
        }
        let storefront_id = req
            .storefront_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| cart.items.first().and_then(|i| i.storefront_id.as_deref()))
            .unwrap_or("default");
        let market = req
            .market
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| cart.items.first().and_then(|i| i.market.as_deref()))
            .unwrap_or("US");
        let currency = req
            .currency
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("USD");
        let revalidation = Self::revalidate_cart_on_state(
            &state,
            &cart,
            storefront_id,
            market,
            currency,
            req.promo_code.as_deref().or(cart.promo_code.as_deref()),
        )?;
        if revalidation.overall_status != CartRevalidationStatus::CurrentValid {
            let detail: Vec<String> = revalidation
                .lines
                .iter()
                .filter(|l| l.status != CartRevalidationStatus::CurrentValid)
                .map(|l| {
                    format!(
                        "{}: {}",
                        l.product_id,
                        l.reason
                            .clone()
                            .unwrap_or_else(|| format!("{:?}", l.status))
                    )
                })
                .collect();
            return Err(FabricError::Conflict(format!(
                "cart revalidation requires confirmation ({:?}): {}",
                revalidation.overall_status,
                detail.join("; ")
            )));
        }
        let cart_subtotal: i64 = cart.items.iter().fold(0i64, |acc, it| {
            acc.saturating_add(it.unit_price_cents.saturating_mul(it.quantity.max(1)))
        });
        let customer_segment = Self::resolve_cart_customer_segment(
            &state,
            cart.customer_user_id.as_deref().or(uid.as_deref()),
        );
        if !req.expected_offer_keys.is_empty() {
            for item in &cart.items {
                let expected_opt = item
                    .variant_id
                    .as_deref()
                    .and_then(|vid| {
                        req.expected_offer_keys
                            .get(&format!("{}:{vid}", item.product_id))
                    })
                    .or_else(|| req.expected_offer_keys.get(&item.product_id));
                if let Some(expected_key) = expected_opt {
                    let current = Self::resolve_offer_on_state(
                        &state,
                        &OfferResolutionContext {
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
                            promo_code: req
                                .promo_code
                                .clone()
                                .or_else(|| item.promo_code.clone())
                                .or_else(|| cart.promo_code.clone()),
                            selections: item
                                .config_snapshot
                                .as_ref()
                                .map(|c| c.selections.clone())
                                .unwrap_or_default(),
                            cart_subtotal_cents: Some(cart_subtotal),
                        },
                    )?;
                    if &current.offer_key != expected_key {
                        return Err(FabricError::Conflict(format!(
                            "offer snapshot changed for product '{}'; please review updated quote",
                            item.product_id
                        )));
                    }
                }
            }
        }
        let eff_promo = req
            .promo_code
            .clone()
            .or_else(|| cart.promo_code.clone())
            .or_else(|| cart.items.iter().find_map(|i| i.promo_code.clone()));
        let cart_items: Vec<OrderLineInput> = cart
            .items
            .iter()
            .map(|i| OrderLineInput {
                product_id: i.product_id.clone(),
                quantity: i.quantity,
                variant_id: i.variant_id.clone(),
                selections: i
                    .config_snapshot
                    .as_ref()
                    .map(|c| c.selections.clone())
                    .unwrap_or_default(),
            })
            .collect();

        let (effective_tok, ephemeral_guest_tok) =
            if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
                (tok.to_string(), None)
            } else {
                // Guest checkout: bind customer profile strictly to hashed guest session,
                // never attaching to an unrelated customer record by email alone.
                let ghash_val = ghash
                    .clone()
                    .unwrap_or_else(|| format!("ephem_{}", Uuid::new_v4().simple()));
                let guest_prefix = &ghash_val[..24.min(ghash_val.len())];
                let validated_guest_email = match req
                    .guest_email
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(raw_email) => {
                        let norm = crate::domain::types::normalize_email(raw_email)?;
                        if norm.ends_with("@galxai.local") {
                            return Err(FabricError::Forbidden(
                                "reserved internal domain cannot be used for guest checkout"
                                    .to_string(),
                            ));
                        }
                        Some(norm)
                    }
                    None => None,
                };
                let guest_email = validated_guest_email
                    .clone()
                    .unwrap_or_else(|| format!("guest-{guest_prefix}@guest.local"));
                let fallback_email = format!("guest-{guest_prefix}@guest.local");
                let guest_uid = format!("usr_guest_{guest_prefix}");
                let session_cid = state
                    .users
                    .iter()
                    .find(|u| u.user_id == guest_uid)
                    .and_then(|u| u.customer_id.clone());
                let cid = if let Some(c) = state.customers.iter_mut().find(|c| {
                    c.user_id.is_none()
                        && c.segment.eq_ignore_ascii_case("Guest")
                        && (session_cid.as_deref() == Some(c.customer_id.as_str())
                            || c.email == fallback_email)
                }) {
                    if let Some(ref supplied) = validated_guest_email {
                        if c.email == fallback_email {
                            c.email = supplied.clone();
                            c.updated_at = Utc::now();
                        }
                    }
                    if let Some(ref addr) = req.shipping_address {
                        if !c
                            .addresses
                            .iter()
                            .any(|a| a.line1 == addr.line1 && a.postal_code == addr.postal_code)
                        {
                            c.addresses.push(addr.clone());
                            c.updated_at = Utc::now();
                        }
                    }
                    c.customer_id.clone()
                } else {
                    let now = Utc::now();
                    let cust = CmsCustomer {
                        customer_id: format!("cust_{}", Uuid::new_v4().simple()),
                        user_id: None,
                        email: guest_email.clone(),
                        name: "Guest Customer".to_string(),
                        segment: "Guest".to_string(),
                        status: "active".to_string(),
                        addresses: req.shipping_address.clone().into_iter().collect(),
                        internal_notes: Vec::new(),
                        created_at: now,
                        updated_at: now,
                    };
                    let id = cust.customer_id.clone();
                    state.customers.push(cust);
                    id
                };
                let now = Utc::now();
                let guest_user =
                    if let Some(u) = state.users.iter_mut().find(|u| u.user_id == guest_uid) {
                        u.customer_id = Some(cid.clone());
                        u.clone()
                    } else {
                        let u = crate::domain::types::PortalUser {
                            user_id: guest_uid.clone(),
                            email: fallback_email,
                            display_name: "Guest Customer".to_string(),
                            account_kind: crate::domain::types::AccountKind::Customer,
                            role: crate::domain::types::CmsRole::CustomerStandard,
                            status: crate::domain::types::UserStatus::Active,
                            team: None,
                            customer_id: Some(cid),
                            created_at: now,
                            last_login_at: None,
                        };
                        state.users.push(u.clone());
                        u
                    };
                let tok = Self::issue_session(&mut state, &guest_user).token;
                (tok.clone(), Some(tok))
            };

        let pre_order_count = state.orders.len();
        let order_res = Self::create_order_on_state_with_context(
            &mut state,
            &effective_tok,
            CreateOrderRequest {
                customer_id: None,
                warehouse_id: req.warehouse_id,
                items: cart_items,
                discount_cents: None,
                promo_code: eff_promo,
                tax_bps: req.tax_bps,
                shipping_cents: req.shipping_cents,
                shipping_address: req.shipping_address,
                payment_method: req.payment_method,
                idempotency_key: req.idempotency_key,
                simulate_payment_timeout: req.simulate_payment_timeout,
            },
            storefront_id,
            market,
        );
        if let Some(ref gtok) = ephemeral_guest_tok {
            let hash = sha256_hex(gtok.as_bytes());
            state.sessions.retain(|s| s.token_hash != hash);
        }
        let mut order = order_res?;
        let created_new = state.orders.len() > pre_order_count;

        if created_new {
            if token.map(str::trim).is_none_or(str::is_empty) {
                if let Some(ref h) = ghash {
                    order.guest_token_hash = Some(h.clone());
                    if let Some(stored) = state
                        .orders
                        .iter_mut()
                        .find(|o| o.order_id == order.order_id)
                    {
                        stored.guest_token_hash = Some(h.clone());
                    }
                }
            }
            if let Some(active_cart) = state.carts.iter_mut().find(|c| {
                c.status == CartStatus::Active
                    && ((uid.is_some() && c.customer_user_id == uid)
                        || (ghash.is_some() && c.guest_token_hash == ghash))
            }) {
                active_cart.items.clear();
                active_cart.status = CartStatus::CheckedOut;
                active_cart.updated_at = Utc::now();
                active_cart.recompute_totals();
            }
        }
        let d1_state = (created_new && self.d1_client.is_some()).then(|| state.clone());
        self.save_state(slug, state)?;
        drop((_dist, _guard));
        if let Some(ref st) = d1_state {
            self.clear_cart_in_d1_on_state(st, slug, token, guest_token);
        }
        if created_new {
            self.after_order_mutation_hooks(
                slug,
                app_id,
                &order.order_id,
                Some("order_confirmation"),
                "",
            );
        }
        Ok(order)
    }
}
