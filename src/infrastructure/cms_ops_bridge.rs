// [LAYER: INFRASTRUCTURE]
//! `ICmsOpsBridge` trait implementation delegating to `CmsOpsStore` domain/coherence methods.

use crate::domain::interfaces::ICmsOpsBridge;
use crate::domain::types::{
    build_scoped_snapshot, AuthSessionView, ChangePasswordRequest, CmsCustomer, CmsProduct,
    CmsSupplier, FabricError, InventoryLevel, LoginPortalRequest, OpsWorkspaceSnapshot, PortalUser,
    RegisterPortalUserRequest, RevokeUserSessionsResponse, UpdateUserRoleRequest,
};
use crate::infrastructure::cms_ops::CmsOpsStore;

impl ICmsOpsBridge for CmsOpsStore {
    fn register_user(
        &self,
        slug: &str,
        app_id: &str,
        req: RegisterPortalUserRequest,
        actor_token: Option<&str>,
        is_tenant_owner: bool,
    ) -> Result<AuthSessionView, FabricError> {
        self.register_impl(slug, app_id, req, actor_token, is_tenant_owner)
    }

    fn login_user(
        &self,
        slug: &str,
        app_id: &str,
        req: LoginPortalRequest,
    ) -> Result<AuthSessionView, FabricError> {
        self.login_impl(slug, app_id, req)
    }

    fn owner_sso_login(
        &self,
        slug: &str,
        app_id: &str,
        tenant_id: &str,
        display_name: &str,
    ) -> Result<AuthSessionView, FabricError> {
        self.owner_sso_impl(slug, app_id, tenant_id, display_name)
    }

    fn logout_user(&self, slug: &str, token: &str) -> Result<(), FabricError> {
        self.logout_user_impl(slug, token)
    }

    fn get_auth_me(&self, slug: &str, token: &str) -> Result<AuthSessionView, FabricError> {
        self.get_auth_me_impl(slug, token)
    }

    fn get_workspace_snapshot(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
    ) -> Result<OpsWorkspaceSnapshot, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let user = Self::resolve_session_user(&state, token)?;
        Ok(build_scoped_snapshot(&state, &user))
    }

    fn list_public_catalog(
        &self,
        slug: &str,
        app_id: &str,
    ) -> Result<Vec<CmsProduct>, FabricError> {
        let state = self.load_for_read(slug, app_id)?;
        let now = chrono::Utc::now();
        Ok(state
            .products
            .iter()
            .filter(|p| {
                p.active
                    && p.publish_state
                        .is_customer_visible(p.scheduled_publish_at, now)
            })
            .map(crate::domain::types::redact_product_drafts)
            .collect())
    }

    fn list_users(&self, slug: &str, token: &str) -> Result<Vec<PortalUser>, FabricError> {
        self.list_users_impl(slug, token)
    }

    fn update_user_role(
        &self,
        slug: &str,
        token: &str,
        target_user_id: &str,
        req: UpdateUserRoleRequest,
    ) -> Result<PortalUser, FabricError> {
        self.update_user_role_impl(slug, token, target_user_id, req)
    }

    fn create_customer(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateCustomerRequest,
    ) -> Result<CmsCustomer, FabricError> {
        self.create_customer_impl(slug, token, req)
    }

    fn get_customer_detail(
        &self,
        slug: &str,
        token: &str,
        customer_id: &str,
    ) -> Result<crate::domain::types::CustomerDetailView, FabricError> {
        self.get_customer_detail_impl(slug, token, customer_id)
    }

    fn create_supplier(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateSupplierRequest,
    ) -> Result<CmsSupplier, FabricError> {
        self.create_supplier_impl(slug, token, req)
    }

    fn create_product(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateProductRequest,
    ) -> Result<CmsProduct, FabricError> {
        self.create_product_impl(slug, token, req)
    }

    fn adjust_inventory(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::AdjustInventoryRequest,
    ) -> Result<InventoryLevel, FabricError> {
        self.adjust_inventory_impl(slug, token, req)
    }

    fn create_order(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        req: crate::domain::types::CreateOrderRequest,
    ) -> Result<crate::domain::types::CmsOrder, FabricError> {
        self.create_order_impl(slug, app_id, token, req)
    }

    fn transition_order(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: crate::domain::types::TransitionOrderRequest,
    ) -> Result<crate::domain::types::CmsOrder, FabricError> {
        self.transition_order_impl(slug, token, order_id, req)
    }

    fn fulfill_order(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: crate::domain::types::FulfillOrderRequest,
    ) -> Result<crate::domain::types::CmsShipment, FabricError> {
        self.fulfill_order_impl(slug, token, order_id, req)
    }

    fn issue_refund(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: crate::domain::types::IssueRefundRequest,
    ) -> Result<crate::domain::types::CmsRefund, FabricError> {
        self.issue_refund_impl(slug, token, order_id, req)
    }

    fn create_ticket(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateTicketRequest,
    ) -> Result<crate::domain::types::CmsTicket, FabricError> {
        self.create_ticket_impl(slug, token, req)
    }

    fn add_ticket_message(
        &self,
        slug: &str,
        token: &str,
        ticket_id: &str,
        req: crate::domain::types::AddTicketMessageRequest,
    ) -> Result<crate::domain::types::CmsTicket, FabricError> {
        self.add_ticket_message_impl(slug, token, ticket_id, req)
    }

    fn update_ticket(
        &self,
        slug: &str,
        token: &str,
        ticket_id: &str,
        req: crate::domain::types::UpdateTicketRequest,
    ) -> Result<crate::domain::types::CmsTicket, FabricError> {
        self.update_ticket_impl(slug, token, ticket_id, req)
    }

    fn create_return(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateReturnRequest,
    ) -> Result<crate::domain::types::CmsReturnRequest, FabricError> {
        self.create_return_impl(slug, token, req)
    }

    fn process_return(
        &self,
        slug: &str,
        token: &str,
        return_id: &str,
        req: crate::domain::types::ProcessReturnRequest,
    ) -> Result<crate::domain::types::CmsReturnRequest, FabricError> {
        self.process_return_impl(slug, token, return_id, req)
    }

    fn create_task(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateTaskRequest,
    ) -> Result<crate::domain::types::CmsTaskApproval, FabricError> {
        self.create_task_impl(slug, token, req)
    }

    fn resolve_task(
        &self,
        slug: &str,
        token: &str,
        task_id: &str,
        req: crate::domain::types::ResolveTaskRequest,
    ) -> Result<crate::domain::types::CmsTaskApproval, FabricError> {
        self.resolve_task_impl(slug, token, task_id, req)
    }

    fn change_password(
        &self,
        slug: &str,
        token: &str,
        req: ChangePasswordRequest,
    ) -> Result<(), FabricError> {
        self.change_password_impl(slug, token, req)
    }

    fn revoke_user_sessions(
        &self,
        slug: &str,
        token: &str,
        target_user_id: &str,
    ) -> Result<RevokeUserSessionsResponse, FabricError> {
        self.revoke_user_sessions_impl(slug, token, target_user_id)
    }

    fn delete_site_state(&self, site_key: &str) {
        self.delete_site_state_impl(site_key)
    }

    fn start_coherence_subscriber(&self) -> bool {
        CmsOpsStore::spawn_coherence_subscriber(self).is_some()
    }

    fn get_or_create_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
    ) -> Result<crate::domain::types::CmsCart, FabricError> {
        self.get_or_create_cart_impl(slug, app_id, token, guest_token)
    }

    fn add_cart_item(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: crate::domain::types::AddCartItemRequest,
    ) -> Result<crate::domain::types::CmsCart, FabricError> {
        self.add_cart_item_impl(slug, app_id, token, guest_token, req)
    }

    fn set_cart_item_quantity(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        product_id: &str,
        variant_id: Option<&str>,
        quantity: i64,
    ) -> Result<crate::domain::types::CmsCart, FabricError> {
        self.set_cart_item_quantity_impl(
            slug,
            app_id,
            token,
            guest_token,
            product_id,
            variant_id,
            quantity,
        )
    }

    fn remove_cart_item(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        product_id: &str,
        variant_id: Option<&str>,
    ) -> Result<crate::domain::types::CmsCart, FabricError> {
        self.remove_cart_item_impl(slug, app_id, token, guest_token, product_id, variant_id)
    }

    fn checkout_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: crate::domain::types::CheckoutCartRequest,
    ) -> Result<crate::domain::types::CmsOrder, FabricError> {
        self.checkout_cart_impl(slug, app_id, token, guest_token, req)
    }

    fn lookup_order_tracking(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        order_id: &str,
        query: crate::domain::types::OrderTrackingQuery,
    ) -> Result<crate::domain::types::PublicOrderStatusView, FabricError> {
        self.lookup_order_tracking_impl(slug, app_id, token, guest_token, order_id, query)
    }

    fn reorder_into_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        order_id: &str,
        query: crate::domain::types::OrderTrackingQuery,
    ) -> Result<crate::domain::types::CmsCart, FabricError> {
        self.reorder_into_cart_impl(slug, app_id, token, guest_token, order_id, query)
    }

    fn create_promotion(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreatePromotionRequest,
    ) -> Result<crate::domain::types::CmsPromotion, FabricError> {
        self.create_promotion_impl(slug, token, req)
    }

    fn validate_promotion(
        &self,
        slug: &str,
        app_id: &str,
        req: crate::domain::types::ValidatePromoRequest,
    ) -> Result<crate::domain::types::ValidatePromoResponse, FabricError> {
        self.validate_promotion_impl(slug, app_id, req)
    }

    fn transfer_inventory(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::TransferInventoryRequest,
    ) -> Result<InventoryLevel, FabricError> {
        self.transfer_inventory_impl(slug, token, req)
    }

    fn expire_reservations(&self, slug: &str, token: &str) -> Result<usize, FabricError> {
        self.expire_reservations_impl(slug, token)
    }

    fn expire_all_reservations(&self) -> Result<(usize, usize), FabricError> {
        self.expire_all_reservations_impl()
    }

    fn capture_payment(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
    ) -> Result<crate::domain::types::CmsPayment, FabricError> {
        self.capture_payment_impl(slug, token, order_id)
    }

    fn process_payment_webhook(
        &self,
        slug: &str,
        app_id: &str,
        req: crate::domain::types::PaymentWebhookRequest,
    ) -> Result<crate::domain::types::CmsOrder, FabricError> {
        self.process_payment_webhook_impl(slug, app_id, req)
    }

    fn record_shipment_event(
        &self,
        slug: &str,
        token: &str,
        shipment_id: &str,
        req: crate::domain::types::RecordShipmentEventRequest,
    ) -> Result<crate::domain::types::CmsShipment, FabricError> {
        self.record_shipment_event_impl(slug, token, shipment_id, req)
    }

    fn resolve_exception(
        &self,
        slug: &str,
        token: &str,
        exception_id: &str,
        req: crate::domain::types::ResolveExceptionRequest,
    ) -> Result<crate::domain::types::OperationalException, FabricError> {
        self.resolve_exception_impl(slug, token, exception_id, req)
    }

    fn merge_guest_cart(
        &self,
        slug: &str,
        app_id: &str,
        portal_token: &str,
        guest_token: &str,
    ) -> Result<(), FabricError> {
        self.merge_guest_cart_impl(slug, app_id, portal_token, guest_token)
    }

    fn get_product_detail(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        product_id: &str,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.get_product_detail_impl(slug, app_id, token, product_id)
    }

    fn get_product_page(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        q: crate::domain::types::ProductQueryContext,
    ) -> Result<crate::domain::types::ProductPageResponse, FabricError> {
        self.get_product_page_impl(slug, app_id, product_id, q)
    }

    fn get_product_variants(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
    ) -> Result<Vec<crate::domain::types::CmsProductVariant>, FabricError> {
        self.get_product_variants_impl(slug, app_id, product_id)
    }

    fn get_product_availability(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
    ) -> Result<serde_json::Value, FabricError> {
        self.get_product_availability_impl(slug, app_id, product_id)
    }

    fn resolve_offer(
        &self,
        slug: &str,
        app_id: &str,
        ctx: crate::domain::types::OfferResolutionContext,
    ) -> Result<crate::domain::types::ResolvedOffer, FabricError> {
        self.resolve_offer_impl(slug, app_id, ctx)
    }

    fn revalidate_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        storefront_id: &str,
        market: &str,
        currency: &str,
        promo_code: Option<&str>,
    ) -> Result<crate::domain::types::CartRevalidationReport, FabricError> {
        self.revalidate_cart_impl(
            slug,
            app_id,
            token,
            guest_token,
            storefront_id,
            market,
            currency,
            promo_code,
        )
    }

    fn resolve_product_url(
        &self,
        slug: &str,
        app_id: &str,
        target_slug: &str,
        storefront_id: &str,
    ) -> Result<crate::domain::types::UrlResolutionOutcome, FabricError> {
        self.resolve_product_url_impl(slug, app_id, target_slug, storefront_id)
    }

    fn get_product_url(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        storefront_id: &str,
    ) -> Result<crate::domain::types::UrlResolutionOutcome, FabricError> {
        self.get_product_url_impl(slug, app_id, product_id, storefront_id)
    }

    fn search_products(
        &self,
        slug: &str,
        app_id: &str,
        q: crate::domain::types::ProductQueryContext,
    ) -> Result<crate::domain::types::ProductSearchResponse, FabricError> {
        self.search_products_impl(slug, app_id, q)
    }

    fn list_category_products(
        &self,
        slug: &str,
        app_id: &str,
        category_id: &str,
        q: crate::domain::types::ProductQueryContext,
    ) -> Result<crate::domain::types::ProductSearchResponse, FabricError> {
        self.search_products_impl(
            slug,
            app_id,
            crate::domain::types::ProductQueryContext {
                category: Some(category_id.to_string()),
                ..q
            },
        )
    }

    fn get_product_recommendations(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        storefront_id: &str,
        market: &str,
    ) -> Result<crate::domain::types::RecommendationsResponse, FabricError> {
        self.get_product_recommendations_impl(slug, app_id, product_id, storefront_id, market)
    }

    fn update_product_draft(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::UpdateProductDraftRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.update_product_draft_impl(slug, token, req)
    }

    fn configure_variants(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::ConfigureVariantsRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.configure_variants_impl(slug, token, product_id, req)
    }

    fn change_product_slug(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::ChangeProductSlugRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.change_product_slug_impl(slug, token, product_id, req)
    }

    fn publish_product(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::PublishProductRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.publish_product_impl(slug, token, product_id, req)
    }

    fn unpublish_product(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.unpublish_product_impl(slug, token, product_id)
    }

    fn rollback_product(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::RollbackProductRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.rollback_product_impl(slug, token, product_id, req)
    }

    fn retire_product(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::RetireProductRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.retire_product_impl(slug, token, product_id, req)
    }

    fn merge_products(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::MergeProductsRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError> {
        self.merge_products_impl(slug, token, req)
    }

    fn create_product_relationship(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateRelationshipRequest,
    ) -> Result<crate::domain::types::ProductRelationship, FabricError> {
        self.create_product_relationship_impl(slug, token, req)
    }

    fn stage_import_batch(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::StageImportBatchRequest,
    ) -> Result<crate::domain::types::CatalogImportBatch, FabricError> {
        self.stage_import_batch_impl(slug, token, req)
    }

    fn commit_import_batch(
        &self,
        slug: &str,
        token: &str,
        batch_id: &str,
        req: crate::domain::types::CommitImportBatchRequest,
    ) -> Result<crate::domain::types::CatalogImportBatch, FabricError> {
        self.commit_import_batch_impl(slug, token, batch_id, req)
    }

    fn rebuild_projections(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<crate::domain::types::ProductProjectionsState, FabricError> {
        self.rebuild_projections_impl(slug, token)
    }

    fn reconcile_projections(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<crate::domain::types::ReconcileReport, FabricError> {
        self.reconcile_projections_impl(slug, token)
    }

    fn get_catalog_quality(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<crate::domain::types::CatalogQualityReport, FabricError> {
        self.get_catalog_quality_impl(slug, token)
    }

    fn sync_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: crate::domain::types::CartSyncRequest,
    ) -> Result<crate::domain::types::CmsCart, FabricError> {
        self.sync_cart_impl(slug, app_id, token, guest_token, req)
    }

    fn request_order_tracking_link(
        &self,
        slug: &str,
        app_id: &str,
        order_id: &str,
        public_base_url: &str,
    ) -> Result<serde_json::Value, FabricError> {
        self.request_order_tracking_link_impl(slug, app_id, order_id, public_base_url)
    }

    fn resend_order_email(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        order_id: &str,
        public_base_url: &str,
    ) -> Result<crate::domain::types::CmsEmailRecord, FabricError> {
        self.resend_order_email_impl(slug, app_id, token, order_id, public_base_url)
    }

    fn list_order_emails(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        order_id: Option<&str>,
    ) -> Result<Vec<crate::domain::types::CmsEmailRecord>, FabricError> {
        self.list_order_emails_impl(slug, app_id, token, order_id)
    }

    fn ingest_inbound_email(
        &self,
        slug: &str,
        app_id: &str,
        req: crate::domain::types::InboundOrderEmailRequest,
        public_base_url: &str,
    ) -> Result<crate::domain::types::CmsEmailRecord, FabricError> {
        self.ingest_inbound_email_impl(slug, app_id, req, public_base_url)
    }

    fn ensure_site_branding(
        &self,
        site_key: &str,
        app_id: &str,
        public_slug: &str,
        site_title: &str,
        published_url: Option<&str>,
    ) {
        self.ensure_site_branding_impl(site_key, app_id, public_slug, site_title, published_url);
    }

    fn has_d1_mirror(&self) -> bool {
        self.d1_client.is_some()
    }

    fn reset_d1_sync_tracker(&self) {
        crate::infrastructure::cms_ops_email_d1::reset_d1_sync_tracker();
    }

    fn take_d1_sync_status(&self) -> bool {
        crate::infrastructure::cms_ops_email_d1::take_d1_sync_status()
    }

    fn bind_site_tenant(
        &self,
        site_key: &str,
        app_id: &str,
        tenant_id: &str,
    ) -> Result<(), FabricError> {
        self.bind_site_tenant_impl(site_key, app_id, tenant_id)
    }

    fn delete_site_state_for_tenant(
        &self,
        site_key: &str,
        tenant_id: &str,
    ) -> Result<(), FabricError> {
        self.delete_site_state_for_tenant_impl(site_key, tenant_id)
    }
}
