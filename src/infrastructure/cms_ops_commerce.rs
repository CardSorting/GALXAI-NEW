// [LAYER: INFRASTRUCTURE]
//! Order Lifecycle, Inventory Reservations, Fulfillment, and Refunds for `CmsOpsStore`.

use std::collections::BTreeMap;

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    authorize_staff, compute_order_totals, validate_display_name, AccountKind, AuditOutcome,
    CmsOrder, CmsPayment, CmsPermission, CmsRefund, CmsShipment, CreateOrderRequest, FabricError,
    FulfillOrderRequest, IssueRefundRequest, MovementKind, OpsSiteState, OrderLineItem,
    OrderStatus, PaymentStatus, StockReservation, TransitionOrderRequest,
};
use crate::infrastructure::cms_ops::{CmsOpsStore, MAX_CLOSED_RESERVATIONS};

impl CmsOpsStore {
    fn prune_closed_reservations(state: &mut OpsSiteState) {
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
        let actor = Self::resolve_session_user(&state, token)?;

        let customer_id = if actor.account_kind == AccountKind::Customer {
            let own_cid = actor.customer_id.clone().ok_or_else(|| {
                FabricError::BadRequest("customer profile not linked".to_string())
            })?;
            if let Some(ref requested) = req.customer_id {
                if requested != &own_cid {
                    Self::push_audit(
                        &mut state,
                        Some(&actor),
                        "orders.create",
                        "customer",
                        Some(requested),
                        AuditOutcome::Denied,
                        Some("cross-customer order creation blocked".to_string()),
                    );
                    let _ = self.save_state(slug, state);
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

        let wh_id = req.warehouse_id.unwrap_or_else(|| "wh_primary".to_string());
        if req.items.is_empty() {
            return Err(FabricError::BadRequest(
                "order must include at least one item".to_string(),
            ));
        }

        // Coalesce duplicate SKUs in a single order to prevent multi-line overselling.
        let mut coalesced: BTreeMap<String, i64> = BTreeMap::new();
        for item in &req.items {
            if item.quantity <= 0 {
                return Err(FabricError::BadRequest("quantity must be > 0".to_string()));
            }
            let entry = coalesced.entry(item.product_id.clone()).or_insert(0);
            *entry = entry
                .checked_add(item.quantity)
                .ok_or_else(|| FabricError::BadRequest("order quantity overflows".to_string()))?;
        }

        let mut lines = Vec::with_capacity(coalesced.len());
        for (product_id, quantity) in &coalesced {
            let prod = state
                .products
                .iter()
                .find(|p| p.product_id == *product_id && p.active)
                .ok_or_else(|| FabricError::NotFound(format!("product '{product_id}' not found")))?
                .clone();
            let lvl = state
                .inventory
                .iter()
                .find(|l| l.product_id == *product_id && l.warehouse_id == wh_id)
                .ok_or_else(|| FabricError::NotFound("inventory record missing".to_string()))?;
            if lvl.available() < *quantity {
                return Err(FabricError::Conflict(format!(
                    "insufficient stock for {} (available {}, requested {})",
                    prod.sku,
                    lvl.available(),
                    quantity
                )));
            }
            let line_total_cents = prod
                .price_cents
                .checked_mul(*quantity)
                .ok_or_else(|| FabricError::BadRequest("order line total overflows".to_string()))?;
            lines.push(OrderLineItem {
                product_id: prod.product_id,
                sku: prod.sku,
                title: prod.title,
                quantity: *quantity,
                unit_price_cents: prod.price_cents,
                line_total_cents,
            });
        }

        let (subtotal, discount, tax, total) = compute_order_totals(
            &lines,
            req.discount_cents.unwrap_or(0),
            req.tax_bps.unwrap_or(825),
        )?;
        let method = req
            .payment_method
            .map(|m| m.trim().chars().take(32).collect::<String>())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "card".to_string());
        let now = Utc::now();
        let order_id = format!("ord_{}", Uuid::new_v4().simple());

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
                created_at: now,
            });
            Self::push_movement(
                &mut state,
                &line.product_id,
                &wh_id,
                MovementKind::Reserve,
                -line.quantity,
                Some(order_id.clone()),
                format!("Reserved for {order_id}"),
                &actor.user_id,
            );
        }
        Self::prune_closed_reservations(&mut state);

        let order = CmsOrder {
            order_id: order_id.clone(),
            customer_id: customer_id.clone(),
            warehouse_id: wh_id,
            items: lines,
            subtotal_cents: subtotal,
            discount_cents: discount,
            tax_cents: tax,
            total_cents: total,
            status: OrderStatus::Confirmed,
            payment_status: PaymentStatus::Captured,
            created_at: now,
            updated_at: now,
        };
        state.orders.insert(0, order.clone());
        state.payments.insert(
            0,
            CmsPayment {
                payment_id: format!("pay_{}", Uuid::new_v4().simple()),
                order_id: order_id.clone(),
                customer_id,
                amount_cents: total,
                refunded_cents: 0,
                status: PaymentStatus::Captured,
                method,
                created_at: now,
            },
        );
        Self::push_activity(
            &mut state,
            "order",
            &order_id,
            format!(
                "Order {order_id} placed & stock reserved (${:.2})",
                total as f64 / 100.0
            ),
            Some(&actor.user_id),
        );
        Self::push_audit(
            &mut state,
            Some(&actor),
            "orders.create",
            "order",
            Some(&order_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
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
        if !current.can_transition_to(req.status) {
            return Err(FabricError::Conflict(format!(
                "invalid order transition from {:?} to {:?}",
                current, req.status
            )));
        }
        let now = Utc::now();
        state.orders[idx].status = req.status;
        state.orders[idx].updated_at = now;
        if req.status == OrderStatus::Cancelled {
            Self::release_order_reservations(&mut state, order_id, &actor.user_id, now);
            let remaining = state
                .payments
                .iter()
                .find(|p| p.order_id == order_id)
                .map(|p| p.amount_cents.saturating_sub(p.refunded_cents))
                .unwrap_or(0);
            if remaining > 0 {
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
        }
        Self::prune_closed_reservations(state);
    }

    pub(crate) fn fulfill_order_impl(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: FulfillOrderRequest,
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
            "orders.fulfill",
            "order",
            Some(order_id),
            CmsPermission::FulfillmentShip,
        )?;
        let carrier = validate_display_name(&req.carrier)?;
        let tracking_number = validate_display_name(&req.tracking_number)?;
        let Some(idx) = state.orders.iter().position(|o| o.order_id == order_id) else {
            return Err(FabricError::NotFound("order not found".to_string()));
        };
        if !state.orders[idx]
            .status
            .can_transition_to(OrderStatus::Fulfilled)
        {
            return Err(FabricError::Conflict(format!(
                "order in status {:?} cannot be fulfilled",
                state.orders[idx].status
            )));
        }
        let now = Utc::now();
        let mut fulfilled_lines = Vec::new();
        for res in &mut state.reservations {
            if res.order_id == order_id && res.active {
                res.active = false;
                if let Some(lvl) = state
                    .inventory
                    .iter_mut()
                    .find(|l| l.product_id == res.product_id && l.warehouse_id == res.warehouse_id)
                {
                    lvl.reserved = lvl.reserved.saturating_sub(res.quantity);
                    lvl.on_hand = lvl.on_hand.saturating_sub(res.quantity);
                    lvl.updated_at = now;
                }
                fulfilled_lines.push((
                    res.product_id.clone(),
                    res.warehouse_id.clone(),
                    res.quantity,
                ));
            }
        }
        for (prod_id, wh_id, qty) in fulfilled_lines {
            Self::push_movement(
                &mut state,
                &prod_id,
                &wh_id,
                MovementKind::Fulfill,
                -qty,
                Some(order_id.to_string()),
                format!("Shipped for {order_id}"),
                &actor.user_id,
            );
        }
        Self::prune_closed_reservations(&mut state);
        let customer_id = state.orders[idx].customer_id.clone();
        let warehouse_id = state.orders[idx].warehouse_id.clone();
        state.orders[idx].status = OrderStatus::Fulfilled;
        state.orders[idx].updated_at = now;

        let shipment = CmsShipment {
            shipment_id: format!("shp_{}", Uuid::new_v4().simple()),
            order_id: order_id.to_string(),
            customer_id,
            warehouse_id,
            carrier,
            tracking_number,
            status: "in_transit".to_string(),
            shipped_at: now,
        };
        state.shipments.insert(0, shipment.clone());
        Self::push_activity(
            &mut state,
            "shipment",
            &shipment.shipment_id,
            format!(
                "Order {order_id} shipped via {} ({})",
                shipment.carrier, shipment.tracking_number
            ),
            Some(&actor.user_id),
        );
        Self::push_audit(
            &mut state,
            Some(&actor),
            "orders.fulfill",
            "shipment",
            Some(&shipment.shipment_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(shipment)
    }

    pub(crate) fn execute_refund_inner(
        state: &mut OpsSiteState,
        order_id: &str,
        amount_cents: i64,
        reason: String,
        actor_user_id: &str,
    ) -> Result<CmsRefund, FabricError> {
        if amount_cents <= 0 {
            return Err(FabricError::BadRequest(
                "refund amount must be positive".to_string(),
            ));
        }
        let reason_clean = Self::bounded_text(&reason, "refund reason", 1000)?;
        let Some(p_idx) = state.payments.iter().position(|p| p.order_id == order_id) else {
            return Err(FabricError::NotFound(
                "payment for order not found".to_string(),
            ));
        };
        let remaining = state.payments[p_idx]
            .amount_cents
            .checked_sub(state.payments[p_idx].refunded_cents)
            .ok_or_else(|| FabricError::Internal("corrupt payment refund balance".to_string()))?;
        if amount_cents > remaining {
            return Err(FabricError::Conflict(format!(
                "refund amount {amount_cents} exceeds remaining balance {remaining}"
            )));
        }
        state.payments[p_idx].refunded_cents = state.payments[p_idx]
            .refunded_cents
            .checked_add(amount_cents)
            .ok_or_else(|| FabricError::BadRequest("refunded amount overflows".to_string()))?;
        let fully = state.payments[p_idx].refunded_cents >= state.payments[p_idx].amount_cents;
        state.payments[p_idx].status = if fully {
            PaymentStatus::Refunded
        } else {
            PaymentStatus::PartiallyRefunded
        };
        let payment_id = state.payments[p_idx].payment_id.clone();
        let now = Utc::now();
        let mut released_unfulfilled = false;
        if let Some(ord) = state.orders.iter_mut().find(|o| o.order_id == order_id) {
            ord.payment_status = state.payments[p_idx].status;
            if fully && ord.status.can_transition_to(OrderStatus::Refunded) {
                if !matches!(
                    ord.status,
                    OrderStatus::Fulfilled | OrderStatus::Completed | OrderStatus::Cancelled
                ) {
                    released_unfulfilled = true;
                }
                ord.status = OrderStatus::Refunded;
            }
            ord.updated_at = now;
        }
        if released_unfulfilled {
            Self::release_order_reservations(state, order_id, actor_user_id, now);
        }
        let refund = CmsRefund {
            refund_id: format!("ref_{}", Uuid::new_v4().simple()),
            order_id: order_id.to_string(),
            payment_id,
            amount_cents,
            reason: reason_clean,
            approved_by_user_id: actor_user_id.to_string(),
            created_at: now,
        };
        state.refunds.insert(0, refund.clone());
        Ok(refund)
    }

    pub(crate) fn issue_refund_impl(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: IssueRefundRequest,
    ) -> Result<CmsRefund, FabricError> {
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
            "payments.refund",
            "order",
            Some(order_id),
            CmsPermission::PaymentsRefund,
        )?;
        let refund = Self::execute_refund_inner(
            &mut state,
            order_id,
            req.amount_cents,
            req.reason,
            &actor.user_id,
        )?;
        Self::push_activity(
            &mut state,
            "refund",
            &refund.refund_id,
            format!(
                "Refunded ${:.2} on {order_id}",
                refund.amount_cents as f64 / 100.0
            ),
            Some(&actor.user_id),
        );
        Self::push_audit(
            &mut state,
            Some(&actor),
            "payments.refund",
            "refund",
            Some(&refund.refund_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(refund)
    }
}
