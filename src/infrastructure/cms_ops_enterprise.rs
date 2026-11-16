// [LAYER: INFRASTRUCTURE]
//! Commission 17 Enterprise Operations for `CmsOpsStore`:
//! Persistent Carts, Guest/Auth Checkout, Promotions, Warehouse Transfers,
//! Reservation Expiry, Payment Capture/Webhook Reconciliation, Carrier Tracking Events,
//! and Operational Exception Management.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    calculate_promo_discount_cents, AddCartItemRequest, AuditOutcome, CartRevalidationStatus,
    CartStatus, CheckoutCartRequest, CmsCart, CmsCartItem, CmsCustomer, CmsOrder, CmsPermission,
    CmsPromotion, CreateOrderRequest, CreatePromotionRequest, FabricError, OfferResolutionContext,
    OrderLineInput, ValidatePromoRequest, ValidatePromoResponse,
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

    fn find_or_init_cart_mut<'a>(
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
        state.carts.insert(
            0,
            CmsCart {
                cart_id: format!("cart_{}", Uuid::new_v4().simple()),
                customer_user_id: user_id.clone(),
                guest_token_hash: guest_hash.clone(),
                items: Vec::new(),
                promo_code: None,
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
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id);
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        let cart = Self::find_or_init_cart_mut(&mut state, &uid, &ghash).clone();
        self.save_state(slug, state)?;
        Ok(cart)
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
        let mut state = self.load_for_write(slug, app_id);
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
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
        let customer_segment = uid.as_ref().and_then(|u_id| {
            state
                .users
                .iter()
                .find(|u| &u.user_id == u_id)
                .and_then(|u| u.customer_id.as_ref())
                .and_then(|cid| state.customers.iter().find(|c| &c.customer_id == cid))
                .map(|c| c.segment.clone())
        });
        let offer_ctx = OfferResolutionContext {
            product_id: req.product_id.clone(),
            variant_id: req.variant_id.clone(),
            storefront_id: storefront_id.clone(),
            market: market.clone(),
            currency: currency.clone(),
            customer_segment: customer_segment.clone(),
            quantity: req.quantity,
            promo_code: req.promo_code.clone(),
            selections: req.selections.clone(),
        };
        let offer = Self::resolve_offer_on_state(&state, &offer_ctx)?;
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
                    && ((uid.is_some() && c.customer_user_id == uid)
                        || (ghash.is_some() && c.guest_token_hash == ghash))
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
                &state,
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

        let cart = Self::find_or_init_cart_mut(&mut state, &uid, &ghash);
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
        let out = cart.clone();
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn remove_cart_item_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        product_id: &str,
    ) -> Result<CmsCart, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id);
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        let cart = Self::find_or_init_cart_mut(&mut state, &uid, &ghash);
        cart.items.retain(|i| i.product_id != product_id);
        cart.updated_at = Utc::now();
        let out = cart.clone();
        self.save_state(slug, state)?;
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
        let mut state = self.load_for_write(slug, app_id);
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
            req.promo_code.as_deref(),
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
        if !req.expected_offer_keys.is_empty() {
            for item in &cart.items {
                if let Some(expected_key) = req.expected_offer_keys.get(&item.product_id) {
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
                            customer_segment: None,
                            quantity: item.quantity,
                            promo_code: req.promo_code.clone().or_else(|| item.promo_code.clone()),
                            selections: item
                                .config_snapshot
                                .as_ref()
                                .map(|c| c.selections.clone())
                                .unwrap_or_default(),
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

        let effective_tok = if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
            tok.to_string()
        } else {
            // Guest checkout: create/reuse guest session token linked to 96-bit hashed guest profile
            let ghash_val = ghash.clone().unwrap_or_else(|| "guest".to_string());
            let guest_prefix = &ghash_val[..24.min(ghash_val.len())];
            let guest_email = format!("guest-{guest_prefix}@guest.local");
            let cid = if let Some(c) = state.customers.iter().find(|c| c.email == guest_email) {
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
            let guest_uid = format!("usr_guest_{guest_prefix}");
            let now = Utc::now();
            if !state.users.iter().any(|u| u.user_id == guest_uid) {
                state.users.push(crate::domain::types::PortalUser {
                    user_id: guest_uid.clone(),
                    email: guest_email,
                    display_name: "Guest Customer".to_string(),
                    account_kind: crate::domain::types::AccountKind::Customer,
                    role: crate::domain::types::CmsRole::CustomerStandard,
                    status: crate::domain::types::UserStatus::Active,
                    team: None,
                    customer_id: Some(cid),
                    created_at: now,
                    last_login_at: None,
                });
            }
            // Prune expired/revoked guest sessions before minting a new ephemeral token
            state
                .sessions
                .retain(|s| s.user_id != guest_uid || (!s.revoked && s.expires_at > now));
            let raw_tok = crate::plumbing::crypto::random_session_token("cusr_");
            state.sessions.push(crate::domain::types::PortalSession {
                session_id: format!("sess_{}", Uuid::new_v4().simple()),
                token_hash: sha256_hex(raw_tok.as_bytes()),
                user_id: guest_uid,
                account_kind: crate::domain::types::AccountKind::Customer,
                role: crate::domain::types::CmsRole::CustomerStandard,
                created_at: now,
                expires_at: now + chrono::Duration::hours(1),
                revoked: false,
            });
            raw_tok
        };

        let pre_order_count = state.orders.len();
        let order = Self::create_order_on_state_with_context(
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
        )?;

        if state.orders.len() > pre_order_count {
            if let Some(active_cart) = state.carts.iter_mut().find(|c| {
                c.status == CartStatus::Active
                    && ((uid.is_some() && c.customer_user_id == uid)
                        || (ghash.is_some() && c.guest_token_hash == ghash))
            }) {
                active_cart.items.clear();
                active_cart.status = CartStatus::CheckedOut;
                active_cart.updated_at = Utc::now();
            }
        }
        self.save_state(slug, state)?;
        Ok(order)
    }

    pub(crate) fn create_promotion_impl(
        &self,
        slug: &str,
        token: &str,
        req: CreatePromotionRequest,
    ) -> Result<CmsPromotion, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let actor = self.authorize_and_audit(
            slug,
            &mut state,
            token,
            "promotions.create",
            "promotion",
            None,
            CmsPermission::ManagePromotions,
        )?;
        let code: String = req
            .code
            .trim()
            .to_ascii_uppercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(32)
            .collect();
        if code.is_empty() || req.value <= 0 {
            return Err(FabricError::BadRequest(
                "valid alphanumeric promotion code and positive value required".to_string(),
            ));
        }
        if matches!(req.kind, crate::domain::types::PromotionKind::PercentBps) && req.value > 10_000
        {
            return Err(FabricError::BadRequest(
                "percentage promotion basis points cannot exceed 10000 (100%)".to_string(),
            ));
        }
        if state.promotions.iter().any(|p| p.code == code) {
            return Err(FabricError::Conflict(format!(
                "promotion code '{code}' already exists"
            )));
        }
        let promo = CmsPromotion {
            promo_id: format!("promo_{}", Uuid::new_v4().simple()),
            code,
            kind: req.kind,
            value: req.value,
            min_order_cents: req.min_order_cents.unwrap_or(0).max(0),
            max_discount_cents: req.max_discount_cents,
            active: true,
            expires_at: req.expires_at,
            usage_limit: req.usage_limit,
            used_count: 0,
            created_at: Utc::now(),
        };
        state.promotions.insert(0, promo.clone());
        Self::push_audit(
            &mut state,
            Some(&actor),
            "promotions.create",
            "promotion",
            Some(&promo.promo_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(promo)
    }

    pub(crate) fn validate_promotion_impl(
        &self,
        slug: &str,
        app_id: &str,
        req: ValidatePromoRequest,
    ) -> Result<ValidatePromoResponse, FabricError> {
        if req.subtotal_cents < 0 {
            return Err(FabricError::BadRequest(
                "subtotal_cents cannot be negative".to_string(),
            ));
        }
        let code = req.code.trim().to_ascii_uppercase();
        if code.is_empty()
            || code.len() > 64
            || !code
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(FabricError::BadRequest(
                "invalid promotion code format".to_string(),
            ));
        }
        let state = self.load_for_read(slug, app_id)?;
        let promo = state
            .promotions
            .iter()
            .find(|p| p.code.eq_ignore_ascii_case(&code))
            .ok_or_else(|| FabricError::NotFound(format!("promotion '{code}' not found")))?;
        let discount_cents = calculate_promo_discount_cents(promo, req.subtotal_cents, Utc::now())?;
        Ok(ValidatePromoResponse {
            code: promo.code.clone(),
            discount_cents,
            valid: true,
        })
    }
}
