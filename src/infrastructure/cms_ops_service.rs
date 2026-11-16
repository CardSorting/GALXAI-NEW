// [LAYER: INFRASTRUCTURE]
//! Support Tickets, Returns, and Tasks/Approvals handlers for `CmsOpsStore`.

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::domain::types::{
    allocate_partial_return_refund_cents, authorize_staff, calculate_promo_discount_cents,
    validate_display_name, AccountKind, AddTicketMessageRequest, AuditOutcome, CmsPermission,
    CmsPromotion, CmsReturnRequest, CmsTaskApproval, CmsTicket, CreatePromotionRequest,
    CreateReturnRequest, CreateTaskRequest, CreateTicketRequest, FabricError, MovementKind,
    OrderStatus, ProcessReturnRequest, ResolveTaskRequest, ReturnDisposition, ReturnStatus,
    TaskStatus, TicketMessage, TicketPriority, TicketStatus, UpdateTicketRequest,
    ValidatePromoRequest, ValidatePromoResponse,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

const MAX_TICKET_MESSAGES: usize = 200;

impl CmsOpsStore {
    pub(crate) fn create_ticket_impl(
        &self,
        slug: &str,
        token: &str,
        req: CreateTicketRequest,
    ) -> Result<CmsTicket, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let actor = Self::resolve_session_user(&state, token)?;
        let customer_id = if actor.account_kind == AccountKind::Customer {
            actor
                .customer_id
                .clone()
                .ok_or_else(|| FabricError::BadRequest("customer account not linked".to_string()))?
        } else {
            authorize_staff(&actor, CmsPermission::TicketsWrite)?;
            req.customer_id
                .clone()
                .ok_or_else(|| FabricError::BadRequest("customer_id is required".to_string()))?
        };
        if let Some(ref oid) = req.order_id {
            let ord = state
                .orders
                .iter()
                .find(|o| o.order_id == *oid)
                .ok_or_else(|| FabricError::NotFound("linked order not found".to_string()))?;
            if actor.account_kind == AccountKind::Customer && ord.customer_id != customer_id {
                return Err(FabricError::Forbidden(
                    "cannot reference another customer's order".to_string(),
                ));
            }
        }
        let subject = validate_display_name(&req.subject)?;
        let body = Self::bounded_text(&req.body, "ticket body", 4000)?;
        let now = Utc::now();
        let priority = req.priority.unwrap_or(TicketPriority::Normal);
        let sla_hours = match priority {
            TicketPriority::Urgent => 2,
            TicketPriority::High => 8,
            TicketPriority::Normal => 24,
            TicketPriority::Low => 72,
        };
        let ticket = CmsTicket {
            ticket_id: format!("tkt_{}", Uuid::new_v4().simple()),
            customer_id,
            order_id: req.order_id,
            shipment_id: req.shipment_id,
            product_id: req.product_id,
            subject,
            priority,
            status: TicketStatus::Open,
            assignee_user_id: None,
            sla_due_at: now + Duration::hours(sla_hours),
            messages: vec![TicketMessage {
                message_id: format!("msg_{}", Uuid::new_v4().simple()),
                author_user_id: actor.user_id.clone(),
                author_name: actor.display_name.clone(),
                author_role: actor.role,
                is_internal: false,
                body,
                created_at: now,
            }],
            created_at: now,
            updated_at: now,
        };
        state.tickets.insert(0, ticket.clone());
        Self::push_activity(
            &mut state,
            "ticket",
            &ticket.ticket_id,
            format!(
                "Support ticket {} opened: {}",
                ticket.ticket_id, ticket.subject
            ),
            Some(&actor.user_id),
        );
        Self::push_audit(
            &mut state,
            Some(&actor),
            "tickets.create",
            "ticket",
            Some(&ticket.ticket_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(ticket)
    }

    pub(crate) fn add_ticket_message_impl(
        &self,
        slug: &str,
        token: &str,
        ticket_id: &str,
        req: AddTicketMessageRequest,
    ) -> Result<CmsTicket, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let actor = Self::resolve_session_user(&state, token)?;
        let Some(idx) = state.tickets.iter().position(|t| t.ticket_id == ticket_id) else {
            return Err(FabricError::NotFound("ticket not found".to_string()));
        };
        if actor.account_kind == AccountKind::Customer {
            if state.tickets[idx].customer_id != actor.customer_id.as_deref().unwrap_or("") {
                return Err(FabricError::Forbidden(
                    "cannot reply to another customer's ticket".to_string(),
                ));
            }
            if req.is_internal {
                return Err(FabricError::Forbidden(
                    "customers cannot create internal staff notes".to_string(),
                ));
            }
        } else {
            authorize_staff(&actor, CmsPermission::TicketsWrite)?;
        }
        if state.tickets[idx].messages.len() >= MAX_TICKET_MESSAGES {
            return Err(FabricError::Conflict(
                "ticket message cap reached; please open a follow-up ticket".to_string(),
            ));
        }
        let body = Self::bounded_text(&req.body, "message body", 4000)?;
        let now = Utc::now();
        state.tickets[idx].messages.push(TicketMessage {
            message_id: format!("msg_{}", Uuid::new_v4().simple()),
            author_user_id: actor.user_id.clone(),
            author_name: actor.display_name.clone(),
            author_role: actor.role,
            is_internal: req.is_internal,
            body,
            created_at: now,
        });
        state.tickets[idx].updated_at = now;
        let result = if actor.account_kind == AccountKind::Customer {
            state.tickets[idx].customer_visible_clone()
        } else {
            state.tickets[idx].clone()
        };
        self.save_state(slug, state)?;
        Ok(result)
    }

    pub(crate) fn update_ticket_impl(
        &self,
        slug: &str,
        token: &str,
        ticket_id: &str,
        req: UpdateTicketRequest,
    ) -> Result<CmsTicket, FabricError> {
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
            "tickets.update",
            "ticket",
            Some(ticket_id),
            CmsPermission::TicketsWrite,
        )?;
        let Some(idx) = state.tickets.iter().position(|t| t.ticket_id == ticket_id) else {
            return Err(FabricError::NotFound("ticket not found".to_string()));
        };
        if let Some(assignee) = req.assignee_user_id {
            authorize_staff(&actor, CmsPermission::TicketsAssign)?;
            let trimmed = assignee.trim().to_string();
            if !trimmed.is_empty()
                && !state
                    .users
                    .iter()
                    .any(|u| u.user_id == trimmed && u.role.is_staff())
            {
                return Err(FabricError::BadRequest(
                    "ticket assignee must be a valid staff user".to_string(),
                ));
            }
            state.tickets[idx].assignee_user_id = Some(trimmed).filter(|s| !s.is_empty());
        }
        if let Some(status) = req.status {
            state.tickets[idx].status = status;
        }
        if let Some(priority) = req.priority {
            state.tickets[idx].priority = priority;
        }
        state.tickets[idx].updated_at = Utc::now();
        let updated = state.tickets[idx].clone();
        Self::push_audit(
            &mut state,
            Some(&actor),
            "tickets.update",
            "ticket",
            Some(ticket_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(updated)
    }

    pub(crate) fn create_return_impl(
        &self,
        slug: &str,
        token: &str,
        req: CreateReturnRequest,
    ) -> Result<CmsReturnRequest, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let actor = Self::resolve_session_user(&state, token)?;
        let reason = Self::bounded_text(&req.reason, "return reason", 1000)?;
        let ord = state
            .orders
            .iter()
            .find(|o| o.order_id == req.order_id)
            .ok_or_else(|| FabricError::NotFound("order not found".to_string()))?
            .clone();
        if actor.account_kind == AccountKind::Customer {
            if actor.customer_id.as_deref() != Some(&ord.customer_id) {
                return Err(FabricError::Forbidden(
                    "cannot request return for another customer's order".to_string(),
                ));
            }
        } else {
            authorize_staff(&actor, CmsPermission::ReturnsApprove)
                .or_else(|_| authorize_staff(&actor, CmsPermission::OrdersWrite))?;
        }
        if matches!(ord.status, OrderStatus::Cancelled | OrderStatus::Refunded) {
            return Err(FabricError::Conflict(
                "cannot request return on an already cancelled or refunded order".to_string(),
            ));
        }
        if !matches!(
            ord.payment_status,
            crate::domain::types::PaymentStatus::Captured
                | crate::domain::types::PaymentStatus::PartiallyRefunded
        ) {
            return Err(FabricError::Conflict(
                "cannot request return for an order without captured payment".to_string(),
            ));
        }
        let already_refunded = state
            .refunds
            .iter()
            .filter(|r| r.order_id == ord.order_id)
            .try_fold(0i64, |acc, r| acc.checked_add(r.amount_cents))
            .ok_or_else(|| FabricError::Internal("refund sum overflow".to_string()))?;
        let open_return_claims = state
            .returns
            .iter()
            .filter(|r| {
                r.order_id == ord.order_id
                    && matches!(
                        r.status,
                        ReturnStatus::Requested | ReturnStatus::Approved | ReturnStatus::Received
                    )
            })
            .try_fold(0i64, |acc, r| acc.checked_add(r.refund_amount_cents))
            .ok_or_else(|| FabricError::Internal("return claims overflow".to_string()))?;
        let remaining_eligible = ord
            .total_cents
            .saturating_sub(already_refunded)
            .saturating_sub(open_return_claims);
        if !req.items.is_empty() {
            let mut prior_sku_qtys: std::collections::BTreeMap<(String, Option<String>), i64> =
                std::collections::BTreeMap::new();
            for existing in state
                .returns
                .iter()
                .filter(|r| r.order_id == ord.order_id && r.status != ReturnStatus::Rejected)
            {
                for item in &existing.items {
                    *prior_sku_qtys
                        .entry((item.product_id.clone(), item.variant_id.clone()))
                        .or_insert(0) += item.quantity;
                }
            }
            for ri in &req.items {
                if ri.quantity <= 0 {
                    return Err(FabricError::BadRequest(
                        "return item quantity must be positive".to_string(),
                    ));
                }
                let ordered: i64 = ord
                    .items
                    .iter()
                    .filter(|li| {
                        li.product_id == ri.product_id
                            && (ri.variant_id.is_none() || li.variant_id == ri.variant_id)
                    })
                    .map(|li| li.quantity)
                    .sum();
                let key = (ri.product_id.clone(), ri.variant_id.clone());
                let next_total = prior_sku_qtys
                    .get(&key)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(ri.quantity);
                if next_total > ordered {
                    return Err(FabricError::Conflict(format!(
                        "cumulative return quantity for '{}' exceeds ordered quantity ({ordered})",
                        ri.product_id
                    )));
                }
                prior_sku_qtys.insert(key, next_total);
            }
        } else if state.returns.iter().any(|r| {
            r.order_id == ord.order_id && r.status != ReturnStatus::Rejected && r.items.is_empty()
        }) {
            return Err(FabricError::Conflict(
                "order already has a non-rejected full-order return request".to_string(),
            ));
        }
        let computed_refund = if !req.items.is_empty() {
            allocate_partial_return_refund_cents(&ord, &req.items)?
        } else {
            req.refund_amount_cents
        };
        if computed_refund <= 0 || computed_refund > remaining_eligible {
            return Err(FabricError::Conflict(format!(
                "requested return ({computed_refund}) exceeds remaining refundable balance ({remaining_eligible})"
            )));
        }
        let now = Utc::now();
        let ret = CmsReturnRequest {
            return_id: format!("ret_{}", Uuid::new_v4().simple()),
            order_id: ord.order_id,
            customer_id: ord.customer_id,
            reason,
            refund_amount_cents: computed_refund,
            restock: req.restock,
            items: req.items,
            disposition: None,
            status: ReturnStatus::Requested,
            created_at: now,
            updated_at: now,
        };
        state.returns.insert(0, ret.clone());
        Self::push_activity(
            &mut state,
            "return",
            &ret.return_id,
            format!(
                "Return {} requested for order {}",
                ret.return_id, ret.order_id
            ),
            Some(&actor.user_id),
        );
        self.save_state(slug, state)?;
        Ok(ret)
    }

    pub(crate) fn process_return_impl(
        &self,
        slug: &str,
        token: &str,
        return_id: &str,
        req: ProcessReturnRequest,
    ) -> Result<CmsReturnRequest, FabricError> {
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
            "returns.process",
            "return",
            Some(return_id),
            CmsPermission::ReturnsApprove,
        )?;
        if req.approve_refund {
            authorize_staff(&actor, CmsPermission::PaymentsRefund)?;
        }
        if req.status == ReturnStatus::Rejected && req.approve_refund {
            return Err(FabricError::BadRequest(
                "cannot set approve_refund=true when rejecting a return".to_string(),
            ));
        }
        let Some(idx) = state.returns.iter().position(|r| r.return_id == return_id) else {
            return Err(FabricError::NotFound(
                "return request not found".to_string(),
            ));
        };
        if matches!(
            state.returns[idx].status,
            ReturnStatus::Rejected | ReturnStatus::Refunded
        ) {
            return Err(FabricError::Conflict(
                "return request is already in a terminal state".to_string(),
            ));
        }
        let target_status = if req.approve_refund {
            ReturnStatus::Refunded
        } else {
            req.status
        };

        let order_id = state.returns[idx].order_id.clone();
        let amount = state.returns[idx].refund_amount_cents;
        let reason = state.returns[idx].reason.clone();
        let return_items = state.returns[idx].items.clone();
        let apply_disposition = state.returns[idx].status != ReturnStatus::Received
            && matches!(
                target_status,
                ReturnStatus::Received | ReturnStatus::Refunded
            );
        let chosen_disp = req.disposition.unwrap_or(if state.returns[idx].restock {
            ReturnDisposition::Restock
        } else {
            ReturnDisposition::WriteOffDamaged
        });
        if matches!(
            target_status,
            ReturnStatus::Received | ReturnStatus::Refunded
        ) {
            state.returns[idx].disposition = Some(chosen_disp);
        }

        if apply_disposition {
            if let Some(ord) = state
                .orders
                .iter()
                .find(|o| o.order_id == order_id)
                .cloned()
            {
                let item_qtys: Vec<(String, i64)> = if !return_items.is_empty() {
                    return_items
                        .iter()
                        .map(|ri| (ri.product_id.clone(), ri.quantity))
                        .collect()
                } else {
                    ord.items
                        .iter()
                        .map(|li| (li.product_id.clone(), li.quantity))
                        .collect()
                };
                for (pid, qty) in item_qtys {
                    if let Some(lvl) = state
                        .inventory
                        .iter_mut()
                        .find(|l| l.product_id == pid && l.warehouse_id == ord.warehouse_id)
                    {
                        match chosen_disp {
                            ReturnDisposition::Restock => {
                                lvl.on_hand = lvl.on_hand.saturating_add(qty);
                            }
                            ReturnDisposition::WriteOffDamaged => {
                                lvl.damaged = lvl.damaged.saturating_add(qty);
                            }
                            ReturnDisposition::Quarantine => {
                                lvl.quarantined = lvl.quarantined.saturating_add(qty);
                            }
                        }
                        lvl.updated_at = Utc::now();
                    }
                    let (kind, desc) = match chosen_disp {
                        ReturnDisposition::Restock => {
                            (MovementKind::ReturnRestock, "Return restock")
                        }
                        ReturnDisposition::WriteOffDamaged => {
                            (MovementKind::ReturnWriteOff, "Return write-off (damaged)")
                        }
                        ReturnDisposition::Quarantine => {
                            (MovementKind::ReturnQuarantine, "Return quarantined")
                        }
                    };
                    Self::push_movement(
                        &mut state,
                        &pid,
                        &ord.warehouse_id,
                        kind,
                        qty,
                        Some(return_id.to_string()),
                        format!("{desc} {return_id}"),
                        &actor.user_id,
                    );
                }
            }
        }
        if target_status == ReturnStatus::Refunded {
            Self::execute_refund_inner(
                &mut state,
                &order_id,
                amount,
                format!("Return {return_id}: {reason}"),
                &actor.user_id,
            )?;
        }
        state.returns[idx].status = target_status;
        state.returns[idx].updated_at = Utc::now();
        let updated = state.returns[idx].clone();
        Self::push_audit(
            &mut state,
            Some(&actor),
            "returns.process",
            "return",
            Some(return_id),
            AuditOutcome::Allowed,
            Some(format!("status={:?}", target_status)),
        );
        self.save_state(slug, state)?;
        Ok(updated)
    }

    pub(crate) fn create_task_impl(
        &self,
        slug: &str,
        token: &str,
        req: CreateTaskRequest,
    ) -> Result<CmsTaskApproval, FabricError> {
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
            "tasks.create",
            "task",
            None,
            CmsPermission::TasksWrite,
        )?;
        let title = validate_display_name(&req.title)?;
        let kind = Self::bounded_text(&req.kind, "task kind", 64)?;
        let target_type = Self::bounded_text(&req.target_type, "target_type", 64)?;
        let target_id = Self::bounded_text(&req.target_id, "target_id", 128)?;
        let now = Utc::now();
        let task = CmsTaskApproval {
            task_id: format!("tsk_{}", Uuid::new_v4().simple()),
            kind,
            title,
            target_type,
            target_id,
            assigned_to_user_id: req.assigned_to_user_id,
            status: TaskStatus::Open,
            resolution_note: None,
            created_at: now,
            updated_at: now,
        };
        state.tasks.insert(0, task.clone());
        Self::push_audit(
            &mut state,
            Some(&actor),
            "tasks.create",
            "task",
            Some(&task.task_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(task)
    }

    pub(crate) fn resolve_task_impl(
        &self,
        slug: &str,
        token: &str,
        task_id: &str,
        req: ResolveTaskRequest,
    ) -> Result<CmsTaskApproval, FabricError> {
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
            "tasks.resolve",
            "task",
            Some(task_id),
            CmsPermission::TasksWrite,
        )?;
        let Some(idx) = state.tasks.iter().position(|t| t.task_id == task_id) else {
            return Err(FabricError::NotFound("task not found".to_string()));
        };
        if state.tasks[idx].status != TaskStatus::Open {
            return Err(FabricError::Conflict(
                "task is already resolved".to_string(),
            ));
        }
        state.tasks[idx].status = req.status;
        state.tasks[idx].resolution_note = req
            .resolution_note
            .map(|n| n.trim().chars().take(1000).collect::<String>())
            .filter(|n| !n.is_empty());
        state.tasks[idx].updated_at = Utc::now();
        let updated = state.tasks[idx].clone();
        Self::push_audit(
            &mut state,
            Some(&actor),
            "tasks.resolve",
            "task",
            Some(task_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(updated)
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
