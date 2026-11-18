// [LAYER: INFRASTRUCTURE]
//! Commission 18 Deterministic Projection Rebuild & Reconciliation for `CmsOpsStore`.

use chrono::Utc;

use crate::domain::types::{
    CmsPermission, FabricError, InventoryLevel, ProductProjectionsState, ProductRecommendationItem,
    PublishState, RecommendationsResponse, ReconcileReport, SearchProjectionDoc,
    VerificationStatus,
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
        let mut state = self.load_for_write(slug, "")?;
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
            let avail: i64 = if !prod.active
                || prod.publish_state == crate::domain::types::PublishState::Retired
            {
                0
            } else {
                state
                    .inventory
                    .iter()
                    .filter(|l| l.product_id == prod.product_id)
                    .map(InventoryLevel::available)
                    .sum()
            };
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
        let mut state = self.load_for_write(slug, "")?;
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
            let avail: i64 = if !prod.active
                || prod.publish_state == crate::domain::types::PublishState::Retired
            {
                0
            } else {
                state
                    .inventory
                    .iter()
                    .filter(|l| l.product_id == prod.product_id)
                    .map(InventoryLevel::available)
                    .sum()
            };
            match state
                .product_projections
                .search_index
                .iter()
                .find(|d| d.product_id == prod.product_id)
            {
                None => missing.push(prod.product_id.clone()),
                Some(doc) if doc.source_version != prod.version || doc.available_qty != avail => {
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
        state
            .product_projections
            .search_index
            .retain(|d| products_clone.iter().any(|p| p.product_id == d.product_id));
        for prod in products_clone {
            let avail: i64 = if !prod.active
                || prod.publish_state == crate::domain::types::PublishState::Retired
            {
                0
            } else {
                state
                    .inventory
                    .iter()
                    .filter(|l| l.product_id == prod.product_id)
                    .map(InventoryLevel::available)
                    .sum()
            };
            Self::sync_search_projection_doc(&mut state, &prod, avail);
        }
        state.product_projections.dirty = false;
        state.product_projections.source_version = state.state_version.saturating_add(1);
        state.product_projections.last_event_seq =
            state.product_events.first().map(|e| e.seq).unwrap_or(0);
        state.product_projections.rebuilt_at = Some(Utc::now());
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

    pub(crate) fn get_product_recommendations_impl(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        storefront_id: &str,
        market: &str,
    ) -> Result<RecommendationsResponse, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let now = Utc::now();
        let mut items = Vec::new();
        let mut rejected_count = 0usize;
        for rel in state
            .product_relationships
            .iter()
            .filter(|r| r.source_product_id == product_id)
        {
            if rel.verification_status != VerificationStatus::Verified
                || rel.effective_from.is_some_and(|t| t > now)
                || rel.effective_until.is_some_and(|t| t <= now)
            {
                rejected_count += 1;
                continue;
            }
            if !rel.storefront_scope.is_empty()
                && !rel
                    .storefront_scope
                    .iter()
                    .any(|s| s == storefront_id || s == "*")
            {
                rejected_count += 1;
                continue;
            }
            if !rel.market_scope.is_empty()
                && !rel
                    .market_scope
                    .iter()
                    .any(|m| m.eq_ignore_ascii_case(market) || m == "*")
            {
                rejected_count += 1;
                continue;
            }
            let Some(target) = state
                .products
                .iter()
                .find(|p| p.product_id == rel.target_product_id)
            else {
                rejected_count += 1;
                continue;
            };
            if Self::product_storefront_eligible(target, storefront_id, market, now).is_err() {
                rejected_count += 1;
                continue;
            }
            if let Some(ref tvid) = rel.target_variant_id {
                if !target
                    .variants
                    .iter()
                    .any(|v| v.variant_id == *tvid && !v.retired)
                {
                    rejected_count += 1;
                    continue;
                }
            }
            items.push(ProductRecommendationItem {
                product_id: target.product_id.clone(),
                variant_id: rel.target_variant_id.clone(),
                title: target
                    .published_snapshot
                    .as_ref()
                    .map(|s| s.content.title.clone())
                    .unwrap_or_else(|| target.title.clone()),
                slug: target.slug.clone(),
                price_cents: target
                    .published_snapshot
                    .as_ref()
                    .map(|s| s.price_cents)
                    .unwrap_or(target.price_cents),
                currency: target.currency.clone(),
                relationship_kind: rel.kind,
                source_product_id: rel.source_product_id.clone(),
                compatibility_evaluated: true,
                eligible: true,
                sponsored: rel.sponsored,
                policy_version: state.policy_version.clone(),
                storefront_id: storefront_id.to_string(),
                market: market.to_string(),
                evaluated_at: now,
            });
        }
        Ok(RecommendationsResponse {
            items,
            rejected_count,
            evaluated_at: now,
        })
    }
}
