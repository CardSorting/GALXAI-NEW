// [LAYER: INFRASTRUCTURE]
//! Commission 18 Product Administration, Draft Versioning, Publications,
//! Variants/Slugs, Typed Relationships, and Resumable Staged Imports.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    AuditOutcome, ChangeProductSlugRequest, CmsPermission, CmsProduct, ConfigureVariantsRequest,
    FabricError, InventoryLevel, ProductContent, ProductDomainEvent, ProductEventKind,
    ProductLifecycleStatus, ProductPublicationVersion, PublishProductRequest, PublishState,
    RollbackProductRequest, SearchProjectionDoc, SkuMappingHistory, SlugHistoryEntry,
    UpdateProductDraftRequest,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

const MAX_PRODUCT_EVENTS: usize = 2000;

impl CmsOpsStore {
    pub(crate) fn emit_product_event(
        state: &mut crate::domain::types::OpsSiteState,
        kind: ProductEventKind,
        product_id: &str,
        entity_version: u32,
        summary: String,
    ) {
        let next_seq = state.product_events.first().map(|e| e.seq + 1).unwrap_or(1);
        state.product_events.insert(
            0,
            ProductDomainEvent {
                event_id: format!("pevt_{}", Uuid::new_v4().simple()),
                seq: next_seq,
                kind,
                product_id: product_id.to_string(),
                entity_version,
                summary,
                correlation_id: format!("corr_{}", Uuid::new_v4().simple()),
                created_at: Utc::now(),
            },
        );
        if state.product_events.len() > MAX_PRODUCT_EVENTS {
            state.product_events.truncate(MAX_PRODUCT_EVENTS);
        }
    }

    pub(crate) fn sync_search_projection_doc(
        state: &mut crate::domain::types::OpsSiteState,
        prod: &CmsProduct,
        avail_override: i64,
    ) {
        let now = Utc::now();
        let snap = prod.published_snapshot.as_ref();
        let title = snap
            .map(|s| s.content.title.clone())
            .unwrap_or_else(|| prod.title.clone());
        let slug = snap
            .map(|s| s.slug.clone())
            .unwrap_or_else(|| prod.slug.clone());
        let price = snap.map(|s| s.price_cents).unwrap_or(prod.price_cents);
        let currency = snap
            .map(|s| s.currency.clone())
            .unwrap_or_else(|| prod.currency.clone());
        let doc = SearchProjectionDoc {
            product_id: prod.product_id.clone(),
            slug,
            title,
            category: prod.category.clone(),
            price_cents: price,
            currency,
            publish_state: prod.publish_state,
            storefront_visibility: prod.storefront_visibility.clone(),
            available_qty: avail_override,
            source_version: prod.version,
            updated_at: now,
        };
        if let Some(existing) = state
            .product_projections
            .search_index
            .iter_mut()
            .find(|d| d.product_id == prod.product_id)
        {
            *existing = doc;
        } else {
            state.product_projections.search_index.push(doc);
        }
        state.product_projections.source_version = state.state_version.saturating_add(1);
        state.product_projections.last_event_seq =
            state.product_events.first().map(|e| e.seq).unwrap_or(0);
    }

    pub(crate) fn sync_search_projection_for_product(
        state: &mut crate::domain::types::OpsSiteState,
        product_id: &str,
    ) {
        if let Some(prod) = state
            .products
            .iter()
            .find(|p| p.product_id == product_id)
            .cloned()
        {
            let total_avail: i64 = if !prod.active || prod.publish_state == PublishState::Retired {
                0
            } else {
                state
                    .inventory
                    .iter()
                    .filter(|l| l.product_id == product_id)
                    .map(InventoryLevel::available)
                    .sum()
            };
            Self::sync_search_projection_doc(state, &prod, total_avail);
        }
    }

    pub(crate) fn update_product_draft_impl(
        &self,
        slug: &str,
        token: &str,
        req: UpdateProductDraftRequest,
    ) -> Result<CmsProduct, FabricError> {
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
            "catalog.update_draft",
            "product",
            Some(&req.product_id),
            CmsPermission::CatalogWrite,
        )?;
        if let Some(defs) = req.attribute_definitions {
            state.attribute_definitions = defs;
        }
        let Some(idx) = state
            .products
            .iter()
            .position(|p| p.product_id == req.product_id)
        else {
            return Err(FabricError::NotFound("product not found".to_string()));
        };
        if state.products[idx].version != req.expected_version {
            return Err(FabricError::Conflict(format!(
                "stale product version (expected {}, actual {})",
                req.expected_version, state.products[idx].version
            )));
        }
        if let Some(ref content) = req.content {
            let safe_html =
                crate::domain::types::sanitize_rich_text_html(&content.description_html)?;
            for m in &content.media {
                crate::domain::types::validate_product_media_url(&m.url)?;
            }
            let mut next_content = content.clone();
            next_content.description_html = safe_html;
            state.products[idx].draft_content = Some(next_content);
            // Draft edits do NOT overwrite published_snapshot.
        }
        if let Some(price) = req.price_cents {
            if price < 0 {
                return Err(FabricError::BadRequest(
                    "price_cents must be non-negative".to_string(),
                ));
            }
            if state.products[idx].price_cents != price {
                state.products[idx].price_cents = price;
                let pid = state.products[idx].product_id.clone();
                let ver = state.products[idx].version + 1;
                Self::emit_product_event(
                    &mut state,
                    ProductEventKind::ProductPriceChanged,
                    &pid,
                    ver,
                    format!("Updated price to {price} cents"),
                );
            }
        }
        if let Some(curr) = req.currency {
            state.products[idx].currency = curr.trim().to_ascii_uppercase();
        }
        if let Some(cat) = req.category {
            state.products[idx].category = cat.trim().to_string();
        }
        if let Some(vis) = req.storefront_visibility {
            state.products[idx].storefront_visibility = vis;
        }
        if let Some(pbs) = req.price_books {
            for pb in &pbs {
                if pb.unit_price_cents < 0 {
                    return Err(FabricError::BadRequest(
                        "price book unit_price_cents must be non-negative".to_string(),
                    ));
                }
            }
            state.products[idx].price_books = pbs;
        }
        if let Some(cfg) = req.config_schema {
            state.products[idx].config_schema = Some(cfg);
        }
        if let Some(owner) = req.field_owner {
            state.products[idx]
                .field_owners
                .insert("content".to_string(), owner);
        }
        state.product_projections.dirty = true;
        state.products[idx].version = state.products[idx].version.saturating_add(1);
        state.products[idx].draft_version = state.products[idx].version;
        let out = state.products[idx].clone();
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductDraftUpdated,
            &out.product_id,
            out.version,
            format!("Draft updated to v{}", out.version),
        );
        Self::push_audit(
            &mut state,
            Some(&actor),
            "catalog.update_draft",
            "product",
            Some(&out.product_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn configure_variants_impl(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: ConfigureVariantsRequest,
    ) -> Result<CmsProduct, FabricError> {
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
            "catalog.configure_variants",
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
        if state.products[idx].version != req.expected_version {
            return Err(FabricError::Conflict(format!(
                "stale product version for variant configuration (expected {}, actual {})",
                req.expected_version, state.products[idx].version
            )));
        }
        let mut seen_skus = std::collections::BTreeSet::new();
        for v in &req.variants {
            let sku = v.sku.trim().to_ascii_uppercase();
            if sku.is_empty()
                || v.price_cents < 0
                || v.min_qty <= 0
                || v.max_qty.is_some_and(|mx| mx < v.min_qty)
            {
                return Err(FabricError::BadRequest(
                    "variant requires non-empty SKU, non-negative price, and valid quantity bounds"
                        .to_string(),
                ));
            }
            if !seen_skus.insert(sku.clone()) {
                return Err(FabricError::Conflict(format!(
                    "duplicate variant SKU '{sku}'"
                )));
            }
            let collision = state.products.iter().any(|p| {
                p.product_id != product_id
                    && (p.sku.eq_ignore_ascii_case(&sku)
                        || p.variants
                            .iter()
                            .any(|ov| ov.sku.eq_ignore_ascii_case(&sku)))
            });
            if collision {
                return Err(FabricError::Conflict(format!(
                    "SKU '{sku}' already assigned to another product"
                )));
            }
        }
        let now = Utc::now();
        let old_vars = state.products[idx].variants.clone();
        let mut normalized_vars = Vec::with_capacity(req.variants.len());
        for mut v in req.variants {
            v.sku = v.sku.trim().to_ascii_uppercase();
            if let Some(prev) = old_vars.iter().find(|o| o.variant_id == v.variant_id) {
                if prev.sku != v.sku {
                    state.sku_history.push(SkuMappingHistory {
                        history_id: format!("skuh_{}", Uuid::new_v4().simple()),
                        product_id: product_id.to_string(),
                        variant_id: v.variant_id.clone(),
                        old_sku: prev.sku.clone(),
                        new_sku: v.sku.clone(),
                        changed_at: now,
                        changed_by: actor.user_id.clone(),
                    });
                    v.version = prev.version.saturating_add(1);
                } else {
                    v.version = prev.version.max(v.version);
                }
            } else {
                v.version = v.version.max(1);
            }
            normalized_vars.push(v);
        }
        state.products[idx].variants = normalized_vars;
        state.products[idx].version = state.products[idx].version.saturating_add(1);
        let updated_variants = state.products[idx].variants.clone();
        if let Some(ref mut snap) = state.products[idx].published_snapshot {
            snap.variants = updated_variants;
        }
        let out = state.products[idx].clone();
        Self::sync_search_projection_for_product(&mut state, product_id);
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductVariantChanged,
            product_id,
            out.version,
            format!("Configured {} variants", out.variants.len()),
        );
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn change_product_slug_impl(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: ChangeProductSlugRequest,
    ) -> Result<CmsProduct, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "")?;
        let _actor = self.authorize_and_audit(
            slug,
            &mut state,
            token,
            "catalog.change_slug",
            "product",
            Some(product_id),
            CmsPermission::CatalogWrite,
        )?;
        let new_slug = crate::domain::types::normalize_product_slug(&req.new_slug)?;
        let sf = req
            .storefront_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("default")
            .to_string();
        if state
            .slug_registry
            .iter()
            .any(|e| e.storefront_id == sf && e.slug == new_slug && e.product_id != product_id)
        {
            return Err(FabricError::Conflict(format!(
                "slug '{new_slug}' is reserved or assigned to another product"
            )));
        }
        let Some(idx) = state
            .products
            .iter()
            .position(|p| p.product_id == product_id)
        else {
            return Err(FabricError::NotFound("product not found".to_string()));
        };
        if state.products[idx].version != req.expected_version {
            return Err(FabricError::Conflict(format!(
                "stale version on slug change (expected {}, actual {})",
                req.expected_version, state.products[idx].version
            )));
        }
        let now = Utc::now();
        for entry in state
            .slug_registry
            .iter_mut()
            .filter(|e| e.product_id == product_id && e.storefront_id == sf && e.is_canonical)
        {
            entry.is_canonical = false;
            entry.retired_at = Some(now);
        }
        if let Some(reused) = state
            .slug_registry
            .iter_mut()
            .find(|e| e.product_id == product_id && e.storefront_id == sf && e.slug == new_slug)
        {
            reused.is_canonical = true;
            reused.retired_at = None;
        } else {
            state.slug_registry.push(SlugHistoryEntry {
                slug: new_slug.clone(),
                storefront_id: sf,
                product_id: product_id.to_string(),
                is_canonical: true,
                created_at: now,
                retired_at: None,
            });
        }
        state.products[idx].slug = new_slug.clone();
        state.products[idx].version = state.products[idx].version.saturating_add(1);
        if let Some(ref mut snap) = state.products[idx].published_snapshot {
            snap.slug = new_slug.clone();
        }
        let out = state.products[idx].clone();
        let avail = state
            .inventory
            .iter()
            .filter(|l| l.product_id == product_id)
            .map(InventoryLevel::available)
            .sum();
        Self::sync_search_projection_doc(&mut state, &out, avail);
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductSlugChanged,
            product_id,
            out.version,
            format!("Slug changed to {new_slug}"),
        );
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn publish_product_impl(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: PublishProductRequest,
    ) -> Result<CmsProduct, FabricError> {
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
            "catalog.publish",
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
        if let Some(expected) = req.expected_version {
            if state.products[idx].version != expected {
                return Err(FabricError::Conflict(format!(
                    "stale version during publish (expected {}, actual {})",
                    expected, state.products[idx].version
                )));
            }
        }
        let target_state = if req.scheduled_at.is_some() {
            PublishState::Scheduled
        } else {
            PublishState::Published
        };
        if !state.products[idx]
            .publish_state
            .can_transition_to(target_state)
        {
            return Err(FabricError::Conflict(format!(
                "cannot publish product from state {:?}",
                state.products[idx].publish_state
            )));
        }
        if state.products[idx].slug.trim().is_empty() || state.products[idx].price_cents < 0 {
            return Err(FabricError::BadRequest(
                "product missing valid slug or non-negative price for publication".to_string(),
            ));
        }
        if let Some(vis) = req.storefront_visibility {
            state.products[idx].storefront_visibility = vis;
        }
        let now = Utc::now();
        let pub_ver = state.products[idx]
            .published_version
            .unwrap_or(0)
            .saturating_add(1);
        let content = state.products[idx]
            .draft_content
            .clone()
            .unwrap_or_else(|| ProductContent {
                title: state.products[idx].title.clone(),
                ..Default::default()
            });
        state.products[idx].title = content.title.clone();
        let snap = ProductPublicationVersion {
            version: pub_ver,
            slug: state.products[idx].slug.clone(),
            price_cents: state.products[idx].price_cents,
            currency: state.products[idx].currency.clone(),
            content,
            variants: state.products[idx].variants.clone(),
            category_ids: vec![state.products[idx].category.clone()],
            storefront_visibility: state.products[idx].storefront_visibility.clone(),
            scheduled_at: req.scheduled_at,
            published_at: now,
            published_by_user_id: actor.user_id,
        };
        state.products[idx].publish_state = target_state;
        state.products[idx].scheduled_publish_at = req.scheduled_at;
        state.products[idx].published_at = Some(now);
        state.products[idx].published_version = Some(pub_ver);
        state.products[idx].published_snapshot = Some(snap.clone());
        state.products[idx].publication_history.push(snap);
        state.products[idx].active = true;
        state.products[idx].status = ProductLifecycleStatus::Active;
        state.products[idx].version = state.products[idx].version.saturating_add(1);
        let out = state.products[idx].clone();
        let avail = state
            .inventory
            .iter()
            .filter(|l| l.product_id == product_id)
            .map(InventoryLevel::available)
            .sum();
        Self::sync_search_projection_doc(&mut state, &out, avail);
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductPublished,
            product_id,
            out.version,
            format!("Published version v{pub_ver}"),
        );
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn unpublish_product_impl(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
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
            "catalog.unpublish",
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
        if !state.products[idx]
            .publish_state
            .can_transition_to(PublishState::Unpublished)
        {
            return Err(FabricError::Conflict(format!(
                "cannot unpublish product in terminal state {:?}",
                state.products[idx].publish_state
            )));
        }
        state.products[idx].publish_state = PublishState::Unpublished;
        state.products[idx].version = state.products[idx].version.saturating_add(1);
        let out = state.products[idx].clone();
        let avail = state
            .inventory
            .iter()
            .filter(|l| l.product_id == product_id)
            .map(InventoryLevel::available)
            .sum();
        Self::sync_search_projection_doc(&mut state, &out, avail);
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductUnpublished,
            product_id,
            out.version,
            "Unpublished product".to_string(),
        );
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn rollback_product_impl(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: RollbackProductRequest,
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
            "catalog.rollback",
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
        if state.products[idx].publish_state == PublishState::Retired
            || state.products[idx].status == ProductLifecycleStatus::Archived
        {
            return Err(FabricError::Conflict(
                "cannot rollback a retired or archived product".to_string(),
            ));
        }
        let Some(target_snap) = state.products[idx]
            .publication_history
            .iter()
            .find(|h| h.version == req.target_version)
            .cloned()
        else {
            return Err(FabricError::NotFound(format!(
                "publication version {} not found",
                req.target_version
            )));
        };
        let rolled_slug = target_snap.slug.clone();
        if state.slug_registry.iter().any(|e| {
            e.storefront_id == "default"
                && e.slug == rolled_slug
                && e.is_canonical
                && e.product_id != product_id
        }) {
            return Err(FabricError::Conflict(format!(
                "canonical slug '{rolled_slug}' is already owned by another product"
            )));
        }
        let target_ver = target_snap.version;
        state.products[idx].title = target_snap.content.title.clone();
        state.products[idx].price_cents = target_snap.price_cents;
        state.products[idx].currency = target_snap.currency.clone();
        state.products[idx].slug = rolled_slug.clone();
        state.products[idx].variants = target_snap.variants.clone();
        state.products[idx].storefront_visibility = target_snap.storefront_visibility.clone();
        if let Some(primary_cat) = target_snap.category_ids.first() {
            state.products[idx].category = primary_cat.clone();
        }
        state.products[idx].active = true;
        state.products[idx].status = crate::domain::types::ProductLifecycleStatus::Active;
        state.products[idx].draft_content = Some(target_snap.content.clone());
        state.products[idx].published_version = Some(target_ver);
        state.products[idx].published_snapshot = Some(target_snap);
        state.products[idx].publish_state = PublishState::Published;
        state.products[idx].version = state.products[idx].version.saturating_add(1);
        let rollback_now = Utc::now();
        let mut found_canon = false;
        for entry in state
            .slug_registry
            .iter_mut()
            .filter(|e| e.product_id == product_id && e.storefront_id == "default")
        {
            if entry.slug == rolled_slug {
                entry.is_canonical = true;
                entry.retired_at = None;
                found_canon = true;
            } else {
                entry.is_canonical = false;
                if entry.retired_at.is_none() {
                    entry.retired_at = Some(rollback_now);
                }
            }
        }
        if !found_canon {
            state.slug_registry.push(SlugHistoryEntry {
                slug: rolled_slug,
                storefront_id: "default".to_string(),
                product_id: product_id.to_string(),
                is_canonical: true,
                created_at: rollback_now,
                retired_at: None,
            });
        }
        let out = state.products[idx].clone();
        Self::sync_search_projection_for_product(&mut state, product_id);
        Self::emit_product_event(
            &mut state,
            ProductEventKind::ProductPublished,
            product_id,
            out.version,
            format!("Rolled back product to v{target_ver}"),
        );
        self.save_state(slug, state)?;
        Ok(out)
    }
}
