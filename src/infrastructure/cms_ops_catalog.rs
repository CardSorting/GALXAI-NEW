// [LAYER: INFRASTRUCTURE]
//! Relationships, Customers, Suppliers, Catalog, and Inventory handlers for `CmsOpsStore`.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    authorize_staff, normalize_email, validate_display_name, AccountKind, AdjustInventoryRequest,
    AuditOutcome, CmsCustomer, CmsOrder, CmsPermission, CmsProduct, CmsSupplier,
    CreateCustomerRequest, CreateProductRequest, CreateSupplierRequest, CustomerDetailView,
    FabricError, InventoryLevel, MovementKind,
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
        let mut state = self.load_for_write(slug, "");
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
        let state = self.load_for_read(slug, "")?;
        let actor = Self::resolve_session_user(&state, token)?;
        if actor.account_kind == AccountKind::Customer {
            if actor.customer_id.as_deref() != Some(customer_id) {
                return Err(FabricError::Forbidden(
                    "customers can only view their own profile".to_string(),
                ));
            }
        } else {
            authorize_staff(&actor, CmsPermission::CustomersRead)?;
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
        let mut state = self.load_for_write(slug, "");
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
        let mut state = self.load_for_write(slug, "");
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
        if state.products.iter().any(|p| p.sku == sku) {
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
        let status = req
            .status
            .unwrap_or(crate::domain::types::ProductLifecycleStatus::Active);
        let prod = CmsProduct {
            product_id: format!("prod_{}", Uuid::new_v4().simple()),
            sku,
            title: validate_display_name(&req.title)?,
            category: req
                .category
                .map(|c| c.trim().chars().take(64).collect::<String>())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| "General".to_string()),
            price_cents: req.price_cents,
            currency: req
                .currency
                .map(|c| c.trim().to_ascii_uppercase())
                .filter(|c| c.len() == 3)
                .unwrap_or_else(|| "USD".to_string()),
            active: status == crate::domain::types::ProductLifecycleStatus::Active,
            status,
            variants: req.variants,
            supplier_id: req.supplier_id.filter(|s| !s.trim().is_empty()),
            created_at: now,
        };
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
        let mut state = self.load_for_write(slug, "");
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
        if next_hand < level.reserved {
            return Err(FabricError::Conflict(
                "cannot reduce on_hand below active reserved stock".to_string(),
            ));
        }
        level.on_hand = next_hand;
        level.updated_at = now;
        let updated = level.clone();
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
}
