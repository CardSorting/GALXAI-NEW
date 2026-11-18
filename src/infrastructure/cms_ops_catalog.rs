// [LAYER: INFRASTRUCTURE]
//! Relationships, Customers, Suppliers, Catalog, and Inventory handlers for `CmsOpsStore`.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    normalize_email, validate_display_name, AccountKind, AdjustInventoryRequest, AuditOutcome,
    CmsCustomer, CmsOrder, CmsPermission, CmsProduct, CmsSupplier, CreateCustomerRequest,
    CreateProductRequest, CreateSupplierRequest, CustomerDetailView, FabricError, InventoryLevel,
    MovementKind, OpsSiteState,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

impl CmsOpsStore {
    pub(crate) fn create_customer_impl(
        &self,
        slug: &str,
        token: &str,
        req: CreateCustomerRequest,
    ) -> Result<CmsCustomer, FabricError> {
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
            "customers.create",
            "customer",
            None,
            CmsPermission::CustomersWrite,
        )?;
        let email = normalize_email(&req.email)?;
        let name = validate_display_name(&req.name)?;
        if state.customers.iter().any(|c| c.email == email) {
            return Err(FabricError::Conflict(format!(
                "customer '{email}' already exists"
            )));
        }
        let notes: Vec<String> = match req.note {
            Some(n) if !n.trim().is_empty() => {
                vec![Self::bounded_text(&n, "customer note", 1000)?]
            }
            _ => Vec::new(),
        };
        let segment = req
            .segment
            .map(|s| {
                s.trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(64)
                    .collect::<String>()
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Standard".to_string());
        let now = Utc::now();
        let customer = CmsCustomer {
            customer_id: format!("cust_{}", Uuid::new_v4().simple()),
            user_id: state
                .users
                .iter()
                .find(|u| u.email == email && u.account_kind == AccountKind::Customer)
                .map(|u| u.user_id.clone()),
            email,
            name,
            segment,
            status: "active".to_string(),
            addresses: req.address.into_iter().collect(),
            internal_notes: notes,
            created_at: now,
            updated_at: now,
        };
        state.customers.push(customer.clone());
        Self::push_activity(
            &mut state,
            "customer",
            &customer.customer_id,
            format!("Customer {} created", customer.name),
            Some(&actor.user_id),
        );
        Self::push_audit(
            &mut state,
            Some(&actor),
            "customers.create",
            "customer",
            Some(&customer.customer_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(customer)
    }

    pub(crate) fn get_customer_detail_impl(
        &self,
        slug: &str,
        token: &str,
        customer_id: &str,
    ) -> Result<CustomerDetailView, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let mut state = self.load_for_write(slug, "")?;
        let actor = Self::resolve_session_user(&state, token)?;
        if actor.account_kind == AccountKind::Customer {
            if actor.customer_id.as_deref() != Some(customer_id) {
                Self::push_audit(
                    &mut state,
                    Some(&actor),
                    "customers.detail.read",
                    "customer",
                    Some(customer_id),
                    AuditOutcome::Denied,
                    Some("customers can only view their own profile".to_string()),
                );
                let _ = self.save_state(slug, state);
                return Err(FabricError::Forbidden(
                    "customers can only view their own profile".to_string(),
                ));
            }
        } else {
            self.authorize_and_audit(
                slug,
                &mut state,
                token,
                "customers.detail.read",
                "customer",
                Some(customer_id),
                CmsPermission::CustomersRead,
            )?;
        }

        let mut customer = state
            .customers
            .iter()
            .find(|c| c.customer_id == customer_id)
            .cloned()
            .ok_or_else(|| FabricError::NotFound("customer not found".to_string()))?;
        if actor.account_kind == AccountKind::Customer {
            customer.internal_notes.clear();
        }
        let orders: Vec<CmsOrder> = state
            .orders
            .iter()
            .filter(|o| o.customer_id == customer_id)
            .cloned()
            .collect();
        let order_ids: Vec<&str> = orders.iter().map(|o| o.order_id.as_str()).collect();
        let payments = state
            .payments
            .iter()
            .filter(|p| p.customer_id == customer_id)
            .cloned()
            .collect();
        let refunds = state
            .refunds
            .iter()
            .filter(|r| order_ids.contains(&r.order_id.as_str()))
            .cloned()
            .collect();
        let shipments = state
            .shipments
            .iter()
            .filter(|s| s.customer_id == customer_id)
            .cloned()
            .collect();
        let tickets = state
            .tickets
            .iter()
            .filter(|t| t.customer_id == customer_id)
            .map(|t| {
                if actor.account_kind == AccountKind::Customer {
                    t.customer_visible_clone()
                } else {
                    t.clone()
                }
            })
            .collect();
        let returns = state
            .returns
            .iter()
            .filter(|r| r.customer_id == customer_id)
            .cloned()
            .collect();

        Ok(CustomerDetailView {
            customer,
            orders,
            payments,
            refunds,
            shipments,
            tickets,
            returns,
        })
    }

    pub(crate) fn create_supplier_impl(
        &self,
        slug: &str,
        token: &str,
        req: CreateSupplierRequest,
    ) -> Result<CmsSupplier, FabricError> {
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
            "suppliers.create",
            "supplier",
            None,
            CmsPermission::CatalogWrite,
        )?;
        let contact_email = normalize_email(&req.contact_email)?;
        let name = validate_display_name(&req.name)?;
        if state
            .suppliers
            .iter()
            .any(|s| s.contact_email == contact_email)
        {
            return Err(FabricError::Conflict(format!(
                "supplier '{contact_email}' already exists"
            )));
        }
        let sup = CmsSupplier {
            supplier_id: format!("sup_{}", Uuid::new_v4().simple()),
            name,
            contact_email,
            lead_time_days: req.lead_time_days.unwrap_or(5).clamp(1, 365),
            created_at: Utc::now(),
        };
        state.suppliers.push(sup.clone());
        Self::push_audit(
            &mut state,
            Some(&actor),
            "suppliers.create",
            "supplier",
            Some(&sup.supplier_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(sup)
    }

    pub(crate) fn create_product_impl(
        &self,
        slug: &str,
        token: &str,
        req: CreateProductRequest,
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
            "catalog.create_product",
            "product",
            None,
            CmsPermission::CatalogWrite,
        )?;
        let sku: String = req
            .sku
            .trim()
            .to_ascii_uppercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(64)
            .collect();
        if sku.is_empty() || req.price_cents < 0 {
            return Err(FabricError::BadRequest(
                "valid alphanumeric sku and non-negative price_cents required".to_string(),
            ));
        }
        if state.products.iter().any(|p| {
            p.sku.eq_ignore_ascii_case(&sku)
                || p.variants
                    .iter()
                    .any(|ov| ov.sku.eq_ignore_ascii_case(&sku))
        }) {
            return Err(FabricError::Conflict(format!("SKU '{sku}' already exists")));
        }
        if let Some(ref sup_id) = req.supplier_id {
            if !sup_id.trim().is_empty()
                && !state.suppliers.iter().any(|s| s.supplier_id == *sup_id)
            {
                return Err(FabricError::NotFound("supplier not found".to_string()));
            }
        }
        let now = Utc::now();
        let title = validate_display_name(&req.title)?;
        let raw_slug = req
            .slug
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&title);
        let prod_slug = crate::domain::types::normalize_product_slug(raw_slug)?;
        if state
            .slug_registry
            .iter()
            .any(|e| e.storefront_id == "default" && e.slug == prod_slug)
        {
            return Err(FabricError::Conflict(format!(
                "product slug '{prod_slug}' is already in use"
            )));
        }
        let desc_html = crate::domain::types::sanitize_rich_text_html(
            req.description_html.as_deref().unwrap_or(""),
        )?;
        for m in &req.media {
            crate::domain::types::validate_product_media_url(&m.url)?;
        }
        for pb in &req.price_books {
            if pb.unit_price_cents < 0 {
                return Err(FabricError::BadRequest(
                    "price book unit_price_cents must be non-negative".to_string(),
                ));
            }
        }
        let mut seen_skus = std::collections::BTreeSet::new();
        seen_skus.insert(sku.clone());
        for v in &req.variants {
            let v_sku = v.sku.trim().to_ascii_uppercase();
            if v_sku.is_empty()
                || v.price_cents < 0
                || v.min_qty <= 0
                || v.max_qty.is_some_and(|mx| mx < v.min_qty)
            {
                return Err(FabricError::BadRequest(
                    "variant requires non-empty SKU, non-negative price, and valid quantity bounds"
                        .to_string(),
                ));
            }
            if !seen_skus.insert(v_sku.clone()) {
                return Err(FabricError::Conflict(format!("duplicate SKU '{v_sku}'")));
            }
            if state.products.iter().any(|p| {
                p.sku.eq_ignore_ascii_case(&v_sku)
                    || p.variants
                        .iter()
                        .any(|ov| ov.sku.eq_ignore_ascii_case(&v_sku))
            }) {
                return Err(FabricError::Conflict(format!(
                    "SKU '{v_sku}' already exists"
                )));
            }
        }
        let status = req
            .status
            .unwrap_or(crate::domain::types::ProductLifecycleStatus::Active);
        let pub_state = req.publish_state.unwrap_or(match status {
            crate::domain::types::ProductLifecycleStatus::Draft => {
                crate::domain::types::PublishState::Draft
            }
            crate::domain::types::ProductLifecycleStatus::Active => {
                crate::domain::types::PublishState::Published
            }
            crate::domain::types::ProductLifecycleStatus::Archived => {
                crate::domain::types::PublishState::Retired
            }
        });
        let category = req
            .category
            .map(|c| c.trim().chars().take(64).collect::<String>())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| "General".to_string());
        let currency = req
            .currency
            .map(|c| c.trim().to_ascii_uppercase())
            .filter(|c| c.len() == 3)
            .unwrap_or_else(|| "USD".to_string());
        let draft_content = crate::domain::types::ProductContent {
            title: title.clone(),
            description_html: desc_html,
            seo_title: title.clone(),
            seo_description: String::new(),
            media: req.media,
            attributes: Vec::new(),
        };
        let sf_vis = req.storefront_visibility.unwrap_or_default();
        let prod_id = format!("prod_{}", Uuid::new_v4().simple());
        let initial_snap =
            (pub_state == crate::domain::types::PublishState::Published).then(|| {
                crate::domain::types::ProductPublicationVersion {
                    version: 1,
                    slug: prod_slug.clone(),
                    price_cents: req.price_cents,
                    currency: currency.clone(),
                    content: draft_content.clone(),
                    variants: req.variants.clone(),
                    category_ids: vec![category.clone()],
                    storefront_visibility: sf_vis.clone(),
                    scheduled_at: None,
                    published_at: now,
                    published_by_user_id: actor.user_id.clone(),
                }
            });
        let prod = CmsProduct {
            product_id: prod_id.clone(),
            sku,
            title,
            category,
            price_cents: req.price_cents,
            currency,
            active: status == crate::domain::types::ProductLifecycleStatus::Active,
            status,
            variants: req.variants,
            supplier_id: req.supplier_id.filter(|s| !s.trim().is_empty()),
            created_at: now,
            slug: prod_slug.clone(),
            version: 1,
            draft_version: 1,
            published_version: initial_snap.as_ref().map(|s| s.version),
            publish_state: pub_state,
            published_at: initial_snap.as_ref().map(|_| now),
            draft_content: Some(draft_content),
            publication_history: initial_snap.iter().cloned().collect(),
            published_snapshot: initial_snap,
            storefront_visibility: sf_vis,
            price_books: req.price_books,
            config_schema: req.config_schema,
            ..Default::default()
        };
        state
            .slug_registry
            .push(crate::domain::types::SlugHistoryEntry {
                slug: prod_slug,
                storefront_id: "default".to_string(),
                product_id: prod_id,
                is_canonical: true,
                created_at: now,
                retired_at: None,
            });
        let wh_id = state
            .warehouses
            .first()
            .map(|w| w.warehouse_id.clone())
            .unwrap_or_else(|| "wh_primary".to_string());
        let initial_qty = req.initial_stock.unwrap_or(0).max(0);
        state.inventory.push(InventoryLevel {
            product_id: prod.product_id.clone(),
            warehouse_id: wh_id.clone(),
            on_hand: initial_qty,
            reserved: 0,
            committed: 0,
            damaged: 0,
            quarantined: 0,
            in_transit: 0,
            updated_at: now,
        });
        if initial_qty > 0 {
            Self::push_movement(
                &mut state,
                &prod.product_id,
                &wh_id,
                MovementKind::Restock,
                initial_qty,
                None,
                "Initial stock".to_string(),
                &actor.user_id,
            );
        }
        state.products.push(prod.clone());
        Self::sync_search_projection_doc(&mut state, &prod, initial_qty);
        Self::emit_product_event(
            &mut state,
            crate::domain::types::ProductEventKind::ProductCreated,
            &prod.product_id,
            prod.version,
            format!("Created product {}", prod.sku),
        );
        Self::push_audit(
            &mut state,
            Some(&actor),
            "catalog.create_product",
            "product",
            Some(&prod.product_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(prod)
    }

    pub(crate) fn adjust_inventory_impl(
        &self,
        slug: &str,
        token: &str,
        req: AdjustInventoryRequest,
    ) -> Result<InventoryLevel, FabricError> {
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
            "inventory.adjust",
            "product",
            Some(&req.product_id),
            CmsPermission::InventoryAdjust,
        )?;
        let reason = Self::bounded_text(&req.reason, "adjustment reason", 500)?;
        let wh_id = req.warehouse_id.unwrap_or_else(|| "wh_primary".to_string());
        let now = Utc::now();
        let Some(level) = state
            .inventory
            .iter_mut()
            .find(|l| l.product_id == req.product_id && l.warehouse_id == wh_id)
        else {
            return Err(FabricError::NotFound(
                "inventory record for product/warehouse not found".to_string(),
            ));
        };
        let next_hand = level.on_hand.checked_add(req.delta).ok_or_else(|| {
            FabricError::BadRequest("inventory adjustment overflows i64".to_string())
        })?;
        let min_locked = level
            .reserved
            .saturating_add(level.damaged)
            .saturating_add(level.quarantined);
        if next_hand < min_locked {
            return Err(FabricError::Conflict(
                "cannot reduce on_hand below reserved, damaged, and quarantined stock".to_string(),
            ));
        }
        level.on_hand = next_hand;
        level.updated_at = now;
        let updated = level.clone();
        let total_avail: i64 = state
            .inventory
            .iter()
            .filter(|l| l.product_id == req.product_id)
            .map(InventoryLevel::available)
            .sum();
        if let Some(prod) = state
            .products
            .iter()
            .find(|p| p.product_id == req.product_id)
            .cloned()
        {
            Self::sync_search_projection_doc(&mut state, &prod, total_avail);
            Self::emit_product_event(
                &mut state,
                crate::domain::types::ProductEventKind::ProductAvailabilityChanged,
                &prod.product_id,
                prod.version,
                format!(
                    "Inventory adjusted by {} (available={total_avail})",
                    req.delta
                ),
            );
        }
        Self::push_movement(
            &mut state,
            &req.product_id,
            &wh_id,
            if req.delta >= 0 {
                MovementKind::Restock
            } else {
                MovementKind::ManualAdjust
            },
            req.delta,
            None,
            reason,
            &actor.user_id,
        );
        Self::push_audit(
            &mut state,
            Some(&actor),
            "inventory.adjust",
            "product",
            Some(&req.product_id),
            AuditOutcome::Allowed,
            Some(format!("delta={}", req.delta)),
        );
        self.save_state(slug, state)?;
        Ok(updated)
    }

    pub(crate) fn pick_warehouse_for_order(
        state: &OpsSiteState,
        product_qty_totals: &std::collections::BTreeMap<String, i64>,
    ) -> String {
        let has_stock = |wh_id: &str| {
            product_qty_totals.iter().all(|(pid, needed)| {
                state
                    .inventory
                    .iter()
                    .find(|l| l.product_id == *pid && l.warehouse_id == wh_id)
                    .is_some_and(|l| l.available() >= *needed)
            })
        };
        if has_stock("wh_primary") {
            return "wh_primary".to_string();
        }
        for wh in &state.warehouses {
            if has_stock(&wh.warehouse_id) {
                return wh.warehouse_id.clone();
            }
        }
        for lvl in &state.inventory {
            if has_stock(&lvl.warehouse_id) {
                return lvl.warehouse_id.clone();
            }
        }
        "wh_primary".to_string()
    }
}
