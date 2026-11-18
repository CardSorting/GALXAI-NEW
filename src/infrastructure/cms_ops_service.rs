// [LAYER: INFRASTRUCTURE]
//! Support Tickets, Returns, and Tasks/Approvals handlers for `CmsOpsStore`.

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::domain::types::{
    allocate_partial_return_refund_cents, authorize_staff, calculate_promo_discount_cents,
    validate_display_name, AccountKind, AddTicketMessageRequest, AuditOutcome, CmsPermission,
    CmsPromotion, CmsReturnRequest, CmsTaskApproval, CmsTicket, CreatePromotionRequest,
    CreateReturnRequest, CreateTaskRequest, CreateTicketRequest, FabricError, OrderStatus,
    ProcessReturnRequest, ResolveTaskRequest, ReturnDisposition, ReturnStatus, TaskStatus,
    TicketMessage, TicketPriority, TicketStatus, UpdateTicketRequest, ValidatePromoRequest,
    ValidatePromoResponse,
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
        let mut state = self.load_for_write(slug, "")?;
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
        let mut state = self.load_for_write(slug, "")?;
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
        let mut state = self.load_for_write(slug, "")?;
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
        let mut state = self.load_for_write(slug, "")?;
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
        let mut clean_items: Vec<crate::domain::types::OrderLineInput> = Vec::new();
        if !req.items.is_empty() {
            let mut merged_reqs: std::collections::BTreeMap<(String, Option<String>), i64> =
                std::collections::BTreeMap::new();
            for ri in &req.items {
                if ri.quantity <= 0 {
                    return Err(FabricError::BadRequest(
                        "return item quantity must be positive".to_string(),
                    ));
                }
                let matching_lines: Vec<_> = ord
                    .items
                    .iter()
                    .filter(|li| {
                        li.product_id == ri.product_id
                            && (ri.variant_id.is_none() || li.variant_id == ri.variant_id)
                    })
                    .collect();
                if matching_lines.is_empty() {
                    return Err(FabricError::BadRequest(format!(
                        "product '{}' (variant {:?}) not in order",
                        ri.product_id, ri.variant_id
                    )));
                }
                if ri.variant_id.is_none() && matching_lines.len() > 1 {
                    return Err(FabricError::BadRequest(format!(
                        "variant_id is required when returning multi-variant product '{}'",
                        ri.product_id
                    )));
                }
                let resolved_vid = ri
                    .variant_id
                    .clone()
                    .or_else(|| matching_lines.first().and_then(|l| l.variant_id.clone()));
                let entry = merged_reqs
                    .entry((ri.product_id.clone(), resolved_vid))
                    .or_insert(0);
                *entry = entry.saturating_add(ri.quantity);
            }
            let mut prior_sku_qtys: std::collections::BTreeMap<(String, Option<String>), i64> =
                std::collections::BTreeMap::new();
            for existing in state
                .returns
                .iter()
                .filter(|r| r.order_id == ord.order_id && r.status != ReturnStatus::Rejected)
            {
                if existing.items.is_empty() {
                    for li in &ord.items {
                        *prior_sku_qtys
                            .entry((li.product_id.clone(), li.variant_id.clone()))
                            .or_insert(0) += li.quantity;
                    }
                } else {
                    for item in &existing.items {
                        *prior_sku_qtys
                            .entry((item.product_id.clone(), item.variant_id.clone()))
                            .or_insert(0) += item.quantity;
                    }
                }
            }
            for ((pid, vid), qty) in merged_reqs {
                let ordered: i64 = ord
                    .items
                    .iter()
                    .filter(|li| li.product_id == pid && (vid.is_none() || li.variant_id == vid))
                    .map(|li| li.quantity)
                    .sum();
                let next_total = prior_sku_qtys
                    .get(&(pid.clone(), vid.clone()))
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(qty);
                if next_total > ordered {
                    return Err(FabricError::Conflict(format!(
                        "cumulative return quantity for '{pid}' exceeds ordered quantity ({ordered})"
                    )));
                }
                clean_items.push(crate::domain::types::OrderLineInput {
                    product_id: pid,
                    variant_id: vid,
                    quantity: qty,
                    selections: Default::default(),
                });
            }
        } else if state
            .returns
            .iter()
            .any(|r| r.order_id == ord.order_id && r.status != ReturnStatus::Rejected)
        {
            return Err(FabricError::Conflict(
                "order already has a non-rejected return request".to_string(),
            ));
        }
        let mut computed_refund = if !clean_items.is_empty() {
            allocate_partial_return_refund_cents(&ord, &clean_items)?
        } else {
            req.refund_amount_cents
        };
        if !clean_items.is_empty()
            && computed_refund > remaining_eligible
            && (computed_refund - remaining_eligible) <= 2
        {
            computed_refund = remaining_eligible;
        }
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
            items: clean_items,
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
        let mut state = self.load_for_write(slug, "")?;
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
        let current_status = state.returns[idx].status;
        if matches!(
            current_status,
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
        let valid_transition = matches!(
            (current_status, target_status),
            (
                ReturnStatus::Requested,
                ReturnStatus::Requested
                    | ReturnStatus::Approved
                    | ReturnStatus::Received
                    | ReturnStatus::Refunded
                    | ReturnStatus::Rejected
            ) | (
                ReturnStatus::Approved,
                ReturnStatus::Approved
                    | ReturnStatus::Received
                    | ReturnStatus::Refunded
                    | ReturnStatus::Rejected
            ) | (
                ReturnStatus::Received,
                ReturnStatus::Received | ReturnStatus::Refunded | ReturnStatus::Rejected
            )
        );
        if !valid_transition {
            return Err(FabricError::Conflict(format!(
                "cannot transition return from {current_status:?} to {target_status:?}"
            )));
        }

        let order_id = state.returns[idx].order_id.clone();
        let amount = state.returns[idx].refund_amount_cents;
        let reason = state.returns[idx].reason.clone();
        let return_items = state.returns[idx].items.clone();
        let apply_disposition = state.returns[idx].disposition.is_none()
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
        ) && state.returns[idx].disposition.is_none()
        {
            state.returns[idx].disposition = Some(chosen_disp);
        }

        if apply_disposition {
            Self::apply_return_disposition_on_state(
                &mut state,
                &order_id,
                return_id,
                &return_items,
                chosen_disp,
                &actor.user_id,
            );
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
            Some(format!("status={target_status:?}")),
        );
        let aid = state.app_id.clone();
        self.save_state(slug, state)?;
        drop((_dist, _guard));
        self.after_order_mutation_hooks(slug, &aid, &order_id, None, "");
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
        let mut state = self.load_for_write(slug, "")?;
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
        let mut state = self.load_for_write(slug, "")?;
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
        let mut state = self.load_for_write(slug, "")?;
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
        if req.usage_limit == Some(0) || req.max_discount_cents.is_some_and(|c| c <= 0) {
            return Err(FabricError::BadRequest(
                "promotion usage_limit and max_discount_cents must be positive when specified"
                    .to_string(),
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
