// [LAYER: INFRASTRUCTURE]
//! Commission 18 Product Retirement, Merging & Relationships for `CmsOpsStore`.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    CmsPermission, CmsProduct, CreateRelationshipRequest, FabricError, MergeProductsRequest,
    ProductEventKind, ProductLifecycleStatus, ProductRelationship, PublishState,
    RetireProductRequest, VerificationStatus,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

impl CmsOpsStore {
    pub(crate) fn retire_product_impl(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: RetireProductRequest,
    ) -> Result<CmsProduct, FabricError> {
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
            "catalog.retire",
            "product",
            Some(product_id),
            CmsPermission::CatalogWrite,
        )?;
        let Some(idx) = state
            .products
            .iter()
            .position(|p| p.product_id == product_id)
        else {
            return Err(FabricError::NotFound("product not found".to_string()));
        };
        if let Some(ref repl_id) = req.replacement_product_id {
            if repl_id == product_id {
                return Err(FabricError::BadRequest(
                    "replacement_product_id cannot reference the retiring product itself"
                        .to_string(),
                ));
            }
            let Some(repl_prod) = state.products.iter().find(|p| p.product_id == *repl_id) else {
                return Err(FabricError::NotFound(
                    "replacement product not found".to_string(),
                ));
            };
            if repl_prod.publish_state == PublishState::Retired || !repl_prod.active {
                return Err(FabricError::Conflict(
                    "cannot retire into a retired or inactive replacement product".to_string(),
                ));
            }
            let mut cursor = repl_prod.retired_into_product_id.as_deref();
            for _ in 0..=state.products.len() {
                let Some(next_id) = cursor else { break };
                if next_id == product_id {
                    return Err(FabricError::BadRequest(
                        "replacement_product_id creates a retirement redirect cycle".to_string(),
                    ));
                }
                cursor = state
                    .products
                    .iter()
                    .find(|p| p.product_id == next_id)
                    .and_then(|p| p.retired_into_product_id.as_deref());
            }
        }
        state.products[idx].publish_state = PublishState::Retired;
        state.products[idx].status = ProductLifecycleStatus::Archived;
        state.products[idx].active = false;
        state.products[idx].retired_into_product_id = req.replacement_product_id;
        state.products[idx].version = state.products[idx].version.saturating_add(1);
        let out = state.products[idx].clone();
        Self::sync_search_projection_doc(&mut state, &out, 0);
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductRetired,
            product_id,
            out.version,
            format!("Retired product: {}", req.reason),
        );
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn merge_products_impl(
        &self,
        slug: &str,
        token: &str,
        req: MergeProductsRequest,
    ) -> Result<CmsProduct, FabricError> {
        if req.source_product_id == req.target_product_id {
            return Err(FabricError::BadRequest(
                "cannot merge product into itself".to_string(),
            ));
        }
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
            "catalog.merge",
            "product",
            Some(&req.source_product_id),
            CmsPermission::CatalogWrite,
        )?;
        let Some(src_idx) = state
            .products
            .iter()
            .position(|p| p.product_id == req.source_product_id)
        else {
            return Err(FabricError::NotFound(
                "source product not found".to_string(),
            ));
        };
        let Some(target_prod) = state
            .products
            .iter()
            .find(|p| p.product_id == req.target_product_id)
            .cloned()
        else {
            return Err(FabricError::NotFound(
                "target product not found".to_string(),
            ));
        };
        if target_prod.publish_state == PublishState::Retired || !target_prod.active {
            return Err(FabricError::Conflict(
                "cannot merge into a retired or inactive target product".to_string(),
            ));
        }
        state.products[src_idx].publish_state = PublishState::Retired;
        state.products[src_idx].status = ProductLifecycleStatus::Archived;
        state.products[src_idx].active = false;
        state.products[src_idx].retired_into_product_id = Some(req.target_product_id.clone());
        state.products[src_idx].version = state.products[src_idx].version.saturating_add(1);
        let retired_src = state.products[src_idx].clone();
        Self::sync_search_projection_doc(&mut state, &retired_src, 0);
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductRetired,
            &req.source_product_id,
            retired_src.version,
            format!("Merged into {}", req.target_product_id),
        );
        for entry in state
            .slug_registry
            .iter_mut()
            .filter(|e| e.product_id == req.source_product_id)
        {
            entry.product_id = req.target_product_id.clone();
            entry.is_canonical = false;
        }
        self.save_state(slug, state)?;
        Ok(target_prod)
    }

    pub(crate) fn create_product_relationship_impl(
        &self,
        slug: &str,
        token: &str,
        req: CreateRelationshipRequest,
    ) -> Result<ProductRelationship, FabricError> {
        if req.source_product_id == req.target_product_id {
            return Err(FabricError::BadRequest(
                "product relationship cannot self-reference".to_string(),
            ));
        }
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
            "catalog.create_relationship",
            "product",
            Some(&req.source_product_id),
            CmsPermission::CatalogWrite,
        )?;
        let Some(target_prod) = state
            .products
            .iter()
            .find(|p| p.product_id == req.target_product_id)
        else {
            return Err(FabricError::NotFound(
                "source or target product not found".to_string(),
            ));
        };
        if !state
            .products
            .iter()
            .any(|p| p.product_id == req.source_product_id)
        {
            return Err(FabricError::NotFound(
                "source or target product not found".to_string(),
            ));
        }
        if target_prod.publish_state == PublishState::Retired {
            return Err(FabricError::Conflict(
                "cannot link relationship to a retired target product".to_string(),
            ));
        }
        if matches!(
            req.kind,
            crate::domain::types::ProductRelationshipKind::Upgrade
                | crate::domain::types::ProductRelationshipKind::Alternative
                | crate::domain::types::ProductRelationshipKind::UpSell
        ) && state.product_relationships.iter().any(|r| {
            r.kind == req.kind
                && r.source_product_id == req.target_product_id
                && r.target_product_id == req.source_product_id
        }) {
            return Err(FabricError::BadRequest(
                "directional product relationship creates a cycle".to_string(),
            ));
        }
        let rel = ProductRelationship {
            rel_id: format!("rel_{}", Uuid::new_v4().simple()),
            source_product_id: req.source_product_id,
            target_product_id: req.target_product_id,
            source_variant_id: req.source_variant_id,
            target_variant_id: req.target_variant_id,
            kind: req.kind,
            storefront_scope: req.storefront_scope,
            market_scope: req.market_scope,
            effective_from: req.effective_from,
            effective_until: req.effective_until,
            compatibility_conditions: req.compatibility_conditions,
            evidence: Self::bounded_text(&req.evidence, "relationship evidence", 500)?,
            verification_status: req
                .verification_status
                .unwrap_or(VerificationStatus::Verified),
            sponsored: req.sponsored,
            editorial_owner: Some(actor.user_id),
            version: 1,
            updated_at: Utc::now(),
        };
        state.product_relationships.push(rel.clone());
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductRelationshipChanged,
            &rel.source_product_id,
            1,
            format!("Linked {:?} -> {}", rel.kind, rel.target_product_id),
        );
        self.save_state(slug, state)?;
        Ok(rel)
    }
}
