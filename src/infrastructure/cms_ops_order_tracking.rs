// [LAYER: INFRASTRUCTURE]
//! Guest/Customer/Staff Order Status Lookup, Anti-Enumeration Verification,
//! and One-Click Reorder operations for `CmsOpsStore`.

use chrono::Utc;

use crate::domain::types::{
    build_order_lifecycle_steps, mask_customer_email, normalize_email, role_has_permission,
    summarize_shipping_destination, AddCartItemRequest, CartStatus, CmsCart, CmsOrder,
    CmsPermission, FabricError, OpsSiteState, OrderTrackingQuery, PaymentStatus,
    PublicOrderStatusView, ReturnStatus,
};
use crate::infrastructure::cms_ops::CmsOpsStore;
use crate::plumbing::crypto::{constant_time_eq, sha256_hex};

enum OrderViewerAccess {
    Staff,
    Customer,
    GuestVerified { include_token: bool },
}

fn uniform_not_found() -> FabricError {
    FabricError::NotFound("order not found or verification details did not match".to_string())
}

fn verify_order_viewer(
    state: &OpsSiteState,
    order: &CmsOrder,
    token: Option<&str>,
    guest_token: Option<&str>,
    query: &OrderTrackingQuery,
) -> Result<OrderViewerAccess, FabricError> {
    // 1. Authenticated portal token (Staff with OrdersRead OR owning Customer)
    if let Some(tok) = token.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(user) = CmsOpsStore::resolve_session_user(state, tok) {
            if user.role.is_staff() {
                if role_has_permission(user.role, CmsPermission::OrdersRead) {
                    return Ok(OrderViewerAccess::Staff);
                }
            } else if user.customer_id.as_deref() == Some(order.customer_id.as_str()) {
                return Ok(OrderViewerAccess::Customer);
            }
        }
    }

    // 2. Capability token (`order_token`) issued on checkout for bookmarking / post-checkout view
    if let Some(provided_tok) = query
        .order_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(stored_tok) = order.tracking_token.as_deref() {
            if constant_time_eq(provided_tok.as_bytes(), stored_tok.as_bytes()) {
                return Ok(OrderViewerAccess::GuestVerified {
                    include_token: true,
                });
            }
        }
    }

    // 3. Matching ephemeral browser cart session (`x-cart-token`) bound to the order or guest profile
    if let Some(gt) = guest_token.map(str::trim).filter(|s| s.len() >= 12) {
        let ghash = sha256_hex(gt.as_bytes());
        if order
            .guest_token_hash
            .as_deref()
            .is_some_and(|h| constant_time_eq(ghash.as_bytes(), h.as_bytes()))
        {
            return Ok(OrderViewerAccess::GuestVerified {
                include_token: true,
            });
        }
        let guest_uid = format!("usr_guest_{}", &ghash[..24.min(ghash.len())]);
        if state.users.iter().any(|u| {
            u.user_id == guest_uid && u.customer_id.as_deref() == Some(order.customer_id.as_str())
        }) {
            return Ok(OrderViewerAccess::GuestVerified {
                include_token: true,
            });
        }
    }

    // 4. Verified receipt email (`order_id` + `email` lookup without exposing internal placeholders)
    if let Some(raw_email) = query
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Ok(norm) = normalize_email(raw_email) {
            if !norm.ends_with("@guest.local") && !norm.ends_with("@galxai.local") {
                if let Some(customer) = state
                    .customers
                    .iter()
                    .find(|c| c.customer_id == order.customer_id)
                {
                    let cust_email = customer.email.trim().to_ascii_lowercase();
                    if !cust_email.is_empty()
                        && !cust_email.ends_with("@guest.local")
                        && constant_time_eq(norm.as_bytes(), cust_email.as_bytes())
                    {
                        return Ok(OrderViewerAccess::GuestVerified {
                            include_token: false,
                        });
                    }
                }
            }
        }
    }

    Err(uniform_not_found())
}

fn return_status_label(status: ReturnStatus) -> &'static str {
    match status {
        ReturnStatus::Requested => "requested",
        ReturnStatus::Approved => "approved",
        ReturnStatus::Rejected => "rejected",
        ReturnStatus::Received => "received",
        ReturnStatus::Refunded => "refunded",
    }
}

impl CmsOpsStore {
    pub(crate) fn lookup_order_tracking_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        order_id: &str,
        query: OrderTrackingQuery,
    ) -> Result<PublicOrderStatusView, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let Some(order) = state.orders.iter().find(|o| o.order_id == order_id) else {
            return Err(uniform_not_found());
        };
        let access = verify_order_viewer(&state, order, token, guest_token, &query)?;

        let (include_full_addr, include_token, viewer_scope) = match access {
            OrderViewerAccess::Staff => (true, true, "staff"),
            OrderViewerAccess::Customer => (true, true, "customer"),
            OrderViewerAccess::GuestVerified { include_token } => {
                (false, include_token, "guest_verified")
            }
        };

        Ok(Self::build_public_order_status_view_from_state(
            &state,
            order,
            include_full_addr,
            include_token,
            viewer_scope,
        ))
    }

    pub(crate) fn build_public_order_status_view_from_state(
        state: &OpsSiteState,
        order: &CmsOrder,
        include_full_addr: bool,
        include_token: bool,
        viewer_scope: &str,
    ) -> PublicOrderStatusView {
        let shipments: Vec<_> = state
            .shipments
            .iter()
            .filter(|s| s.order_id == order.order_id)
            .cloned()
            .collect();
        let payment = state.payments.iter().find(|p| p.order_id == order.order_id);
        let returns: Vec<_> = state
            .returns
            .iter()
            .filter(|r| r.order_id == order.order_id)
            .collect();
        let customer = state
            .customers
            .iter()
            .find(|c| c.customer_id == order.customer_id);

        let steps = build_order_lifecycle_steps(order, &shipments);
        let shipping_destination_summary = order
            .shipping_address
            .as_ref()
            .map(summarize_shipping_destination);
        let customer_email_masked = customer.and_then(|c| mask_customer_email(&c.email));

        let can_reorder = !order.items.is_empty()
            && order.items.iter().any(|li| {
                state
                    .products
                    .iter()
                    .any(|p| p.product_id == li.product_id && p.active)
            });

        PublicOrderStatusView {
            order_id: order.order_id.clone(),
            status: order.status,
            fulfillment_status: order.fulfillment_status,
            payment_status: order.payment_status,
            payment_method: payment.map(|p| p.method.clone()),
            refunded_cents: payment.map(|p| p.refunded_cents).unwrap_or(0),
            items: order.items.clone(),
            subtotal_cents: order.subtotal_cents,
            discount_cents: order.discount_cents,
            shipping_cents: order.shipping_cents,
            tax_cents: order.tax_cents,
            total_cents: order.total_cents,
            promo_code: order.promo_code.clone(),
            shipping_destination_summary,
            shipping_address: if include_full_addr {
                order.shipping_address.clone()
            } else {
                None
            },
            customer_email_masked,
            tracking_token: if include_token {
                order.tracking_token.clone()
            } else {
                None
            },
            steps,
            shipments,
            returns_count: returns.len(),
            latest_return_status: returns
                .first()
                .map(|r| return_status_label(r.status).to_string()),
            can_reorder,
            can_request_return: matches!(
                order.payment_status,
                PaymentStatus::Captured | PaymentStatus::PartiallyRefunded
            ),
            viewer_scope: viewer_scope.to_string(),
            created_at: order.created_at,
            updated_at: order.updated_at,
        }
    }

    pub(crate) fn reorder_into_cart_impl(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        order_id: &str,
        query: OrderTrackingQuery,
    ) -> Result<CmsCart, FabricError> {
        let has_valid_cart_id = token.map(str::trim).is_some_and(|s| !s.is_empty())
            || guest_token.map(str::trim).is_some_and(|s| s.len() >= 12);
        if !has_valid_cart_id {
            return Err(FabricError::Unauthorized);
        }

        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let (uid, ghash) = Self::cart_identity(&state, token, guest_token)?;
        let requests: Vec<AddCartItemRequest> = {
            let Some(order) = state.orders.iter().find(|o| o.order_id == order_id) else {
                return Err(uniform_not_found());
            };
            verify_order_viewer(&state, order, token, guest_token, &query)?;
            order
                .items
                .iter()
                .filter(|li| {
                    state
                        .products
                        .iter()
                        .any(|p| p.product_id == li.product_id && p.active)
                })
                .map(|li| AddCartItemRequest {
                    product_id: li.product_id.clone(),
                    variant_id: li.variant_id.clone(),
                    quantity: li.quantity.max(1),
                    storefront_id: None,
                    market: None,
                    currency: None,
                    promo_code: None,
                    selections: li
                        .config_snapshot
                        .as_ref()
                        .map(|c| c.selections.clone())
                        .unwrap_or_default(),
                })
                .collect()
        };

        if requests.is_empty() {
            return Err(FabricError::Conflict(
                "items from this order are no longer available in the catalog".to_string(),
            ));
        }

        let mut added_any = false;
        let mut last_err: Option<FabricError> = None;
        for req in requests {
            match Self::apply_cart_item_on_state(&mut state, &uid, &ghash, req) {
                Ok(()) => added_any = true,
                Err(err) => last_err = Some(err),
            }
        }
        if !added_any {
            return Err(last_err.unwrap_or_else(|| {
                FabricError::Conflict(
                    "items from this order are currently out of stock or unavailable".to_string(),
                )
            }));
        }

        let out = Self::find_or_init_cart_mut(&mut state, &uid, &ghash).clone();
        let d1_state = self.d1_client.is_some().then(|| state.clone());
        self.save_state(slug, state)?;
        if let Some(ref st) = d1_state {
            self.mirror_cart_to_d1_on_state(st, slug, token, guest_token, &out);
        }
        Ok(out)
    }

    pub(crate) fn merge_guest_cart_impl(
        &self,
        slug: &str,
        app_id: &str,
        portal_token: &str,
        guest_token: &str,
    ) -> Result<(), FabricError> {
        let gt = guest_token.trim();
        if gt.len() < 12 {
            return Ok(());
        }
        let ghash = sha256_hex(gt.as_bytes());
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id)?;
        let user = Self::resolve_session_user(&state, portal_token)?;
        if user.role.is_staff() {
            return Ok(());
        }
        let Some(guest_idx) = state.carts.iter().position(|c| {
            c.status == CartStatus::Active
                && c.guest_token_hash.as_deref() == Some(ghash.as_str())
                && !c.items.is_empty()
        }) else {
            return Ok(());
        };
        let guest_items = state.carts[guest_idx].items.clone();
        let guest_promo = state.carts[guest_idx].promo_code.clone();
        state.carts[guest_idx].items.clear();
        state.carts[guest_idx].status = CartStatus::Abandoned;
        state.carts[guest_idx].updated_at = Utc::now();
        state.carts[guest_idx].recompute_totals();

        let uid_opt = Some(user.user_id);
        let customer_cart = Self::find_or_init_cart_mut(&mut state, &uid_opt, &None);
        for g_item in guest_items {
            if let Some(existing) = customer_cart
                .items
                .iter_mut()
                .find(|i| i.product_id == g_item.product_id && i.variant_id == g_item.variant_id)
            {
                existing.quantity = existing.quantity.saturating_add(g_item.quantity).min(999);
            } else if customer_cart.items.len() < 50 {
                customer_cart.items.push(g_item);
            }
        }
        if customer_cart.promo_code.is_none() {
            customer_cart.promo_code = guest_promo;
        }
        customer_cart.updated_at = Utc::now();
        customer_cart.recompute_totals();
        self.save_state(slug, state)?;
        Ok(())
    }
}
