// [LAYER: INFRASTRUCTURE]
//! Commission 17 Enterprise Operations for `CmsOpsStore`:
//! Persistent Carts, Guest/Auth Checkout, Promotions, Warehouse Transfers,
//! Reservation Expiry, Payment Capture/Webhook Reconciliation, Carrier Tracking Events,
//! and Operational Exception Management.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    apply_carrier_tracking_event, calculate_promo_discount_cents, AddCartItemRequest, AuditOutcome,
    CartStatus, CheckoutCartRequest, CmsCart, CmsCartItem, CmsCustomer, CmsOrder, CmsPayment,
    CmsPermission, CmsPromotion, CmsShipment, CmsShipmentEvent, CreateOrderRequest,
    CreatePromotionRequest, ExceptionStatus, FabricError, InventoryLevel, MovementKind,
    OperationalException, OrderLineInput, OrderStatus, PaymentStatus, PaymentWebhookRequest,
    RecordShipmentEventRequest, ResolveExceptionRequest, TransferInventoryRequest,
    ValidatePromoRequest, ValidatePromoResponse,
};
use crate::infrastructure::cms_ops::CmsOpsStore;
use crate::plumbing::crypto::sha256_hex;

const MAX_PROCESSED_EVENTS: usize = 1000;

impl CmsOpsStore {
    fn cart_identity(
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
        let prod = state
            .products
            .iter()
            .find(|p| {
                p.product_id == req.product_id
                    && p.active
                    && p.status == crate::domain::types::ProductLifecycleStatus::Active
            })
            .cloned()
            .ok_or_else(|| FabricError::NotFound("product not found or unavailable".to_string()))?;

        let (sku, title, unit_price_cents, variant_id) = match req.variant_id.as_deref() {
            Some(vid) if !vid.trim().is_empty() => {
                let var = prod
                    .variants
                    .iter()
                    .find(|v| v.variant_id == vid)
                    .ok_or_else(|| {
                        FabricError::NotFound("product variant not found".to_string())
                    })?;
                (
                    var.sku.clone(),
                    format!("{} ({})", prod.title, var.label),
                    var.price_cents,
                    Some(var.variant_id.clone()),
                )
            }
            _ => (prod.sku.clone(), prod.title.clone(), prod.price_cents, None),
        };

        let cart = Self::find_or_init_cart_mut(&mut state, &uid, &ghash);
        if let Some(existing) = cart
            .items
            .iter_mut()
            .find(|i| i.product_id == prod.product_id && i.variant_id == variant_id)
        {
            let next_qty = existing.quantity.saturating_add(req.quantity);
            if next_qty > 999 {
                return Err(FabricError::BadRequest(
                    "cart line quantity cannot exceed 999".to_string(),
                ));
            }
            existing.quantity = next_qty;
        } else {
            if cart.items.len() >= 50 {
                return Err(FabricError::BadRequest(
                    "cart item limit (50) reached".to_string(),
                ));
            }
            cart.items.push(CmsCartItem {
                product_id: prod.product_id,
                variant_id,
                sku,
                title,
                unit_price_cents,
                quantity: req.quantity,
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
        let cart_items: Vec<OrderLineInput> = cart
            .items
            .iter()
            .map(|i| OrderLineInput {
                product_id: i.product_id.clone(),
                quantity: i.quantity,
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

        let order = Self::create_order_on_state(
            &mut state,
            &effective_tok,
            CreateOrderRequest {
                customer_id: None,
                warehouse_id: req.warehouse_id,
                items: cart_items,
                discount_cents: None,
                promo_code: req.promo_code,
                tax_bps: req.tax_bps,
                shipping_cents: req.shipping_cents,
                shipping_address: req.shipping_address,
                payment_method: req.payment_method,
                idempotency_key: req.idempotency_key,
                simulate_payment_timeout: req.simulate_payment_timeout,
            },
        )?;

        if let Some(active_cart) = state.carts.iter_mut().find(|c| {
            c.status == CartStatus::Active
                && ((uid.is_some() && c.customer_user_id == uid)
                    || (ghash.is_some() && c.guest_token_hash == ghash))
        }) {
            active_cart.items.clear();
            active_cart.status = CartStatus::CheckedOut;
            active_cart.updated_at = Utc::now();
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
            expires_at: None,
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

    pub(crate) fn transfer_inventory_impl(
        &self,
        slug: &str,
        token: &str,
        req: TransferInventoryRequest,
    ) -> Result<InventoryLevel, FabricError> {
        if req.quantity <= 0 || req.from_warehouse_id == req.to_warehouse_id {
            return Err(FabricError::BadRequest(
                "transfer requires positive quantity between distinct warehouses".to_string(),
            ));
        }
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
            "inventory.transfer",
            "product",
            Some(&req.product_id),
            CmsPermission::InventoryAdjust,
        )?;
        if req.quantity <= 0 {
            return Err(FabricError::BadRequest(
                "transfer quantity must be positive".to_string(),
            ));
        }
        if req.from_warehouse_id == req.to_warehouse_id {
            return Err(FabricError::BadRequest(
                "source and destination warehouses must differ".to_string(),
            ));
        }
        if !state
            .warehouses
            .iter()
            .any(|w| w.warehouse_id == req.to_warehouse_id)
        {
            return Err(FabricError::NotFound(
                "destination warehouse not found".to_string(),
            ));
        }
        let reason = Self::bounded_text(&req.reason, "transfer reason", 500)?;
        let now = Utc::now();
        let src = state
            .inventory
            .iter_mut()
            .find(|l| l.product_id == req.product_id && l.warehouse_id == req.from_warehouse_id)
            .ok_or_else(|| {
                FabricError::NotFound("source warehouse inventory missing".to_string())
            })?;
        if src.available() < req.quantity {
            return Err(FabricError::Conflict(
                "insufficient available inventory in source warehouse".to_string(),
            ));
        }
        src.on_hand -= req.quantity;
        src.updated_at = now;

        let dest = if let Some(d) = state
            .inventory
            .iter_mut()
            .find(|l| l.product_id == req.product_id && l.warehouse_id == req.to_warehouse_id)
        {
            d.on_hand = d.on_hand.saturating_add(req.quantity);
            d.updated_at = now;
            d.clone()
        } else {
            let nl = InventoryLevel {
                product_id: req.product_id.clone(),
                warehouse_id: req.to_warehouse_id.clone(),
                on_hand: req.quantity,
                reserved: 0,
                committed: 0,
                damaged: 0,
                quarantined: 0,
                in_transit: 0,
                updated_at: now,
            };
            state.inventory.push(nl.clone());
            nl
        };
        let tx_ref = format!("xfer_{}", Uuid::new_v4().simple());
        Self::push_movement(
            &mut state,
            &req.product_id,
            &req.from_warehouse_id,
            MovementKind::TransferOut,
            -req.quantity,
            Some(tx_ref.clone()),
            reason.clone(),
            &actor.user_id,
        );
        Self::push_movement(
            &mut state,
            &req.product_id,
            &req.to_warehouse_id,
            MovementKind::TransferIn,
            req.quantity,
            Some(tx_ref),
            reason,
            &actor.user_id,
        );
        self.save_state(slug, state)?;
        Ok(dest)
    }

    pub(crate) fn expire_reservations_impl(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<usize, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let _ = self.authorize_and_audit(
            slug,
            &mut state,
            token,
            "inventory.expire_reservations",
            "inventory",
            None,
            CmsPermission::InventoryAdjust,
        )?;
        let released = Self::sweep_expired_reservations_inner(&mut state, Utc::now());
        if released > 0 {
            self.save_state(slug, state)?;
        }
        Ok(released)
    }

    /// Sweeps expired stock reservations across all cached/active sites (used by background cron).
    pub(crate) fn expire_all_reservations_impl(&self) -> Result<(usize, usize), FabricError> {
        let slugs: Vec<String> = {
            let guard = self.states.read();
            guard.keys().cloned().collect()
        };
        let mut sites_swept = 0usize;
        let mut total_released = 0usize;
        let now = Utc::now();
        for slug in slugs {
            let site_lock = self.site_lock(&slug);
            let _guard = site_lock
                .lock()
                .map_err(|p| FabricError::Internal(p.to_string()))?;
            let _dist = self.lock_distributed_peers(&slug)?;
            let mut state = self.load_for_write(&slug, "");
            sites_swept += 1;
            let released = Self::sweep_expired_reservations_inner(&mut state, now);
            if released > 0 {
                self.save_state(&slug, state)?;
                total_released += released;
            }
        }
        Ok((sites_swept, total_released))
    }

    pub(crate) fn capture_payment_impl(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
    ) -> Result<CmsPayment, FabricError> {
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
            "payments.capture",
            "order",
            Some(order_id),
            CmsPermission::OrdersWrite,
        )?;
        let Some(p_idx) = state.payments.iter().position(|p| p.order_id == order_id) else {
            return Err(FabricError::NotFound("payment not found".to_string()));
        };
        if state.payments[p_idx].status == PaymentStatus::Captured {
            return Ok(state.payments[p_idx].clone());
        }
        if matches!(
            state.payments[p_idx].status,
            PaymentStatus::Refunded
                | PaymentStatus::PartiallyRefunded
                | PaymentStatus::Voided
                | PaymentStatus::Failed
        ) {
            return Err(FabricError::Conflict(format!(
                "payment in status {:?} cannot be captured",
                state.payments[p_idx].status
            )));
        }
        if let Some(ord) = state.orders.iter().find(|o| o.order_id == order_id) {
            if matches!(ord.status, OrderStatus::Cancelled | OrderStatus::Refunded) {
                return Err(FabricError::Conflict(format!(
                    "order in status {:?} cannot be captured",
                    ord.status
                )));
            }
        }
        state.payments[p_idx].status = PaymentStatus::Captured;
        let updated = state.payments[p_idx].clone();
        if let Some(ord) = state.orders.iter_mut().find(|o| o.order_id == order_id) {
            ord.payment_status = PaymentStatus::Captured;
            if ord.status == OrderStatus::Pending {
                ord.status = OrderStatus::Confirmed;
            }
            ord.updated_at = Utc::now();
        }
        Self::push_audit(
            &mut state,
            Some(&actor),
            "payments.capture",
            "payment",
            Some(&updated.payment_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(updated)
    }

    pub(crate) fn process_payment_webhook_impl(
        &self,
        slug: &str,
        app_id: &str,
        req: PaymentWebhookRequest,
    ) -> Result<CmsOrder, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id);
        let clean_ev = req.event_id.trim().to_string();
        if clean_ev.is_empty() {
            return Err(FabricError::BadRequest("event_id required".to_string()));
        }
        // Idempotent consumer check (Scenario 9: event replay protection)
        if state.processed_event_ids.iter().any(|e| e == &clean_ev) {
            return state
                .orders
                .iter()
                .find(|o| o.order_id == req.order_id)
                .cloned()
                .ok_or_else(|| FabricError::NotFound("order not found".to_string()));
        }
        let Some(o_idx) = state.orders.iter().position(|o| o.order_id == req.order_id) else {
            return Err(FabricError::NotFound("order not found".to_string()));
        };
        state.processed_event_ids.insert(0, clean_ev.clone());
        if state.processed_event_ids.len() > MAX_PROCESSED_EVENTS {
            state.processed_event_ids.truncate(MAX_PROCESSED_EVENTS);
        }

        let now = Utc::now();
        let succeeded = req.outcome.eq_ignore_ascii_case("succeeded")
            || req.outcome.eq_ignore_ascii_case("captured");
        let ord_status = state.orders[o_idx].status;
        let pay_status = state.orders[o_idx].payment_status;
        let terminal_conflict = (succeeded
            && matches!(ord_status, OrderStatus::Cancelled | OrderStatus::Refunded))
            || (!succeeded && pay_status == PaymentStatus::Captured);
        if terminal_conflict {
            state.exceptions.insert(
                0,
                OperationalException {
                    exception_id: format!("exc_{}", Uuid::new_v4().simple()),
                    entity_type: "order".to_string(),
                    entity_id: req.order_id.clone(),
                    category: "webhook_terminal_conflict".to_string(),
                    severity: "high".to_string(),
                    detected_at: now,
                    attempt_history: vec![clean_ev.clone()],
                    owner_user_id: None,
                    required_action: "Review gateway webhook against terminal order/payment state"
                        .to_string(),
                    dependencies: vec![req.order_id.clone()],
                    status: ExceptionStatus::Open,
                    evidence: vec![format!(
                        "Webhook outcome '{}' conflicts with order {:?} / payment {:?}",
                        req.outcome, ord_status, pay_status
                    )],
                    resolution_note: None,
                    updated_at: now,
                },
            );
        } else if succeeded {
            state.orders[o_idx].payment_status = PaymentStatus::Captured;
            if state.orders[o_idx].status == OrderStatus::Pending {
                state.orders[o_idx].status = OrderStatus::Confirmed;
            }
            for pay in state
                .payments
                .iter_mut()
                .filter(|p| p.order_id == req.order_id)
            {
                pay.status = PaymentStatus::Captured;
            }
            for exc in state
                .exceptions
                .iter_mut()
                .filter(|e| e.entity_id == req.order_id && e.category == "payment_timeout")
            {
                exc.status = ExceptionStatus::Resolved;
                exc.resolution_note = Some(format!(
                    "Reconciled via delayed webhook ({})",
                    req.provider_ref
                ));
                exc.updated_at = now;
            }
        } else {
            state.orders[o_idx].payment_status = PaymentStatus::Failed;
            if state.orders[o_idx].status == OrderStatus::Pending {
                state.orders[o_idx].status = OrderStatus::Cancelled;
                Self::release_order_reservations(&mut state, &req.order_id, "webhook", now);
            }
        }
        state.orders[o_idx].updated_at = now;
        Self::push_audit(
            &mut state,
            None,
            "payments.webhook",
            "order",
            Some(&req.order_id),
            AuditOutcome::Allowed,
            Some(format!("event={} outcome={}", clean_ev, req.outcome)),
        );
        let updated = state.orders[o_idx].clone();
        self.save_state(slug, state)?;
        Ok(updated)
    }

    pub(crate) fn record_shipment_event_impl(
        &self,
        slug: &str,
        token: &str,
        shipment_id: &str,
        req: RecordShipmentEventRequest,
    ) -> Result<CmsShipment, FabricError> {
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
            "shipments.event",
            "shipment",
            Some(shipment_id),
            CmsPermission::FulfillmentShip,
        )?;
        let Some(idx) = state
            .shipments
            .iter()
            .position(|s| s.shipment_id == shipment_id)
        else {
            return Err(FabricError::NotFound("shipment not found".to_string()));
        };
        if state.shipments[idx]
            .events
            .iter()
            .any(|e| e.event_id == req.event_id)
        {
            return Ok(state.shipments[idx].clone());
        }
        let now = Utc::now();
        let ev = CmsShipmentEvent {
            event_id: req.event_id.clone(),
            status: req.status,
            detail: Self::bounded_text(&req.detail, "tracking detail", 500)?,
            occurred_at: now,
            source: req.source.unwrap_or_else(|| "carrier".to_string()),
        };
        let conflict = apply_carrier_tracking_event(&mut state.shipments[idx], ev);
        let updated = state.shipments[idx].clone();
        if let Some(reason) = conflict {
            state.exceptions.insert(
                0,
                OperationalException {
                    exception_id: format!("exc_{}", Uuid::new_v4().simple()),
                    entity_type: "shipment".to_string(),
                    entity_id: shipment_id.to_string(),
                    category: "shipment_contradiction".to_string(),
                    severity: "high".to_string(),
                    detected_at: now,
                    attempt_history: vec![req.event_id],
                    owner_user_id: Some(actor.user_id),
                    required_action: "Verify carrier proof-of-delivery and resolve conflict"
                        .to_string(),
                    dependencies: vec![updated.order_id.clone()],
                    status: ExceptionStatus::Open,
                    evidence: vec![reason],
                    resolution_note: None,
                    updated_at: now,
                },
            );
        }
        self.save_state(slug, state)?;
        Ok(updated)
    }

    pub(crate) fn resolve_exception_impl(
        &self,
        slug: &str,
        token: &str,
        exception_id: &str,
        req: ResolveExceptionRequest,
    ) -> Result<OperationalException, FabricError> {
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
            "exceptions.resolve",
            "exception",
            Some(exception_id),
            CmsPermission::ResolveExceptions,
        )?;
        let note = Self::bounded_text(&req.resolution_note, "resolution note", 1000)?;
        let Some(exc) = state
            .exceptions
            .iter_mut()
            .find(|e| e.exception_id == exception_id)
        else {
            return Err(FabricError::NotFound("exception not found".to_string()));
        };
        if exc.status == ExceptionStatus::Resolved {
            return Err(FabricError::Conflict(format!(
                "exception '{}' is already resolved",
                exception_id
            )));
        }
        exc.status = req.status;
        exc.owner_user_id = Some(actor.user_id.clone());
        exc.resolution_note = Some(note);
        exc.updated_at = Utc::now();
        let out = exc.clone();
        Self::push_audit(
            &mut state,
            Some(&actor),
            "exceptions.resolve",
            "exception",
            Some(exception_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(out)
    }
}
