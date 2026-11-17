// [LAYER: INFRASTRUCTURE]
//! Order Lifecycle, Inventory Reservations, Fulfillment, and Refunds for `CmsOpsStore`.

use std::collections::BTreeMap;

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    authorize_staff, calculate_promo_discount_cents, compute_order_totals, AccountKind,
    AuditOutcome, CheckoutStatus, CmsCheckoutSession, CmsOrder, CmsPayment, CmsPaymentAttempt,
    CmsPermission, CreateOrderRequest, ExceptionStatus, FabricError, FulfillmentStatus,
    MovementKind, OperationalException, OpsSiteState, OrderLineItem, OrderStatus, PaymentStatus,
    StockReservation, TransitionOrderRequest,
};
use crate::infrastructure::cms_ops::{CmsOpsStore, MAX_CLOSED_RESERVATIONS};

type CoalescedOrderLineKey = (String, Option<String>, BTreeMap<String, String>);

impl CmsOpsStore {
    pub(crate) fn sweep_expired_reservations_inner(
        state: &mut OpsSiteState,
        now: chrono::DateTime<Utc>,
    ) -> usize {
        let mut expired_releases = Vec::new();
        for res in &mut state.reservations {
            if res.active && res.expires_at.is_some_and(|exp| exp <= now) {
                res.active = false;
                if let Some(lvl) = state
                    .inventory
                    .iter_mut()
                    .find(|l| l.product_id == res.product_id && l.warehouse_id == res.warehouse_id)
                {
                    lvl.reserved = lvl.reserved.saturating_sub(res.quantity);
                    lvl.updated_at = now;
                }
                expired_releases.push((
                    res.order_id.clone(),
                    res.product_id.clone(),
                    res.warehouse_id.clone(),
                    res.quantity,
                ));
            }
        }
        let count = expired_releases.len();
        for (oid, pid, wh, qty) in &expired_releases {
            Self::push_movement(
                state,
                pid,
                wh,
                MovementKind::ExpireRelease,
                *qty,
                Some(oid.clone()),
                format!("Expired reservation released for {oid}"),
                "system",
            );
            Self::sync_search_projection_for_product(state, pid);
        }
        Self::prune_closed_reservations(state);
        count
    }
    pub(crate) fn prune_closed_reservations(state: &mut OpsSiteState) {
        let closed_count = state.reservations.iter().filter(|r| !r.active).count();
        if closed_count <= MAX_CLOSED_RESERVATIONS {
            return;
        }
        let mut to_drop = closed_count - MAX_CLOSED_RESERVATIONS;
        state.reservations.retain(|r| {
            if !r.active && to_drop > 0 {
                to_drop -= 1;
                false
            } else {
                true
            }
        });
    }

    pub(crate) fn create_order_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        req: CreateOrderRequest,
    ) -> Result<CmsOrder, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id);
        let order = match Self::create_order_on_state(&mut state, token, req) {
            Ok(ord) => ord,
            Err(e @ FabricError::Forbidden(_)) => {
                let _ = self.save_state(slug, state);
                return Err(e);
            }
            Err(e) => return Err(e),
        };
        self.save_state(slug, state)?;
        Ok(order)
    }

    pub(crate) fn create_order_on_state(
        state: &mut OpsSiteState,
        token: &str,
        req: CreateOrderRequest,
    ) -> Result<CmsOrder, FabricError> {
        Self::create_order_on_state_with_context(state, token, req, "default", "US")
    }

    pub(crate) fn create_order_on_state_with_context(
        state: &mut OpsSiteState,
        token: &str,
        req: CreateOrderRequest,
        storefront_id: &str,
        market: &str,
    ) -> Result<CmsOrder, FabricError> {
        let now = Utc::now();
        Self::sweep_expired_reservations_inner(state, now);

        let actor = Self::resolve_session_user(state, token)?;

        let customer_id = if actor.account_kind == AccountKind::Customer {
            let own_cid = actor.customer_id.clone().ok_or_else(|| {
                FabricError::BadRequest("customer profile not linked".to_string())
            })?;
            if let Some(ref requested) = req.customer_id {
                if requested != &own_cid {
                    Self::push_audit(
                        state,
                        Some(&actor),
                        "orders.create",
                        "customer",
                        Some(requested),
                        AuditOutcome::Denied,
                        Some("cross-customer order creation blocked".to_string()),
                    );
                    return Err(FabricError::Forbidden(
                        "customer cannot create orders for another customer".to_string(),
                    ));
                }
            }
            own_cid
        } else {
            authorize_staff(&actor, CmsPermission::OrdersWrite)?;
            let cid = req
                .customer_id
                .clone()
                .ok_or_else(|| FabricError::BadRequest("customer_id is required".to_string()))?;
            if !state.customers.iter().any(|c| c.customer_id == cid) {
                return Err(FabricError::NotFound("customer not found".to_string()));
            }
            cid
        };

        if let Some(ref idem) = req.idempotency_key {
            let clean_idem = idem.trim();
            if !clean_idem.is_empty() {
                if let Some(existing) = state
                    .orders
                    .iter()
                    .find(|o| {
                        o.idempotency_key.as_deref() == Some(clean_idem)
                            && o.customer_id == customer_id
                    })
                    .cloned()
                {
                    return Ok(existing);
                }
            }
        }

        let requested_wh_id = req.warehouse_id.filter(|s| !s.trim().is_empty());
        if req.items.is_empty() {
            return Err(FabricError::BadRequest(
                "order must include at least one item".to_string(),
            ));
        }

        // Coalesce identical `(product_id, variant_id, selections)` lines while tracking
        // per-product and per-variant totals to prevent split-line overselling or bound bypass.
        let mut coalesced: BTreeMap<CoalescedOrderLineKey, i64> = BTreeMap::new();
        let mut product_qty_totals: BTreeMap<String, i64> = BTreeMap::new();
        let mut variant_qty_totals: BTreeMap<(String, Option<String>), i64> = BTreeMap::new();
        for item in &req.items {
            if item.quantity <= 0 {
                return Err(FabricError::BadRequest("quantity must be > 0".to_string()));
            }
            let key = (
                item.product_id.clone(),
                item.variant_id.clone(),
                item.selections.clone(),
            );
            let entry = coalesced.entry(key).or_insert(0);
            *entry = entry
                .checked_add(item.quantity)
                .ok_or_else(|| FabricError::BadRequest("order quantity overflows".to_string()))?;
            let pt = product_qty_totals
                .entry(item.product_id.clone())
                .or_insert(0);
            *pt = pt
                .checked_add(item.quantity)
                .ok_or_else(|| FabricError::BadRequest("order quantity overflows".to_string()))?;
            let vt = variant_qty_totals
                .entry((item.product_id.clone(), item.variant_id.clone()))
                .or_insert(0);
            *vt = vt
                .checked_add(item.quantity)
                .ok_or_else(|| FabricError::BadRequest("order quantity overflows".to_string()))?;
        }

        let wh_id = requested_wh_id
            .unwrap_or_else(|| Self::pick_warehouse_for_order(state, &product_qty_totals));
        let mut lines = Vec::with_capacity(coalesced.len());
        for ((product_id, variant_id, selections), quantity) in &coalesced {
            let prod = state
                .products
                .iter()
                .find(|p| p.product_id == *product_id && p.active)
                .ok_or_else(|| FabricError::NotFound(format!("product '{product_id}' not found")))?
                .clone();
            if actor.account_kind == AccountKind::Customer {
                Self::product_storefront_eligible(&prod, storefront_id, market, now)
                    .map_err(FabricError::Conflict)?;
            }
            let customer_segment = state
                .customers
                .iter()
                .find(|c| c.customer_id == customer_id)
                .map(|c| c.segment.as_str());
            let pub_title = prod
                .published_snapshot
                .as_ref()
                .map(|s| s.content.title.as_str())
                .unwrap_or(&prod.title);
            let total_var_qty = variant_qty_totals
                .get(&(product_id.clone(), variant_id.clone()))
                .copied()
                .unwrap_or(*quantity);
            let (mut base_unit_price, line_sku, line_title, chosen_var_id, var_ver) = if let Some(
                vid,
            ) =
                variant_id.as_deref().filter(|s| !s.trim().is_empty())
            {
                let var = prod
                    .variants
                    .iter()
                    .find(|v| v.variant_id == vid && !v.retired)
                    .ok_or_else(|| {
                        FabricError::Conflict(format!("variant '{vid}' unavailable or retired"))
                    })?;
                let min_q = var.min_qty.max(1);
                if total_var_qty < min_q || var.max_qty.is_some_and(|mx| total_var_qty > mx) {
                    return Err(FabricError::BadRequest(format!(
                            "variant '{vid}' quantity {total_var_qty} must satisfy bounds ({min_q}..={})",
                            var.max_qty.unwrap_or(999)
                        )));
                }
                (
                    var.price_cents,
                    var.sku.clone(),
                    format!("{pub_title} ({})", var.label),
                    Some(var.variant_id.clone()),
                    var.version,
                )
            } else {
                let pub_price = prod
                    .published_snapshot
                    .as_ref()
                    .map(|s| s.price_cents)
                    .unwrap_or(prod.price_cents);
                (
                    pub_price,
                    prod.sku.clone(),
                    pub_title.to_string(),
                    None,
                    prod.version,
                )
            };
            let target_currency = prod
                .published_snapshot
                .as_ref()
                .map(|s| s.currency.as_str())
                .filter(|c| !c.trim().is_empty())
                .unwrap_or(prod.currency.as_str());
            let mut matching_books: Vec<_> = prod
                .price_books
                .iter()
                .filter(|pb| {
                    (pb.storefront_id == storefront_id || pb.storefront_id == "*")
                        && (pb.market.eq_ignore_ascii_case(market) || pb.market == "*")
                        && pb.currency.eq_ignore_ascii_case(target_currency)
                        && (pb.segment.is_none() || pb.segment.as_deref() == customer_segment)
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
                base_unit_price = best.unit_price_cents;
            }
            let (unit_price, cfg_snap) = if let Some(ref schema) = prod.config_schema {
                let resolved = crate::domain::types::validate_product_configuration(
                    schema,
                    selections,
                    base_unit_price,
                )?;
                (resolved.effective_price_cents, Some(resolved))
            } else {
                (base_unit_price, None)
            };
            let lvl = state
                .inventory
                .iter()
                .find(|l| l.product_id == *product_id && l.warehouse_id == wh_id)
                .ok_or_else(|| FabricError::NotFound("inventory record missing".to_string()))?;
            let product_requested = product_qty_totals
                .get(product_id)
                .copied()
                .unwrap_or(*quantity);
            if lvl.available() < product_requested {
                return Err(FabricError::Conflict(format!(
                    "insufficient stock for {} (available {}, requested {})",
                    line_sku,
                    lvl.available(),
                    product_requested
                )));
            }
            let line_total_cents = unit_price
                .checked_mul(*quantity)
                .ok_or_else(|| FabricError::BadRequest("order line total overflows".to_string()))?;
            let pub_ver = prod.published_version.unwrap_or(prod.version);
            let clean_promo_key = req
                .promo_code
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_ascii_uppercase)
                .unwrap_or_else(|| "none".to_string());
            lines.push(OrderLineItem {
                product_id: prod.product_id,
                variant_id: chosen_var_id,
                sku: line_sku.clone(),
                title: line_title,
                quantity: *quantity,
                unit_price_cents: unit_price,
                line_total_cents,
                offer_key: Some(format!(
                    "ofr:{product_id}:{line_sku}:{storefront_id}:{market}:{unit_price}:{clean_promo_key}:v{pub_ver}:vv{var_ver}"
                )),
                product_version: Some(pub_ver),
                config_snapshot: cfg_snap,
            });
        }

        let gross_subtotal: i64 = lines.iter().map(|l| l.line_total_cents).sum();
        let mut promo_discount = 0i64;
        let clean_promo = req
            .promo_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase());
        let promo_idx_to_consume = if let Some(ref code) = clean_promo {
            let promo_idx = state
                .promotions
                .iter()
                .position(|p| p.code.eq_ignore_ascii_case(code))
                .ok_or_else(|| {
                    FabricError::BadRequest(format!("promotion code '{code}' not found"))
                })?;
            promo_discount =
                calculate_promo_discount_cents(&state.promotions[promo_idx], gross_subtotal, now)?;
            Some(promo_idx)
        } else {
            None
        };

        let manual_discount = if actor.account_kind == AccountKind::Customer {
            if req.discount_cents.unwrap_or(0) > 0 {
                return Err(FabricError::Forbidden(
                    "customers cannot specify manual order discounts".to_string(),
                ));
            }
            0
        } else {
            req.discount_cents.unwrap_or(0).max(0)
        };
        let tax_bps = req.tax_bps.unwrap_or(825);
        if !(0..=3000).contains(&tax_bps) {
            return Err(FabricError::BadRequest(
                "tax_bps must be between 0 and 3000".to_string(),
            ));
        }
        let shipping_cents = req.shipping_cents.unwrap_or(0);
        if shipping_cents < 0 {
            return Err(FabricError::BadRequest(
                "shipping_cents cannot be negative".to_string(),
            ));
        }
        let total_discount = manual_discount.saturating_add(promo_discount);
        let (subtotal, discount, tax, merch_total) =
            compute_order_totals(&lines, total_discount, tax_bps)?;
        let total = merch_total
            .checked_add(shipping_cents)
            .ok_or_else(|| FabricError::BadRequest("order total overflows".to_string()))?;
        if let Some(p_idx) = promo_idx_to_consume {
            state.promotions[p_idx].used_count =
                state.promotions[p_idx].used_count.saturating_add(1);
        }
        let method = req
            .payment_method
            .map(|m| m.trim().chars().take(32).collect::<String>())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "card".to_string());
        let order_id = format!("ord_{}", Uuid::new_v4().simple());
        let is_timeout = req.simulate_payment_timeout.unwrap_or(false);
        let res_expires = if is_timeout {
            Some(now + chrono::Duration::minutes(15))
        } else {
            None
        };

        for line in &lines {
            if let Some(lvl) = state
                .inventory
                .iter_mut()
                .find(|l| l.product_id == line.product_id && l.warehouse_id == wh_id)
            {
                lvl.reserved = lvl.reserved.saturating_add(line.quantity);
                lvl.updated_at = now;
            }
            state.reservations.push(StockReservation {
                reservation_id: format!("res_{}", Uuid::new_v4().simple()),
                order_id: order_id.clone(),
                product_id: line.product_id.clone(),
                warehouse_id: wh_id.clone(),
                quantity: line.quantity,
                active: true,
                expires_at: res_expires,
                created_at: now,
            });
            Self::push_movement(
                state,
                &line.product_id,
                &wh_id,
                MovementKind::Reserve,
                -line.quantity,
                Some(order_id.clone()),
                format!("Reserved for {order_id}"),
                &actor.user_id,
            );
        }
        Self::prune_closed_reservations(state);
        for line in &lines {
            Self::sync_search_projection_for_product(state, &line.product_id);
        }

        let (ord_status, pay_status) = if is_timeout {
            (OrderStatus::Pending, PaymentStatus::Ambiguous)
        } else {
            (OrderStatus::Confirmed, PaymentStatus::Captured)
        };
        let policy_ver = if state.policy_version.is_empty() {
            "c17.v1".to_string()
        } else {
            state.policy_version.clone()
        };
        let clean_idem = req
            .idempotency_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let order = CmsOrder {
            order_id: order_id.clone(),
            customer_id: customer_id.clone(),
            warehouse_id: wh_id,
            items: lines,
            subtotal_cents: subtotal,
            discount_cents: discount,
            tax_cents: tax,
            shipping_cents,
            total_cents: total,
            promo_code: clean_promo.clone(),
            policy_version: policy_ver.clone(),
            idempotency_key: clean_idem.clone(),
            shipping_address: req.shipping_address,
            status: ord_status,
            fulfillment_status: FulfillmentStatus::Pending,
            payment_status: pay_status,
            created_at: now,
            updated_at: now,
        };
        state.orders.insert(0, order.clone());
        let pay_id = format!("pay_{}", Uuid::new_v4().simple());
        state.payments.insert(
            0,
            CmsPayment {
                payment_id: pay_id.clone(),
                order_id: order_id.clone(),
                customer_id,
                amount_cents: total,
                refunded_cents: 0,
                status: pay_status,
                method,
                created_at: now,
            },
        );
        state.payment_attempts.insert(
            0,
            CmsPaymentAttempt {
                attempt_id: format!("pat_{}", Uuid::new_v4().simple()),
                order_id: order_id.clone(),
                idempotency_key: clean_idem.clone(),
                provider_ref: format!("prov_{}", Uuid::new_v4().simple()),
                amount_cents: total,
                status: pay_status,
                error_message: is_timeout
                    .then(|| "Payment gateway timed out awaiting confirmation".to_string()),
                created_at: now,
            },
        );
        state.checkouts.insert(
            0,
            CmsCheckoutSession {
                checkout_id: format!("chk_{}", Uuid::new_v4().simple()),
                cart_id: None,
                order_id: Some(order_id.clone()),
                idempotency_key: clean_idem.unwrap_or_else(|| order_id.clone()),
                payment_status: pay_status,
                promo_code: clean_promo,
                policy_version: policy_ver,
                total_cents: total,
                status: if is_timeout {
                    CheckoutStatus::PaymentPending
                } else {
                    CheckoutStatus::Completed
                },
                expires_at: now + chrono::Duration::minutes(30),
                created_at: now,
                updated_at: now,
            },
        );
        if is_timeout {
            state.exceptions.insert(
                0,
                OperationalException {
                    exception_id: format!("exc_{}", Uuid::new_v4().simple()),
                    entity_type: "order".to_string(),
                    entity_id: order_id.clone(),
                    category: "payment_timeout".to_string(),
                    severity: "high".to_string(),
                    detected_at: now,
                    attempt_history: vec![format!("Payment timeout on {pay_id}")],
                    owner_user_id: None,
                    required_action: "Await delayed payment webhook or verify provider status"
                        .to_string(),
                    dependencies: vec![pay_id],
                    status: ExceptionStatus::Open,
                    evidence: vec!["Gateway response timed out before confirmation".to_string()],
                    resolution_note: None,
                    updated_at: now,
                },
            );
        }
        Self::push_activity(
            state,
            "order",
            &order_id,
            format!(
                "Order {order_id} placed & stock reserved (${:.2})",
                total as f64 / 100.0
            ),
            Some(&actor.user_id),
        );
        Self::push_audit(
            state,
            Some(&actor),
            "orders.create",
            "order",
            Some(&order_id),
            AuditOutcome::Allowed,
            None,
        );
        Ok(order)
    }

    pub(crate) fn transition_order_impl(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: TransitionOrderRequest,
    ) -> Result<CmsOrder, FabricError> {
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
            "orders.transition",
            "order",
            Some(order_id),
            CmsPermission::OrdersWrite,
        )?;
        let Some(idx) = state.orders.iter().position(|o| o.order_id == order_id) else {
            return Err(FabricError::NotFound("order not found".to_string()));
        };
        let current = state.orders[idx].status;
        if req.status == OrderStatus::Cancelled
            && matches!(
                state.orders[idx].fulfillment_status,
                FulfillmentStatus::PartiallyFulfilled | FulfillmentStatus::Fulfilled
            )
        {
            let now = Utc::now();
            state.exceptions.insert(
                0,
                OperationalException {
                    exception_id: format!("exc_{}", Uuid::new_v4().simple()),
                    entity_type: "order".to_string(),
                    entity_id: order_id.to_string(),
                    category: "cancellation_conflict".to_string(),
                    severity: "high".to_string(),
                    detected_at: now,
                    attempt_history: vec!["Cancel requested after fulfillment started".to_string()],
                    owner_user_id: Some(actor.user_id.clone()),
                    required_action: "Coordinate return/recall instead of cancel".to_string(),
                    dependencies: vec![],
                    status: ExceptionStatus::Open,
                    evidence: vec![format!(
                        "fulfillment_status={:?}",
                        state.orders[idx].fulfillment_status
                    )],
                    resolution_note: None,
                    updated_at: now,
                },
            );
            let _ = self.save_state(slug, state);
            return Err(FabricError::Conflict(
                "cannot cancel order after fulfillment has started".to_string(),
            ));
        }
        if !current.can_transition_to(req.status) {
            return Err(FabricError::Conflict(format!(
                "invalid order transition from {:?} to {:?}",
                current, req.status
            )));
        }
        if matches!(
            req.status,
            OrderStatus::Confirmed
                | OrderStatus::Processing
                | OrderStatus::Fulfilled
                | OrderStatus::Completed
        ) && !matches!(
            state.orders[idx].payment_status,
            PaymentStatus::Captured | PaymentStatus::PartiallyRefunded
        ) {
            return Err(FabricError::Conflict(format!(
                "cannot transition unpaid order (payment_status={:?}) to {:?}",
                state.orders[idx].payment_status, req.status
            )));
        }
        let now = Utc::now();
        state.orders[idx].status = req.status;
        if req.status == OrderStatus::Cancelled {
            state.orders[idx].fulfillment_status = FulfillmentStatus::Cancelled;
        }
        state.orders[idx].updated_at = now;
        if req.status == OrderStatus::Cancelled {
            Self::release_order_reservations(&mut state, order_id, &actor.user_id, now);
            Self::release_order_promo(&mut state, idx);
            if let Some(p_idx) = state.payments.iter().position(|p| p.order_id == order_id) {
                let pay_status = state.payments[p_idx].status;
                let remaining = state.payments[p_idx]
                    .amount_cents
                    .saturating_sub(state.payments[p_idx].refunded_cents);
                if matches!(
                    pay_status,
                    PaymentStatus::Captured | PaymentStatus::PartiallyRefunded
                ) && remaining > 0
                {
                    let _ = Self::execute_refund_inner(
                        &mut state,
                        order_id,
                        remaining,
                        "Order cancelled".to_string(),
                        &actor.user_id,
                    )?;
                    if let Some(ord) = state.orders.iter_mut().find(|o| o.order_id == order_id) {
                        ord.status = OrderStatus::Cancelled;
                    }
                } else if matches!(
                    pay_status,
                    PaymentStatus::Pending | PaymentStatus::Authorized | PaymentStatus::Ambiguous
                ) {
                    state.payments[p_idx].status = PaymentStatus::Voided;
                    if let Some(ord) = state.orders.iter_mut().find(|o| o.order_id == order_id) {
                        ord.payment_status = PaymentStatus::Voided;
                    }
                }
            }
        }
        let updated = state
            .orders
            .iter()
            .find(|o| o.order_id == order_id)
            .cloned()
            .unwrap();
        Self::push_audit(
            &mut state,
            Some(&actor),
            "orders.transition",
            "order",
            Some(order_id),
            AuditOutcome::Allowed,
            Some(format!("{:?}->{:?}", current, req.status)),
        );
        self.save_state(slug, state)?;
        Ok(updated)
    }

    pub(crate) fn release_order_promo(state: &mut OpsSiteState, order_idx: usize) {
        if let Some(code) = state
            .orders
            .get_mut(order_idx)
            .and_then(|o| o.promo_code.take())
        {
            if let Some(promo) = state
                .promotions
                .iter_mut()
                .find(|p| p.code.eq_ignore_ascii_case(&code))
            {
                promo.used_count = promo.used_count.saturating_sub(1);
            }
        }
    }

    pub(crate) fn release_order_reservations(
        state: &mut OpsSiteState,
        order_id: &str,
        actor_user_id: &str,
        now: chrono::DateTime<Utc>,
    ) {
        let mut releases = Vec::new();
        for res in &mut state.reservations {
            if res.order_id == order_id && res.active {
                res.active = false;
                if let Some(lvl) = state
                    .inventory
                    .iter_mut()
                    .find(|l| l.product_id == res.product_id && l.warehouse_id == res.warehouse_id)
                {
                    lvl.reserved = lvl.reserved.saturating_sub(res.quantity);
                    lvl.updated_at = now;
                }
                releases.push((
                    res.product_id.clone(),
                    res.warehouse_id.clone(),
                    res.quantity,
                ));
            }
        }
        for (prod_id, wh_id, qty) in releases {
            Self::push_movement(
                state,
                &prod_id,
                &wh_id,
                MovementKind::Release,
                qty,
                Some(order_id.to_string()),
                format!("Released reservation on {order_id}"),
                actor_user_id,
            );
            Self::sync_search_projection_for_product(state, &prod_id);
        }
        Self::prune_closed_reservations(state);
    }
}
