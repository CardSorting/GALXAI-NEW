// [LAYER: INFRASTRUCTURE]
//! Settlement, Inventory Transfers, Reservation Expiry, Payment Capture/Webhook Reconciliation,
//! Carrier Tracking Events, and Exception Resolution for `CmsOpsStore`.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    apply_carrier_tracking_event, AuditOutcome, CmsOrder, CmsPayment, CmsPermission, CmsShipment,
    CmsShipmentEvent, ExceptionStatus, FabricError, InventoryLevel, MovementKind,
    OperationalException, OrderStatus, PaymentStatus, PaymentWebhookRequest,
    RecordShipmentEventRequest, ResolveExceptionRequest, StockReservation,
    TransferInventoryRequest,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

const MAX_PROCESSED_EVENTS: usize = 5000;

impl CmsOpsStore {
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
        if let Some(ord) = state
            .orders
            .iter()
            .find(|o| o.order_id == order_id)
            .cloned()
        {
            if matches!(ord.status, OrderStatus::Cancelled | OrderStatus::Refunded) {
                return Err(FabricError::Conflict(format!(
                    "order in status {:?} cannot be captured",
                    ord.status
                )));
            }
            // If reservation expired while pending, verify & re-reserve live stock before capturing.
            let had_expired = state
                .reservations
                .iter()
                .any(|r| r.order_id == order_id && !r.active);
            let has_active = state
                .reservations
                .iter()
                .any(|r| r.order_id == order_id && r.active);
            if had_expired && !has_active && ord.status == OrderStatus::Pending {
                for line in &ord.items {
                    let avail = state
                        .inventory
                        .iter()
                        .find(|l| {
                            l.product_id == line.product_id && l.warehouse_id == ord.warehouse_id
                        })
                        .map(InventoryLevel::available)
                        .unwrap_or(0);
                    if avail < line.quantity {
                        return Err(FabricError::Conflict(format!(
                            "reservation expired for '{}' and insufficient stock ({avail} < {}) remains to capture",
                            line.sku, line.quantity
                        )));
                    }
                }
                for line in &ord.items {
                    if let Some(lvl) = state.inventory.iter_mut().find(|l| {
                        l.product_id == line.product_id && l.warehouse_id == ord.warehouse_id
                    }) {
                        lvl.reserved = lvl.reserved.saturating_add(line.quantity);
                        lvl.updated_at = Utc::now();
                    }
                    state.reservations.push(StockReservation {
                        reservation_id: format!("res_{}", Uuid::new_v4().simple()),
                        order_id: order_id.to_string(),
                        product_id: line.product_id.clone(),
                        warehouse_id: ord.warehouse_id.clone(),
                        quantity: line.quantity,
                        active: true,
                        expires_at: None,
                        created_at: Utc::now(),
                    });
                }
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
            let had_expired = state
                .reservations
                .iter()
                .any(|r| r.order_id == req.order_id && !r.active);
            let has_active = state
                .reservations
                .iter()
                .any(|r| r.order_id == req.order_id && r.active);
            let mut can_re_reserve = true;
            if had_expired && !has_active && ord_status == OrderStatus::Pending {
                let ord_items = state.orders[o_idx].items.clone();
                let wh_id = state.orders[o_idx].warehouse_id.clone();
                let mut per_product_qty: std::collections::BTreeMap<String, i64> =
                    std::collections::BTreeMap::new();
                for line in &ord_items {
                    *per_product_qty.entry(line.product_id.clone()).or_insert(0) += line.quantity;
                }
                can_re_reserve = per_product_qty.iter().all(|(pid, needed)| {
                    state
                        .inventory
                        .iter()
                        .find(|l| l.product_id == *pid && l.warehouse_id == wh_id)
                        .map(InventoryLevel::available)
                        .unwrap_or(0)
                        >= *needed
                });
                if can_re_reserve {
                    for line in &ord_items {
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
                            order_id: req.order_id.clone(),
                            product_id: line.product_id.clone(),
                            warehouse_id: wh_id.clone(),
                            quantity: line.quantity,
                            active: true,
                            expires_at: None,
                            created_at: now,
                        });
                    }
                }
            }
            if !can_re_reserve {
                state.exceptions.insert(
                    0,
                    OperationalException {
                        exception_id: format!("exc_{}", Uuid::new_v4().simple()),
                        entity_type: "order".to_string(),
                        entity_id: req.order_id.clone(),
                        category: "expired_reservation_oversold".to_string(),
                        severity: "high".to_string(),
                        detected_at: now,
                        attempt_history: vec![clean_ev.clone()],
                        owner_user_id: None,
                        required_action: "Refund captured late webhook or replenish inventory"
                            .to_string(),
                        dependencies: vec![req.order_id.clone()],
                        status: ExceptionStatus::Open,
                        evidence: vec![
                            "Payment succeeded after reservation expired with insufficient stock"
                                .to_string(),
                        ],
                        resolution_note: None,
                        updated_at: now,
                    },
                );
            } else {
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
            }
        } else {
            state.orders[o_idx].payment_status = PaymentStatus::Failed;
            if state.orders[o_idx].status == OrderStatus::Pending {
                state.orders[o_idx].status = OrderStatus::Cancelled;
                Self::release_order_reservations(&mut state, &req.order_id, "webhook", now);
                Self::release_order_promo(&mut state, o_idx);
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
