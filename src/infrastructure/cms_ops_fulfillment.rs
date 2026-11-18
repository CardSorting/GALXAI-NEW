// [LAYER: INFRASTRUCTURE]
//! Fulfillment, Shipment Dispatch, and Payment Refunds for `CmsOpsStore`.

use std::collections::BTreeMap;

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    validate_display_name, AuditOutcome, CmsPermission, CmsRefund, CmsShipment, CmsShipmentEvent,
    FabricError, FulfillOrderRequest, FulfillmentStatus, IssueRefundRequest, MovementKind,
    OpsSiteState, OrderLineItem, OrderStatus, PaymentStatus, ShipmentStatus,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

impl CmsOpsStore {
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
        let mut state = self.load_for_write(slug, "")?;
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
        if !matches!(
            state.orders[idx].payment_status,
            PaymentStatus::Captured | PaymentStatus::PartiallyRefunded
        ) {
            return Err(FabricError::Conflict(format!(
                "order payment in status {:?} cannot be fulfilled before capture",
                state.orders[idx].payment_status
            )));
        }
        let now = Utc::now();
        let mut prior_shipped: BTreeMap<(String, Option<String>), i64> = BTreeMap::new();
        for shp in state.shipments.iter().filter(|s| s.order_id == order_id) {
            for li in &shp.shipped_items {
                *prior_shipped
                    .entry((li.product_id.clone(), li.variant_id.clone()))
                    .or_insert(0) += li.quantity;
            }
        }
        let mut to_ship: BTreeMap<(String, Option<String>), i64> = BTreeMap::new();
        if req.items.is_empty() {
            for li in &state.orders[idx].items {
                let key = (li.product_id.clone(), li.variant_id.clone());
                let already = prior_shipped.get(&key).copied().unwrap_or(0);
                let rem = (li.quantity - already).max(0);
                if rem > 0 {
                    *to_ship.entry(key).or_insert(0) += rem;
                }
            }
        } else {
            for item in &req.items {
                if item.quantity <= 0 {
                    return Err(FabricError::BadRequest(
                        "shipment item quantity must be positive".to_string(),
                    ));
                }
                let matched_line = state.orders[idx]
                    .items
                    .iter()
                    .find(|l| {
                        l.product_id == item.product_id
                            && (item.variant_id.is_none() || l.variant_id == item.variant_id)
                    })
                    .ok_or_else(|| {
                        FabricError::BadRequest(format!(
                            "product '{}' (variant {:?}) not in order",
                            item.product_id, item.variant_id
                        ))
                    })?;
                let key = (
                    matched_line.product_id.clone(),
                    matched_line.variant_id.clone(),
                );
                *to_ship.entry(key).or_insert(0) += item.quantity;
            }
            for (key, qty) in &to_ship {
                let ordered = state.orders[idx]
                    .items
                    .iter()
                    .filter(|l| l.product_id == key.0 && l.variant_id == key.1)
                    .map(|l| l.quantity)
                    .sum::<i64>();
                let already = prior_shipped.get(key).copied().unwrap_or(0);
                if already + qty > ordered {
                    return Err(FabricError::Conflict(format!(
                        "cannot ship {qty} of '{}' (ordered {ordered}, already shipped {already})",
                        key.0
                    )));
                }
            }
        }
        if to_ship.is_empty() {
            return Err(FabricError::Conflict(
                "no remaining unshipped items on order".to_string(),
            ));
        }

        let mut shipped_items = Vec::new();
        let mut fulfilled_lines = Vec::new();
        for ((pid, vid), ship_qty) in &to_ship {
            if let Some(orig) = state.orders[idx]
                .items
                .iter()
                .find(|l| l.product_id == *pid && l.variant_id == *vid)
                .cloned()
            {
                shipped_items.push(OrderLineItem {
                    product_id: orig.product_id,
                    variant_id: orig.variant_id,
                    sku: orig.sku,
                    title: orig.title,
                    quantity: *ship_qty,
                    unit_price_cents: orig.unit_price_cents,
                    line_total_cents: orig.unit_price_cents.saturating_mul(*ship_qty),
                    ..orig
                });
            }
            let mut rem_to_deduct = *ship_qty;
            for res in &mut state.reservations {
                if res.order_id == order_id
                    && res.active
                    && res.product_id == *pid
                    && rem_to_deduct > 0
                {
                    let take = rem_to_deduct.min(res.quantity);
                    res.quantity -= take;
                    if res.quantity <= 0 {
                        res.active = false;
                    }
                    rem_to_deduct -= take;
                    if let Some(lvl) = state
                        .inventory
                        .iter_mut()
                        .find(|l| l.product_id == *pid && l.warehouse_id == res.warehouse_id)
                    {
                        lvl.reserved = lvl.reserved.saturating_sub(take);
                        lvl.on_hand = lvl.on_hand.saturating_sub(take);
                        lvl.committed = lvl.committed.saturating_add(take);
                        lvl.updated_at = now;
                    }
                    fulfilled_lines.push((pid.clone(), res.warehouse_id.clone(), take));
                }
            }
            // If reservation expired before fulfillment, enforce real stock deduction instead of phantom shipping.
            if rem_to_deduct > 0 {
                let wh_id = state.orders[idx].warehouse_id.clone();
                let lvl = state
                    .inventory
                    .iter_mut()
                    .find(|l| l.product_id == *pid && l.warehouse_id == wh_id)
                    .ok_or_else(|| {
                        FabricError::Conflict(format!(
                            "insufficient unreserved stock in '{wh_id}' to fulfill expired reservation"
                        ))
                    })?;
                if lvl.available() < rem_to_deduct {
                    return Err(FabricError::Conflict(format!(
                        "reservation expired and only {} available units remain for fulfillment",
                        lvl.available()
                    )));
                }
                lvl.on_hand = lvl.on_hand.saturating_sub(rem_to_deduct);
                lvl.committed = lvl.committed.saturating_add(rem_to_deduct);
                lvl.updated_at = now;
                fulfilled_lines.push((pid.clone(), wh_id, rem_to_deduct));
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
        for li in &shipped_items {
            Self::sync_search_projection_for_product(&mut state, &li.product_id);
        }
        let customer_id = state.orders[idx].customer_id.clone();
        let warehouse_id = state.orders[idx].warehouse_id.clone();
        let all_shipped = state.orders[idx].items.iter().all(|li| {
            let key = (li.product_id.clone(), li.variant_id.clone());
            let prev = prior_shipped.get(&key).copied().unwrap_or(0);
            let cur = to_ship.get(&key).copied().unwrap_or(0);
            prev + cur >= li.quantity
        });
        state.orders[idx].fulfillment_status = if all_shipped {
            FulfillmentStatus::Fulfilled
        } else {
            FulfillmentStatus::PartiallyFulfilled
        };
        state.orders[idx].status = if all_shipped {
            OrderStatus::Fulfilled
        } else {
            OrderStatus::Processing
        };
        state.orders[idx].updated_at = now;

        let shipment = CmsShipment {
            shipment_id: format!("shp_{}", Uuid::new_v4().simple()),
            order_id: order_id.to_string(),
            customer_id,
            warehouse_id,
            carrier,
            tracking_number,
            status: "in_transit".to_string(),
            shipment_status: ShipmentStatus::InTransit,
            shipped_items,
            events: vec![CmsShipmentEvent {
                event_id: format!("shpev_{}", Uuid::new_v4().simple()),
                status: ShipmentStatus::InTransit,
                detail: "Shipment dispatched from warehouse".to_string(),
                occurred_at: now,
                source: "warehouse".to_string(),
            }],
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
        let aid = state.app_id.clone();
        self.save_state(slug, state)?;
        drop((_dist, _guard));
        self.after_order_mutation_hooks(slug, &aid, order_id, Some("shipment_dispatched"), "");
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
        if !matches!(
            state.payments[p_idx].status,
            PaymentStatus::Captured | PaymentStatus::PartiallyRefunded
        ) {
            return Err(FabricError::Conflict(format!(
                "cannot refund payment in status {:?}",
                state.payments[p_idx].status
            )));
        }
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
            if let Some(o_idx) = state.orders.iter().position(|o| o.order_id == order_id) {
                Self::release_order_promo(state, o_idx);
            }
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

    pub(crate) fn apply_return_disposition_on_state(
        state: &mut OpsSiteState,
        order_id: &str,
        return_id: &str,
        return_items: &[crate::domain::types::OrderLineInput],
        chosen_disp: crate::domain::types::ReturnDisposition,
        actor_user_id: &str,
    ) {
        let Some(ord) = state
            .orders
            .iter()
            .find(|o| o.order_id == order_id)
            .cloned()
        else {
            return;
        };
        let was_fulfilled = matches!(
            ord.fulfillment_status,
            FulfillmentStatus::PartiallyFulfilled | FulfillmentStatus::Fulfilled
        );
        let item_qtys: Vec<(String, Option<String>, i64)> = if !return_items.is_empty() {
            return_items
                .iter()
                .map(|ri| (ri.product_id.clone(), ri.variant_id.clone(), ri.quantity))
                .collect()
        } else {
            ord.items
                .iter()
                .map(|li| (li.product_id.clone(), li.variant_id.clone(), li.quantity))
                .collect()
        };
        let has_shipments = state.shipments.iter().any(|s| s.order_id == order_id);
        for (pid, vid, qty) in item_qtys {
            let mut unshipped_released = 0i64;
            let mut to_rel = qty;
            for res in &mut state.reservations {
                if to_rel <= 0 {
                    break;
                }
                if res.order_id == order_id && res.product_id == pid && res.active {
                    let rel = res.quantity.min(to_rel);
                    res.quantity -= rel;
                    to_rel -= rel;
                    unshipped_released += rel;
                    if res.quantity == 0 {
                        res.active = false;
                    }
                    if let Some(lvl) = state
                        .inventory
                        .iter_mut()
                        .find(|l| l.product_id == pid && l.warehouse_id == res.warehouse_id)
                    {
                        lvl.reserved = lvl.reserved.saturating_sub(rel);
                        lvl.updated_at = Utc::now();
                    }
                }
            }
            let shipped_for_item: i64 = if has_shipments {
                state
                    .shipments
                    .iter()
                    .filter(|s| s.order_id == order_id)
                    .flat_map(|s| &s.shipped_items)
                    .filter(|li| {
                        li.product_id == pid
                            && vid
                                .as_deref()
                                .is_none_or(|v| li.variant_id.as_deref() == Some(v))
                    })
                    .map(|li| li.quantity)
                    .sum()
            } else if was_fulfilled {
                ord.items
                    .iter()
                    .filter(|li| {
                        li.product_id == pid
                            && vid
                                .as_deref()
                                .is_none_or(|v| li.variant_id.as_deref() == Some(v))
                    })
                    .map(|li| li.quantity)
                    .sum()
            } else {
                0
            };
            let prior_physically_returned: i64 = if vid.is_some() {
                state
                    .returns
                    .iter()
                    .filter(|r| {
                        r.order_id == order_id
                            && r.return_id != return_id
                            && r.status != crate::domain::types::ReturnStatus::Rejected
                            && state.movements.iter().any(|m| {
                                m.product_id == pid
                                    && m.reference_id.as_deref() == Some(r.return_id.as_str())
                                    && matches!(
                                        m.kind,
                                        MovementKind::ReturnRestock
                                            | MovementKind::ReturnWriteOff
                                            | MovementKind::ReturnQuarantine
                                    )
                            })
                    })
                    .flat_map(|r| r.items.iter())
                    .filter(|ri| ri.product_id == pid && ri.variant_id == vid)
                    .map(|ri| ri.quantity)
                    .sum()
            } else {
                state
                    .movements
                    .iter()
                    .filter(|m| {
                        m.product_id == pid
                            && m.reference_id.as_deref() != Some(return_id)
                            && matches!(
                                m.kind,
                                MovementKind::ReturnRestock
                                    | MovementKind::ReturnWriteOff
                                    | MovementKind::ReturnQuarantine
                            )
                            && state.returns.iter().any(|r| {
                                r.order_id == order_id
                                    && r.return_id.as_str()
                                        == m.reference_id.as_deref().unwrap_or("")
                                    && r.status != crate::domain::types::ReturnStatus::Rejected
                            })
                    })
                    .map(|m| m.delta)
                    .sum()
            };
            let net_shipped = shipped_for_item.saturating_sub(prior_physically_returned);
            let physically_returned = if was_fulfilled {
                qty.saturating_sub(unshipped_released).min(net_shipped)
            } else {
                0
            };
            if physically_returned > 0 {
                if let Some(lvl) = state
                    .inventory
                    .iter_mut()
                    .find(|l| l.product_id == pid && l.warehouse_id == ord.warehouse_id)
                {
                    lvl.committed = lvl.committed.saturating_sub(physically_returned);
                    lvl.on_hand = lvl.on_hand.saturating_add(physically_returned);
                    match chosen_disp {
                        crate::domain::types::ReturnDisposition::Restock => {}
                        crate::domain::types::ReturnDisposition::WriteOffDamaged => {
                            lvl.damaged = lvl.damaged.saturating_add(physically_returned);
                        }
                        crate::domain::types::ReturnDisposition::Quarantine => {
                            lvl.quarantined = lvl.quarantined.saturating_add(physically_returned);
                        }
                    }
                    lvl.updated_at = Utc::now();
                }
                let (kind, desc) = match chosen_disp {
                    crate::domain::types::ReturnDisposition::Restock => {
                        (MovementKind::ReturnRestock, "Return restock")
                    }
                    crate::domain::types::ReturnDisposition::WriteOffDamaged => {
                        (MovementKind::ReturnWriteOff, "Return write-off (damaged)")
                    }
                    crate::domain::types::ReturnDisposition::Quarantine => {
                        (MovementKind::ReturnQuarantine, "Return quarantined")
                    }
                };
                Self::push_movement(
                    state,
                    &pid,
                    &ord.warehouse_id,
                    kind,
                    physically_returned,
                    Some(return_id.to_string()),
                    format!("{desc} {return_id}"),
                    actor_user_id,
                );
            }
            Self::prune_closed_reservations(state);
            Self::sync_search_projection_for_product(state, &pid);
        }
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
        let mut state = self.load_for_write(slug, "")?;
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
        let aid = state.app_id.clone();
        self.save_state(slug, state)?;
        drop((_dist, _guard));
        self.after_order_mutation_hooks(slug, &aid, order_id, None, "");
        Ok(refund)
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
