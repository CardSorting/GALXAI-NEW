// [LAYER: INFRASTRUCTURE]
//! Cloudflare D1 Mirroring (`cms_order_tracking_cache`, `cms_edge_carts`, `cms_email_messages`)
//! and per-request D1 synchronization tracking for `CmsOpsStore`.

use std::cell::Cell;

use chrono::Utc;

use crate::domain::types::{CmsCart, CmsEmailRecord, CmsOrder, OpsSiteState};
use crate::infrastructure::cms_ops::CmsOpsStore;
use crate::infrastructure::cms_ops_email::{site_display_info, verified_customer_email};
use crate::infrastructure::r2_coherence::run_on_cf_bridge;
use crate::plumbing::crypto::sha256_hex;

thread_local! {
    static D1_SYNC_TRACKER: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}

pub(crate) fn reset_d1_sync_tracker() {
    D1_SYNC_TRACKER.with(|cell| cell.set(Some((0, 0))));
}

pub(crate) fn take_d1_sync_status() -> bool {
    D1_SYNC_TRACKER.with(|cell| {
        let Some((ok_cnt, err_cnt)) = cell.replace(None) else {
            return false;
        };
        ok_cnt > 0 && err_cnt == 0
    })
}

fn record_d1_sync_outcome(ok: bool) {
    D1_SYNC_TRACKER.with(|cell| {
        if let Some((ok_cnt, err_cnt)) = cell.get() {
            let next = if ok {
                (ok_cnt.saturating_add(1), err_cnt)
            } else {
                (ok_cnt, err_cnt.saturating_add(1))
            };
            cell.set(Some(next));
        }
    });
}

pub(crate) fn d1_cart_identity_key(
    token: Option<&str>,
    guest_token: Option<&str>,
) -> Option<String> {
    if let Some(tok) = token.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(format!("portal:{}", sha256_hex(tok.as_bytes())));
    }
    if let Some(gt) = guest_token.map(str::trim).filter(|s| s.len() >= 12) {
        return Some(format!("guest:{}", sha256_hex(gt.as_bytes())));
    }
    None
}

impl CmsOpsStore {
    pub(crate) fn execute_d1_query_best_effort(
        &self,
        sql: &str,
        params: Vec<serde_json::Value>,
    ) -> bool {
        let Some(ref d1) = self.d1_client else {
            return false;
        };
        let client = d1.clone();
        let sql_owned = sql.to_string();
        let ok =
            run_on_cf_bridge(move || async move { client.query(&sql_owned, params).await }).is_ok();
        record_d1_sync_outcome(ok);
        ok
    }

    pub(crate) fn mirror_order_to_d1_on_state(
        &self,
        site_slug_alias: Option<&str>,
        state: &OpsSiteState,
        order: &CmsOrder,
    ) {
        if self.d1_client.is_none() {
            return;
        }
        let owner_view =
            Self::build_public_order_status_view_from_state(state, order, true, true, "customer");
        let public_view = Self::build_public_order_status_view_from_state(
            state,
            order,
            false,
            false,
            "guest_verified",
        );
        let Ok(owner_json) = serde_json::to_string(&owner_view) else {
            return;
        };
        let Ok(public_json) = serde_json::to_string(&public_view) else {
            return;
        };
        let items_json = serde_json::to_string(&order.items).unwrap_or_else(|_| "[]".to_string());
        let tok_hash = order
            .tracking_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|t| sha256_hex(t.as_bytes()));
        let recipient_email = verified_customer_email(state, &order.customer_id);
        let email_hash = recipient_email.as_deref().map(|e| sha256_hex(e.as_bytes()));
        let cust_uid = state
            .customers
            .iter()
            .find(|c| c.customer_id == order.customer_id)
            .and_then(|c| c.user_id.clone());
        let guest_uid = state
            .users
            .iter()
            .find(|u| {
                u.user_id.starts_with("usr_guest_")
                    && u.customer_id.as_deref() == Some(order.customer_id.as_str())
            })
            .map(|u| u.user_id.clone());
        let effective_slug = site_slug_alias
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                state
                    .public_slug
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or(state.slug.as_str())
            .to_string();
        let app_id_val = if state.app_id.trim().is_empty() {
            effective_slug.clone()
        } else {
            state.app_id.clone()
        };

        self.execute_d1_query_best_effort(
            "INSERT INTO cms_order_tracking_cache \
             (order_id, site_slug, app_id, customer_id, customer_user_id, guest_uid, \
              tracking_token_hash, customer_email_hash, recipient_email, owner_view_json, \
              public_view_json, order_items_json, updated_at, state_version, tenant_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15) \
             ON CONFLICT(order_id) DO UPDATE SET \
              site_slug = excluded.site_slug, \
              app_id = excluded.app_id, \
              customer_user_id = excluded.customer_user_id, \
              guest_uid = excluded.guest_uid, \
              tracking_token_hash = excluded.tracking_token_hash, \
              customer_email_hash = excluded.customer_email_hash, \
              recipient_email = excluded.recipient_email, \
              owner_view_json = excluded.owner_view_json, \
              public_view_json = excluded.public_view_json, \
              order_items_json = excluded.order_items_json, \
              updated_at = excluded.updated_at, \
              state_version = excluded.state_version, \
              tenant_id = COALESCE(excluded.tenant_id, cms_order_tracking_cache.tenant_id) \
             WHERE excluded.state_version >= cms_order_tracking_cache.state_version",
            vec![
                serde_json::json!(order.order_id),
                serde_json::json!(effective_slug),
                serde_json::json!(app_id_val),
                serde_json::json!(order.customer_id),
                serde_json::json!(cust_uid),
                serde_json::json!(guest_uid),
                serde_json::json!(tok_hash),
                serde_json::json!(email_hash),
                serde_json::json!(recipient_email),
                serde_json::json!(owner_json),
                serde_json::json!(public_json),
                serde_json::json!(items_json),
                serde_json::json!(order.updated_at.to_rfc3339()),
                serde_json::json!(state.state_version as i64),
                serde_json::json!(state.tenant_id),
            ],
        );
    }

    pub(crate) fn mirror_email_record_to_d1(&self, rec: &CmsEmailRecord) {
        if self.d1_client.is_none() {
            return;
        }
        self.execute_d1_query_best_effort(
            "INSERT INTO cms_email_messages \
             (message_id, site_slug, order_id, direction, template_kind, sender_email, \
              recipient_email, subject, status, cf_message_id, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
             ON CONFLICT(message_id) DO UPDATE SET \
              status = excluded.status, \
              cf_message_id = COALESCE(excluded.cf_message_id, cms_email_messages.cf_message_id)",
            vec![
                serde_json::json!(rec.message_id),
                serde_json::json!(rec.site_slug),
                serde_json::json!(rec.order_id),
                serde_json::json!(rec.direction),
                serde_json::json!(rec.template_kind),
                serde_json::json!(rec.sender_email),
                serde_json::json!(rec.recipient_email),
                serde_json::json!(rec.subject),
                serde_json::json!(rec.status),
                serde_json::json!(rec.provider_message_id),
                serde_json::json!(rec.created_at.to_rfc3339()),
            ],
        );
    }

    pub(crate) fn mirror_cart_to_d1_on_state(
        &self,
        state: &OpsSiteState,
        fallback_slug: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        cart: &CmsCart,
    ) {
        if self.d1_client.is_none() {
            return;
        }
        let Some(identity_key) = d1_cart_identity_key(token, guest_token) else {
            return;
        };
        let Ok(cart_json) = serde_json::to_string(cart) else {
            return;
        };
        let (effective_slug, _) = site_display_info(state, fallback_slug);
        self.execute_d1_query_best_effort(
            "INSERT INTO cms_edge_carts (site_slug, identity_key, cart_json, updated_at) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(site_slug, identity_key) DO UPDATE SET \
              cart_json = excluded.cart_json, \
              updated_at = excluded.updated_at",
            vec![
                serde_json::json!(effective_slug),
                serde_json::json!(identity_key),
                serde_json::json!(cart_json),
                serde_json::json!(Utc::now().to_rfc3339()),
            ],
        );
    }

    pub(crate) fn clear_cart_in_d1_on_state(
        &self,
        state: &OpsSiteState,
        fallback_slug: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
    ) {
        if self.d1_client.is_none() {
            return;
        }
        let Some(identity_key) = d1_cart_identity_key(token, guest_token) else {
            return;
        };
        let (effective_slug, _) = site_display_info(state, fallback_slug);
        self.execute_d1_query_best_effort(
            "DELETE FROM cms_edge_carts WHERE site_slug = ?1 AND identity_key = ?2",
            vec![
                serde_json::json!(effective_slug),
                serde_json::json!(identity_key),
            ],
        );
    }
}
