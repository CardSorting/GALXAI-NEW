// [LAYER: INFRASTRUCTURE]
//! Commission 18 Deterministic Projection Rebuild & Reconciliation for `CmsOpsStore`.

use chrono::Utc;

use crate::domain::types::{
    CmsPermission, FabricError, InventoryLevel, ProductProjectionsState, PublishState,
    ReconcileReport, SearchProjectionDoc,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

impl CmsOpsStore {
    pub(crate) fn rebuild_projections_impl(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<ProductProjectionsState, FabricError> {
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
            "projections.rebuild",
            "projection",
            None,
            CmsPermission::CatalogWrite,
        )?;
        let now = Utc::now();
        let mut rebuilt = Vec::new();
        for prod in &state.products {
            let avail: i64 = state
                .inventory
                .iter()
                .filter(|l| l.product_id == prod.product_id)
                .map(InventoryLevel::available)
                .sum();
            let snap = prod.published_snapshot.as_ref();
            rebuilt.push(SearchProjectionDoc {
                product_id: prod.product_id.clone(),
                slug: snap
                    .map(|s| s.slug.clone())
                    .unwrap_or_else(|| prod.slug.clone()),
                title: snap
                    .map(|s| s.content.title.clone())
                    .unwrap_or_else(|| prod.title.clone()),
                category: prod.category.clone(),
                price_cents: snap.map(|s| s.price_cents).unwrap_or(prod.price_cents),
                currency: snap
                    .map(|s| s.currency.clone())
                    .unwrap_or_else(|| prod.currency.clone()),
                publish_state: prod.publish_state,
                storefront_visibility: prod.storefront_visibility.clone(),
                available_qty: avail,
                source_version: prod.version,
                updated_at: now,
            });
        }
        state.product_projections = ProductProjectionsState {
            source_version: state.state_version.saturating_add(1),
            last_event_seq: state.product_events.first().map(|e| e.seq).unwrap_or(0),
            dirty: false,
            search_index: rebuilt,
            quarantined_events: state.product_projections.quarantined_events.clone(),
            rebuilt_at: Some(now),
        };
        let out = state.product_projections.clone();
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn reconcile_projections_impl(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<ReconcileReport, FabricError> {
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
            "projections.reconcile",
            "projection",
            None,
            CmsPermission::CatalogWrite,
        )?;
        let mut missing = Vec::new();
        let mut stale = Vec::new();
        let mut leaks = Vec::new();
        for prod in &state.products {
            match state
                .product_projections
                .search_index
                .iter()
                .find(|d| d.product_id == prod.product_id)
            {
                None => missing.push(prod.product_id.clone()),
                Some(doc) if doc.source_version != prod.version => {
                    stale.push(prod.product_id.clone())
                }
                Some(doc)
                    if doc.publish_state == PublishState::Published
                        && prod.publish_state != PublishState::Published =>
                {
                    leaks.push(prod.product_id.clone())
                }
                _ => {}
            }
        }
        let repaired_count = missing.len() + stale.len() + leaks.len();
        let products_clone = state.products.clone();
        for prod in products_clone {
            let avail: i64 = state
                .inventory
                .iter()
                .filter(|l| l.product_id == prod.product_id)
                .map(InventoryLevel::available)
                .sum();
            Self::sync_search_projection_doc(&mut state, &prod, avail);
        }
        let proj = state.product_projections.clone();
        self.save_state(slug, state)?;
        Ok(ReconcileReport {
            missing_in_projection: missing,
            stale_in_projection: stale,
            unpublished_leaks: leaks,
            repaired_count,
            projections: proj,
        })
    }
}
