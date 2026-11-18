// [LAYER: INFRASTRUCTURE]
//! Commission 18 Resumable Staged Catalog Imports, Field Ownership Protection,
//! Security Quarantine, and Catalog Quality Reports for `CmsOpsStore`.

use std::collections::BTreeMap;

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    CatalogFinding, CatalogFindingSeverity, CatalogImportBatch, CatalogQualityReport,
    CmsPermission, CmsProduct, CommitImportBatchRequest, FabricError, ImportBatchStatus,
    InventoryLevel, MovementKind, ProductContent, ProductEventKind, ProductPublicationVersion,
    SlugHistoryEntry, StageImportBatchRequest,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

impl CmsOpsStore {
    pub(crate) fn stage_import_batch_impl(
        &self,
        slug: &str,
        token: &str,
        req: StageImportBatchRequest,
    ) -> Result<CatalogImportBatch, FabricError> {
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
            "catalog.import_stage",
            "import_batch",
            None,
            CmsPermission::CatalogWrite,
        )?;
        if req.items.len() > 500 {
            return Err(FabricError::BadRequest(
                "import batch cannot exceed 500 items per batch".to_string(),
            ));
        }
        let now = Utc::now();
        let batch = CatalogImportBatch {
            batch_id: format!("imp_{}", Uuid::new_v4().simple()),
            source_system: Self::bounded_text(&req.source_system, "source_system", 64)?,
            transform_version: Self::bounded_text(&req.transform_version, "transform_version", 32)?,
            status: ImportBatchStatus::Validated,
            items: req.items,
            committed_external_ids: Vec::new(),
            errors: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        state.import_batches.insert(0, batch.clone());
        if state.import_batches.len() > 50 {
            state.import_batches.truncate(50);
        }
        self.save_state(slug, state)?;
        Ok(batch)
    }

    pub(crate) fn commit_import_batch_impl(
        &self,
        slug: &str,
        token: &str,
        batch_id: &str,
        req: CommitImportBatchRequest,
    ) -> Result<CatalogImportBatch, FabricError> {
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
            "catalog.import_commit",
            "import_batch",
            Some(batch_id),
            CmsPermission::CatalogWrite,
        )?;
        let Some(b_idx) = state
            .import_batches
            .iter()
            .position(|b| b.batch_id == batch_id)
        else {
            return Err(FabricError::NotFound("import batch not found".to_string()));
        };
        let batch_snap = state.import_batches[b_idx].clone();
        if batch_snap.status == ImportBatchStatus::Committed {
            return Ok(batch_snap);
        }
        let mut committed_ids = batch_snap.committed_external_ids.clone();
        let mut errors = Vec::new();
        let now = Utc::now();
        let mut interrupted = false;
        let record_finding = |state: &mut crate::domain::types::OpsSiteState,
                              ext_id: &str,
                              category: &str,
                              msg: &str| {
            if !state
                .catalog_findings
                .iter()
                .any(|f| f.product_id == ext_id && f.category == category)
            {
                state.catalog_findings.push(CatalogFinding {
                    finding_id: format!("find_{}", Uuid::new_v4().simple()),
                    product_id: ext_id.to_string(),
                    severity: CatalogFindingSeverity::Critical,
                    category: category.to_string(),
                    message: msg.to_string(),
                    owner: actor.user_id.clone(),
                    waiver_until: None,
                });
            }
        };
        for (i, item) in batch_snap.items.iter().enumerate() {
            if committed_ids.iter().any(|id| id == &item.external_id) {
                continue;
            }
            if req.fail_after_index.is_some_and(|cap| i >= cap) {
                interrupted = true;
                errors.push(format!("Simulated interruption before item index {i}"));
                break;
            }
            let sku: String = item
                .sku
                .trim()
                .to_ascii_uppercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .take(64)
                .collect();
            let title_clean = item.title.trim();
            if sku.is_empty() || title_clean.is_empty() {
                let msg = "imported item requires non-empty SKU and title";
                errors.push(format!("{}: {msg}", item.external_id));
                record_finding(
                    &mut state,
                    &item.external_id,
                    "invalid_import_metadata",
                    msg,
                );
                continue;
            }
            if item.description_html.len() > 65_536 {
                let msg = "description_html exceeds 65536 byte import limit";
                errors.push(format!("{}: {msg}", item.external_id));
                record_finding(&mut state, &item.external_id, "unsafe_import_content", msg);
                continue;
            }
            let safe_html =
                match crate::domain::types::sanitize_rich_text_html(&item.description_html) {
                    Ok(clean) => clean,
                    Err(e) => {
                        let msg = e.to_string();
                        errors.push(format!("{}: {msg}", item.external_id));
                        record_finding(
                            &mut state,
                            &item.external_id,
                            "unsafe_import_content",
                            &msg,
                        );
                        continue;
                    }
                };
            if let Some(p_idx) = state
                .products
                .iter()
                .position(|p| p.sku.eq_ignore_ascii_case(&sku))
            {
                let content_protected = req.respect_existing_field_owners
                    && state.products[p_idx]
                        .field_owners
                        .get("content")
                        .is_some_and(|owner| owner != &batch_snap.source_system);
                let price_protected = req.respect_existing_field_owners
                    && state.products[p_idx]
                        .field_owners
                        .get("price")
                        .is_some_and(|owner| owner != &batch_snap.source_system);
                if !content_protected {
                    state.products[p_idx].title = title_clean.to_string();
                    if let Some(ref mut dc) = state.products[p_idx].draft_content {
                        dc.title = title_clean.to_string();
                        dc.description_html = safe_html.clone();
                    }
                    if let Some(ref mut snap) = state.products[p_idx].published_snapshot {
                        snap.content.title = title_clean.to_string();
                        snap.content.description_html = safe_html.clone();
                    }
                }
                if !price_protected {
                    state.products[p_idx].price_cents = item.price_cents.max(0);
                    if let Some(ref mut snap) = state.products[p_idx].published_snapshot {
                        snap.price_cents = item.price_cents.max(0);
                    }
                }
                state.products[p_idx].version = state.products[p_idx].version.saturating_add(1);
                let updated_prod = state.products[p_idx].clone();
                let avail: i64 = state
                    .inventory
                    .iter()
                    .filter(|l| l.product_id == updated_prod.product_id)
                    .map(InventoryLevel::available)
                    .sum();
                Self::sync_search_projection_doc(&mut state, &updated_prod, avail);
                Self::emit_product_event(
                    &mut state,
                    ProductEventKind::ProductDraftUpdated,
                    &updated_prod.product_id,
                    updated_prod.version,
                    format!("Imported update from {}", batch_snap.source_system),
                );
            } else {
                let raw_slug = item.slug.as_deref().unwrap_or(title_clean);
                let base_slug = crate::domain::types::normalize_product_slug(raw_slug)
                    .or_else(|_| {
                        crate::domain::types::normalize_product_slug(&format!("item-{sku}"))
                    })
                    .unwrap_or_else(|_| "imported-item".to_string());
                let mut prod_slug = base_slug.clone();
                if state
                    .slug_registry
                    .iter()
                    .any(|e| e.storefront_id == "default" && e.slug == prod_slug)
                {
                    let sku_suffix = format!("-{}", sku.to_ascii_lowercase().replace('_', "-"));
                    let cand = format!("{base_slug}{sku_suffix}");
                    if !state
                        .slug_registry
                        .iter()
                        .any(|e| e.storefront_id == "default" && e.slug == cand)
                    {
                        prod_slug = cand;
                    } else {
                        let mut n = 2usize;
                        while state.slug_registry.iter().any(|e| {
                            e.storefront_id == "default" && e.slug == format!("{base_slug}-{n}")
                        }) {
                            n += 1;
                        }
                        prod_slug = format!("{base_slug}-{n}");
                    }
                }
                let pid = format!("prod_{}", Uuid::new_v4().simple());
                let content = ProductContent {
                    title: title_clean.to_string(),
                    description_html: safe_html,
                    seo_title: title_clean.to_string(),
                    ..Default::default()
                };
                let cat = item
                    .category
                    .clone()
                    .unwrap_or_else(|| "Imported".to_string());
                let snap = ProductPublicationVersion {
                    version: 1,
                    slug: prod_slug.clone(),
                    price_cents: item.price_cents.max(0),
                    currency: "USD".to_string(),
                    content: content.clone(),
                    variants: Vec::new(),
                    category_ids: vec![cat.clone()],
                    storefront_visibility: BTreeMap::new(),
                    scheduled_at: None,
                    published_at: now,
                    published_by_user_id: actor.user_id.clone(),
                };
                let mut prod = CmsProduct {
                    product_id: pid.clone(),
                    sku: sku.clone(),
                    title: title_clean.to_string(),
                    category: cat,
                    price_cents: item.price_cents.max(0),
                    slug: prod_slug.clone(),
                    published_at: Some(now),
                    created_at: now,
                    draft_content: Some(content),
                    published_snapshot: Some(snap.clone()),
                    publication_history: vec![snap],
                    ..Default::default()
                };
                prod.field_owners.insert(
                    "import_source".to_string(),
                    batch_snap.source_system.clone(),
                );
                state.slug_registry.push(SlugHistoryEntry {
                    slug: prod_slug,
                    storefront_id: "default".to_string(),
                    product_id: pid.clone(),
                    is_canonical: true,
                    created_at: now,
                    retired_at: None,
                });
                state.inventory.push(InventoryLevel {
                    product_id: pid.clone(),
                    warehouse_id: "wh_primary".to_string(),
                    on_hand: item.initial_stock.max(0),
                    reserved: 0,
                    committed: 0,
                    damaged: 0,
                    quarantined: 0,
                    in_transit: 0,
                    updated_at: now,
                });
                if item.initial_stock > 0 {
                    Self::push_movement(
                        &mut state,
                        &pid,
                        "wh_primary",
                        MovementKind::Restock,
                        item.initial_stock,
                        Some(batch_id.to_string()),
                        "Staged import stock".to_string(),
                        &actor.user_id,
                    );
                }
                Self::sync_search_projection_doc(&mut state, &prod, item.initial_stock.max(0));
                Self::emit_product_event(
                    &mut state,
                    ProductEventKind::ProductPublished,
                    &pid,
                    1,
                    format!("Imported new product from {}", batch_snap.source_system),
                );
                state.products.push(prod);
            }
            committed_ids.push(item.external_id.clone());
        }
        state.import_batches[b_idx].committed_external_ids = committed_ids;
        state.import_batches[b_idx].errors = errors;
        state.import_batches[b_idx].status =
            if interrupted || !state.import_batches[b_idx].errors.is_empty() {
                ImportBatchStatus::PartialFailed
            } else {
                ImportBatchStatus::Committed
            };
        state.import_batches[b_idx].updated_at = now;
        let out = state.import_batches[b_idx].clone();
        self.save_state(slug, state)?;
        Ok(out)
    }

    pub(crate) fn get_catalog_quality_impl(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<CatalogQualityReport, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let mut state = self.load_for_write(slug, "")?;
        let _ = self.authorize_and_audit(
            slug,
            &mut state,
            token,
            "catalog.quality.read",
            "catalog",
            None,
            CmsPermission::CatalogRead,
        )?;
        Ok(CatalogQualityReport {
            findings: state.catalog_findings,
            projections: state.product_projections,
            events_count: state.product_events.len(),
        })
    }
}
