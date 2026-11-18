// [LAYER: INFRASTRUCTURE]
//! Cart Rehydration (`localStorage` -> Authoritative Server `ResolvedOffer` Sync),
//! Cloudflare D1 Edge Order Tracking Cache Mirroring, and Cloudflare Email Service
//! Outbound / Inbound Email Operations for `CmsOpsStore`.

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::domain::types::{
    authorize_staff, extract_order_id_from_text, normalize_email, render_order_email_content,
    AccountKind, AddCartItemRequest, CartSyncRequest, CmsCart, CmsEmailRecord, CmsPermission,
    CmsTicket, FabricError, InboundOrderEmailRequest, OpsSiteState, TicketMessage, TicketPriority,
    TicketStatus,
};
use crate::infrastructure::cloudflare_email::OutboundEmailMessage;
use crate::infrastructure::cms_ops::CmsOpsStore;

const MAX_EMAIL_RECORDS: usize = 500;
const TRACKING_LINK_COOLDOWN_SECS: i64 = 60;

pub(crate) fn verified_customer_email(state: &OpsSiteState, customer_id: &str) -> Option<String> {
    state
        .customers
        .iter()
        .find(|c| c.customer_id == customer_id)
        .map(|c| c.email.trim().to_ascii_lowercase())
        .filter(|e| !e.is_empty() && !e.ends_with("@guest.local") && !e.ends_with("@galxai.local"))
}

pub(crate) fn site_display_info<'a>(
    state: &'a OpsSiteState,
    fallback_slug: &'a str,
) -> (&'a str, &'a str) {
    let pub_slug = state
        .public_slug
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let st = state.slug.trim();
            if st.is_empty() {
                None
            } else {
                Some(st)
            }
        })
        .unwrap_or(fallback_slug);
    let title = state
        .site_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(pub_slug);
    (pub_slug, title)
}

fn resolve_base_url(provided: &str, state_published_url: Option<&str>) -> String {
    let trimmed = provided.trim().trim_end_matches('/');
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    if let Some(pub_url) = state_published_url
        .map(str::trim)
        .map(|u| u.trim_end_matches('/'))
        .filter(|u| {
            (u.starts_with("https://") || u.starts_with("http://"))
                && !u.chars().any(|c| c.is_control() || c.is_whitespace())
        })
    {
        return pub_url.to_string();
    }
    std::env::var("GALXAI_PUBLIC_BASE_URL")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default()
}

fn is_automated_or_self_inbound(
    from_email: &str,
    subject: &str,
    display_slug: &str,
    configured_from: Option<&str>,
) -> bool {
    let local = from_email.split('@').next().unwrap_or("");
    if matches!(
        local,
        "noreply"
            | "no-reply"
            | "mailer-daemon"
            | "postmaster"
            | "bounce"
            | "bounces"
            | "do-not-reply"
    ) || from_email == format!("orders@{display_slug}.galx.ai").to_ascii_lowercase()
        || configured_from.is_some_and(|cf| cf.trim().eq_ignore_ascii_case(from_email))
    {
        return true;
    }
    let subj = subject.trim().to_ascii_lowercase();
    subj.starts_with("auto:")
        || subj.starts_with("automatic reply")
        || subj.starts_with("out of office")
        || subj.starts_with("undelivered")
        || subj.starts_with("delivery status notification")
}

impl CmsOpsStore {
    pub(crate) fn sync_cart_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: CartSyncRequest,
    ) -> Result<CmsCart, FabricError> {
        if req.items.len() > 50 {
            return Err(FabricError::BadRequest(
                "cart item limit (50) reached".to_string(),
            ));
        }
        let merge_mode = req
            .merge_mode
            .as_deref()
            .map(str::trim)
            .unwrap_or("if_empty");
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        let existing_non_empty = state.carts.iter().any(|c| {
            c.status == crate::domain::types::CartStatus::Active
                && !c.items.is_empty()
                && ((uid.is_some() && c.customer_user_id == uid)
                    || (ghash.is_some() && c.guest_token_hash == ghash))
        });
        if merge_mode != "merge" && existing_non_empty {
            let existing = Self::find_or_init_cart_mut(&mut state, &uid, &ghash).clone();
            if self.d1_client.is_some() {
                self.mirror_cart_to_d1_on_state(&state, slug, token, guest_token, &existing);
            }
            return Ok(existing);
        }

        for line in req.items {
            if line.quantity <= 0 {
                continue;
            }
            let _ = Self::apply_cart_item_on_state(
                &mut state,
                &uid,
                &ghash,
                AddCartItemRequest {
                    product_id: line.product_id,
                    variant_id: line.variant_id,
                    quantity: line.quantity.min(999),
                    storefront_id: None,
                    market: None,
                    currency: None,
                    promo_code: req.promo_code.clone(),
                    selections: line.selections,
                },
            );
        }
        let out = Self::find_or_init_cart_mut(&mut state, &uid, &ghash).clone();
        let d1_state = self.d1_client.is_some().then(|| state.clone());
        self.save_state(slug, state)?;
        if let Some(ref st) = d1_state {
            self.mirror_cart_to_d1_on_state(st, slug, token, guest_token, &out);
        }
        Ok(out)
    }

    fn push_email_record(state: &mut OpsSiteState, rec: CmsEmailRecord) {
        state.email_messages.insert(0, rec);
        if state.email_messages.len() > MAX_EMAIL_RECORDS {
            state.email_messages.truncate(MAX_EMAIL_RECORDS);
        }
    }

    fn dispatch_email_internal(
        &self,
        ticket_id: Option<&str>,
        msg: OutboundEmailMessage<'_>,
    ) -> CmsEmailRecord {
        let sender_email = self
            .email_client
            .as_ref()
            .map(|c| c.from_email().to_string())
            .unwrap_or_else(|| format!("orders@{}.galx.ai", msg.site_slug));
        let (status, provider_message_id, error_detail) = match &self.email_client {
            Some(client) => match client.send_transactional_sync(msg) {
                Ok(mid) => (client.delivery_status_label().to_string(), mid, None),
                Err(err) => ("failed".to_string(), None, Some(err)),
            },
            None => ("queued_local".to_string(), None, None),
        };
        let preview: String = msg.text_body.chars().take(240).collect();
        CmsEmailRecord {
            message_id: format!("eml_{}", Uuid::new_v4().simple()),
            site_slug: msg.site_slug.to_string(),
            order_id: msg.order_id.map(ToString::to_string),
            ticket_id: ticket_id.map(ToString::to_string),
            direction: "outbound".to_string(),
            template_kind: msg.template_kind.to_string(),
            sender_email,
            recipient_email: msg.to_email.to_string(),
            subject: msg.subject.to_string(),
            text_preview: preview,
            status,
            provider_message_id,
            error_detail,
            created_at: Utc::now(),
        }
    }

    pub(crate) fn after_order_mutation_hooks(
        &self,
        slug: &str,
        app_id: &str,
        order_id: &str,
        email_template: Option<&str>,
        public_base_url: &str,
    ) {
        if let Ok(state) = self.load_for_read(slug, app_id) {
            if let Some(order) = state.orders.iter().find(|o| o.order_id == order_id) {
                self.mirror_order_to_d1_on_state(None, &state, order);
            }
        }
        let Some(template_kind) = email_template else {
            return;
        };
        let site_lock = self.site_lock(slug);
        let Ok(_guard) = site_lock.lock() else {
            return;
        };
        let Ok(_dist) = self.lock_distributed_peers(slug) else {
            return;
        };
        let Ok(mut state) = self.load_for_write(slug, app_id) else {
            return;
        };
        let Some(order) = state
            .orders
            .iter()
            .find(|o| o.order_id == order_id)
            .cloned()
        else {
            return;
        };
        let Some(recipient) = verified_customer_email(&state, &order.customer_id) else {
            return;
        };
        let shipments: Vec<_> = state
            .shipments
            .iter()
            .filter(|s| s.order_id == order_id)
            .cloned()
            .collect();
        let base_url = resolve_base_url(public_base_url, state.published_url.as_deref());
        let (display_slug, display_title) = site_display_info(&state, slug);
        let (subject, text_body, html_body) = render_order_email_content(
            display_title,
            display_slug,
            &base_url,
            template_kind,
            &order,
            &shipments,
        );
        let rec = self.dispatch_email_internal(
            None,
            OutboundEmailMessage {
                site_slug: display_slug,
                order_id: Some(&order.order_id),
                template_kind,
                to_email: &recipient,
                subject: &subject,
                text_body: &text_body,
                html_body: &html_body,
            },
        );
        self.mirror_email_record_to_d1(&rec);
        Self::push_email_record(&mut state, rec);
        let _ = self.save_state(slug, state);
    }

    pub(crate) fn ensure_site_branding_impl(
        &self,
        site_key: &str,
        app_id: &str,
        public_slug: &str,
        site_title: &str,
        published_url: Option<&str>,
    ) {
        let clean_slug = public_slug.trim();
        let clean_title = site_title.trim();
        let clean_url = published_url
            .map(str::trim)
            .filter(|u| {
                (u.starts_with("https://") || u.starts_with("http://"))
                    && !u.chars().any(|c| c.is_control() || c.is_whitespace())
            })
            .map(|u| u.trim_end_matches('/'));
        if clean_slug.is_empty() && clean_title.is_empty() && clean_url.is_none() {
            return;
        }
        if let Ok(state) = self.load_for_read(site_key, app_id) {
            let slug_ok = clean_slug.is_empty() || state.public_slug.as_deref() == Some(clean_slug);
            let title_ok =
                clean_title.is_empty() || state.site_title.as_deref() == Some(clean_title);
            let url_ok = clean_url.is_none() || state.published_url.as_deref() == clean_url;
            if slug_ok && title_ok && url_ok {
                return;
            }
        }
        let site_lock = self.site_lock(site_key);
        let Ok(_guard) = site_lock.lock() else {
            return;
        };
        let Ok(_dist) = self.lock_distributed_peers(site_key) else {
            return;
        };
        let Ok(mut state) = self.load_for_write(site_key, app_id) else {
            return;
        };
        let mut changed = false;
        if !clean_slug.is_empty() && state.public_slug.as_deref() != Some(clean_slug) {
            state.public_slug = Some(clean_slug.to_string());
            changed = true;
        }
        if !clean_title.is_empty() && state.site_title.as_deref() != Some(clean_title) {
            state.site_title = Some(clean_title.to_string());
            changed = true;
        }
        if let Some(url) = clean_url {
            if state.published_url.as_deref() != Some(url) {
                state.published_url = Some(url.to_string());
                changed = true;
            }
        }
        if changed {
            let _ = self.save_state(site_key, state);
        }
    }

    pub(crate) fn request_order_tracking_link_impl(
        &self,
        slug: &str,
        app_id: &str,
        order_id: &str,
        public_base_url: &str,
    ) -> Result<serde_json::Value, FabricError> {
        let cutoff = Utc::now() - Duration::seconds(TRACKING_LINK_COOLDOWN_SECS);
        let should_send = self.load_for_read(slug, app_id).ok().is_some_and(|st| {
            let order_exists = st.orders.iter().any(|o| o.order_id == order_id);
            let recently_sent = st.email_messages.iter().any(|e| {
                e.direction == "outbound"
                    && e.template_kind == "order_tracking_link"
                    && e.order_id.as_deref() == Some(order_id)
                    && e.status != "failed"
                    && e.created_at >= cutoff
            });
            order_exists && !recently_sent
        });
        if should_send {
            self.after_order_mutation_hooks(
                slug,
                app_id,
                order_id,
                Some("order_tracking_link"),
                public_base_url,
            );
        }
        Ok(serde_json::json!({
            "accepted": true,
            "delivery": "cloudflare_email_service",
            "message": "If an order with a verified receipt email matches this ID, a direct tracking link has been sent."
        }))
    }

    pub(crate) fn resend_order_email_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        order_id: &str,
        public_base_url: &str,
    ) -> Result<CmsEmailRecord, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let actor = Self::resolve_session_user(&state, token)?;
        if actor.account_kind == AccountKind::Staff {
            authorize_staff(&actor, CmsPermission::OrdersRead)?;
        }
        let Some(order) = state
            .orders
            .iter()
            .find(|o| o.order_id == order_id)
            .cloned()
        else {
            return Err(FabricError::NotFound("order not found".to_string()));
        };
        if actor.account_kind == AccountKind::Customer
            && actor.customer_id.as_deref() != Some(order.customer_id.as_str())
        {
            return Err(FabricError::NotFound("order not found".to_string()));
        }
        let recipient = verified_customer_email(&state, &order.customer_id).ok_or_else(|| {
            FabricError::BadRequest("order does not have a verified recipient email".to_string())
        })?;
        let shipments: Vec<_> = state
            .shipments
            .iter()
            .filter(|s| s.order_id == order_id)
            .cloned()
            .collect();
        let template_kind = if shipments.is_empty() {
            "order_confirmation"
        } else {
            "shipment_dispatched"
        };
        let base_url = resolve_base_url(public_base_url, state.published_url.as_deref());
        let (display_slug, display_title) = site_display_info(&state, slug);
        let (subject, text_body, html_body) = render_order_email_content(
            display_title,
            display_slug,
            &base_url,
            template_kind,
            &order,
            &shipments,
        );
        let rec = self.dispatch_email_internal(
            None,
            OutboundEmailMessage {
                site_slug: display_slug,
                order_id: Some(&order.order_id),
                template_kind,
                to_email: &recipient,
                subject: &subject,
                text_body: &text_body,
                html_body: &html_body,
            },
        );
        self.mirror_email_record_to_d1(&rec);
        Self::push_email_record(&mut state, rec.clone());
        self.save_state(slug, state)?;
        Ok(rec)
    }

    pub(crate) fn list_order_emails_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        order_id: Option<&str>,
    ) -> Result<Vec<CmsEmailRecord>, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let actor = Self::resolve_session_user(&state, token)?;
        let clean_oid = order_id.map(str::trim).filter(|s| !s.is_empty());
        if actor.account_kind == AccountKind::Staff {
            authorize_staff(&actor, CmsPermission::OrdersRead)?;
            return Ok(state
                .email_messages
                .iter()
                .filter(|e| clean_oid.is_none_or(|oid| e.order_id.as_deref() == Some(oid)))
                .cloned()
                .collect());
        }
        let owned_orders: std::collections::HashSet<&str> = state
            .orders
            .iter()
            .filter(|o| actor.customer_id.as_deref() == Some(o.customer_id.as_str()))
            .map(|o| o.order_id.as_str())
            .collect();
        Ok(state
            .email_messages
            .iter()
            .filter(|e| {
                e.order_id
                    .as_deref()
                    .is_some_and(|oid| owned_orders.contains(oid))
                    && clean_oid.is_none_or(|target| e.order_id.as_deref() == Some(target))
            })
            .cloned()
            .collect())
    }

    pub(crate) fn ingest_inbound_email_impl(
        &self,
        slug: &str,
        app_id: &str,
        req: InboundOrderEmailRequest,
        public_base_url: &str,
    ) -> Result<CmsEmailRecord, FabricError> {
        let norm_from = normalize_email(&req.from_email)?;
        if norm_from.ends_with("@guest.local") || norm_from.ends_with("@galxai.local") {
            return Err(FabricError::BadRequest(
                "reserved domain cannot submit inbound email".to_string(),
            ));
        }
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let dedup_mid = req
            .provider_message_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(mid) = dedup_mid {
            if let Some(existing) = state
                .email_messages
                .iter()
                .find(|e| e.direction == "inbound" && e.provider_message_id.as_deref() == Some(mid))
            {
                return Ok(existing.clone());
            }
        }
        let now = Utc::now();
        let display_slug = if state.slug.is_empty() {
            slug.to_string()
        } else {
            state.slug.clone()
        };
        let combined = format!("{} {}", req.subject, req.text_body);
        let matched_oid = req
            .order_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or_else(|| extract_order_id_from_text(&combined));

        let matching_cust = state
            .customers
            .iter()
            .find(|c| c.email.eq_ignore_ascii_case(&norm_from))
            .cloned();
        let verified_order = matched_oid
            .as_deref()
            .and_then(|oid| {
                state.orders.iter().find(|o| {
                    o.order_id == oid
                        && matching_cust
                            .as_ref()
                            .is_some_and(|c| c.customer_id == o.customer_id)
                })
            })
            .cloned();

        let body_trimmed: String = req.text_body.trim().chars().take(4000).collect();
        let clean_subject: String = if req.subject.trim().is_empty() {
            "Customer email inquiry".to_string()
        } else {
            req.subject.trim().chars().take(160).collect()
        };

        let mut linked_ticket_id = None;
        if let Some(cust) = matching_cust {
            let safe_body = if body_trimmed.is_empty() {
                clean_subject.clone()
            } else {
                body_trimmed.clone()
            };
            let existing_tkt_idx = verified_order.as_ref().and_then(|ord| {
                state.tickets.iter().position(|t| {
                    t.customer_id == cust.customer_id
                        && t.order_id.as_deref() == Some(ord.order_id.as_str())
                        && matches!(t.status, TicketStatus::Open | TicketStatus::InProgress)
                })
            });
            if let Some(t_idx) = existing_tkt_idx {
                let tid = state.tickets[t_idx].ticket_id.clone();
                if state.tickets[t_idx].messages.len() < 200 {
                    state.tickets[t_idx].messages.push(TicketMessage {
                        message_id: format!("msg_{}", Uuid::new_v4().simple()),
                        author_user_id: cust.user_id.unwrap_or_else(|| cust.customer_id.clone()),
                        author_name: cust.name.clone(),
                        author_role: crate::domain::types::CmsRole::CustomerStandard,
                        is_internal: false,
                        body: safe_body,
                        created_at: now,
                    });
                    state.tickets[t_idx].updated_at = now;
                }
                linked_ticket_id = Some(tid);
            } else {
                let tid = format!("tkt_{}", Uuid::new_v4().simple());
                state.tickets.insert(
                    0,
                    CmsTicket {
                        ticket_id: tid.clone(),
                        customer_id: cust.customer_id.clone(),
                        order_id: verified_order.as_ref().map(|o| o.order_id.clone()),
                        shipment_id: None,
                        product_id: None,
                        subject: clean_subject.clone(),
                        priority: TicketPriority::Normal,
                        status: TicketStatus::Open,
                        assignee_user_id: None,
                        sla_due_at: now + Duration::hours(24),
                        messages: vec![TicketMessage {
                            message_id: format!("msg_{}", Uuid::new_v4().simple()),
                            author_user_id: cust.user_id.unwrap_or(cust.customer_id),
                            author_name: cust.name,
                            author_role: crate::domain::types::CmsRole::CustomerStandard,
                            is_internal: false,
                            body: safe_body,
                            created_at: now,
                        }],
                        created_at: now,
                        updated_at: now,
                    },
                );
                linked_ticket_id = Some(tid);
            }
        }

        let inbound_rec = CmsEmailRecord {
            message_id: format!("eml_{}", Uuid::new_v4().simple()),
            site_slug: display_slug.clone(),
            order_id: matched_oid,
            ticket_id: linked_ticket_id.clone(),
            direction: "inbound".to_string(),
            template_kind: "inbound_support".to_string(),
            sender_email: norm_from.clone(),
            recipient_email: req.to_email.trim().to_string(),
            subject: clean_subject.clone(),
            text_preview: body_trimmed.chars().take(240).collect(),
            status: "received".to_string(),
            provider_message_id: req
                .provider_message_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            error_detail: None,
            created_at: now,
        };
        self.mirror_email_record_to_d1(&inbound_rec);
        Self::push_email_record(&mut state, inbound_rec.clone());

        let suppress_auto_reply = req.auto_replied_at_edge
            || is_automated_or_self_inbound(
                &norm_from,
                &clean_subject,
                &display_slug,
                self.email_client.as_ref().map(|c| c.from_email()),
            );

        if let Some(ord) = verified_order {
            if !suppress_auto_reply {
                let base_url = resolve_base_url(public_base_url, state.published_url.as_deref());
                let (eff_slug, eff_title) = site_display_info(&state, slug);
                let eff_slug = eff_slug.to_string();
                let eff_title = eff_title.to_string();
                let shipments: Vec<_> = state
                    .shipments
                    .iter()
                    .filter(|s| s.order_id == ord.order_id)
                    .cloned()
                    .collect();
                let (subj, text_body, html_body) = render_order_email_content(
                    &eff_title,
                    &eff_slug,
                    &base_url,
                    "auto_status_reply",
                    &ord,
                    &shipments,
                );
                let reply_rec = self.dispatch_email_internal(
                    linked_ticket_id.as_deref(),
                    OutboundEmailMessage {
                        site_slug: &eff_slug,
                        order_id: Some(&ord.order_id),
                        template_kind: "auto_status_reply",
                        to_email: &norm_from,
                        subject: &subj,
                        text_body: &text_body,
                        html_body: &html_body,
                    },
                );
                self.mirror_email_record_to_d1(&reply_rec);
                Self::push_email_record(&mut state, reply_rec);
            }
        }

        self.save_state(slug, state)?;
        Ok(inbound_rec)
    }
}
