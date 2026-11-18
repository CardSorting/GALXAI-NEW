// [LAYER: DOMAIN]
//! Formal Contractual Sovereignty trait for the CMS Operations Store (`CmsOpsStore`).

use crate::domain::types::FabricError;

/// Formal contract for multi-tenant CMS Customer/Admin Auth, RBAC, and Commission 16-18 Operations.
pub trait ICmsOpsBridge: Send + Sync {
    fn register_user(
        &self,
        slug: &str,
        app_id: &str,
        req: crate::domain::types::RegisterPortalUserRequest,
        actor_token: Option<&str>,
        is_tenant_owner: bool,
    ) -> Result<crate::domain::types::AuthSessionView, FabricError>;

    fn login_user(
        &self,
        slug: &str,
        app_id: &str,
        req: crate::domain::types::LoginPortalRequest,
    ) -> Result<crate::domain::types::AuthSessionView, FabricError>;

    fn owner_sso_login(
        &self,
        slug: &str,
        app_id: &str,
        tenant_id: &str,
        display_name: &str,
    ) -> Result<crate::domain::types::AuthSessionView, FabricError>;

    fn logout_user(&self, slug: &str, token: &str) -> Result<(), FabricError>;

    fn get_auth_me(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<crate::domain::types::AuthSessionView, FabricError>;

    fn get_workspace_snapshot(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
    ) -> Result<crate::domain::types::OpsWorkspaceSnapshot, FabricError>;

    fn list_public_catalog(
        &self,
        slug: &str,
        app_id: &str,
    ) -> Result<Vec<crate::domain::types::CmsProduct>, FabricError>;

    fn list_users(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<crate::domain::types::PortalUser>, FabricError>;

    fn update_user_role(
        &self,
        slug: &str,
        token: &str,
        target_user_id: &str,
        req: crate::domain::types::UpdateUserRoleRequest,
    ) -> Result<crate::domain::types::PortalUser, FabricError>;

    fn create_customer(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateCustomerRequest,
    ) -> Result<crate::domain::types::CmsCustomer, FabricError>;

    fn get_customer_detail(
        &self,
        slug: &str,
        token: &str,
        customer_id: &str,
    ) -> Result<crate::domain::types::CustomerDetailView, FabricError>;

    fn create_supplier(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateSupplierRequest,
    ) -> Result<crate::domain::types::CmsSupplier, FabricError>;

    fn create_product(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateProductRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn adjust_inventory(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::AdjustInventoryRequest,
    ) -> Result<crate::domain::types::InventoryLevel, FabricError>;

    fn create_order(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        req: crate::domain::types::CreateOrderRequest,
    ) -> Result<crate::domain::types::CmsOrder, FabricError>;

    fn transition_order(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: crate::domain::types::TransitionOrderRequest,
    ) -> Result<crate::domain::types::CmsOrder, FabricError>;

    fn fulfill_order(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: crate::domain::types::FulfillOrderRequest,
    ) -> Result<crate::domain::types::CmsShipment, FabricError>;

    fn issue_refund(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
        req: crate::domain::types::IssueRefundRequest,
    ) -> Result<crate::domain::types::CmsRefund, FabricError>;

    fn create_ticket(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateTicketRequest,
    ) -> Result<crate::domain::types::CmsTicket, FabricError>;

    fn add_ticket_message(
        &self,
        slug: &str,
        token: &str,
        ticket_id: &str,
        req: crate::domain::types::AddTicketMessageRequest,
    ) -> Result<crate::domain::types::CmsTicket, FabricError>;

    fn update_ticket(
        &self,
        slug: &str,
        token: &str,
        ticket_id: &str,
        req: crate::domain::types::UpdateTicketRequest,
    ) -> Result<crate::domain::types::CmsTicket, FabricError>;

    fn create_return(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateReturnRequest,
    ) -> Result<crate::domain::types::CmsReturnRequest, FabricError>;

    fn process_return(
        &self,
        slug: &str,
        token: &str,
        return_id: &str,
        req: crate::domain::types::ProcessReturnRequest,
    ) -> Result<crate::domain::types::CmsReturnRequest, FabricError>;

    fn create_task(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateTaskRequest,
    ) -> Result<crate::domain::types::CmsTaskApproval, FabricError>;

    fn resolve_task(
        &self,
        slug: &str,
        token: &str,
        task_id: &str,
        req: crate::domain::types::ResolveTaskRequest,
    ) -> Result<crate::domain::types::CmsTaskApproval, FabricError>;

    fn change_password(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::ChangePasswordRequest,
    ) -> Result<(), FabricError>;

    fn revoke_user_sessions(
        &self,
        slug: &str,
        token: &str,
        target_user_id: &str,
    ) -> Result<crate::domain::types::RevokeUserSessionsResponse, FabricError>;

    fn delete_site_state(&self, site_key: &str);

    fn bind_site_tenant(
        &self,
        _site_key: &str,
        _app_id: &str,
        _tenant_id: &str,
    ) -> Result<(), FabricError> {
        Ok(())
    }

    fn delete_site_state_for_tenant(
        &self,
        site_key: &str,
        _tenant_id: &str,
    ) -> Result<(), FabricError> {
        self.delete_site_state(site_key);
        Ok(())
    }

    fn start_coherence_subscriber(&self) -> bool {
        false
    }

    fn get_or_create_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
    ) -> Result<crate::domain::types::CmsCart, FabricError>;

    fn add_cart_item(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: crate::domain::types::AddCartItemRequest,
    ) -> Result<crate::domain::types::CmsCart, FabricError>;

    #[allow(clippy::too_many_arguments)]
    fn set_cart_item_quantity(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        product_id: &str,
        variant_id: Option<&str>,
        quantity: i64,
    ) -> Result<crate::domain::types::CmsCart, FabricError>;

    fn remove_cart_item(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        product_id: &str,
        variant_id: Option<&str>,
    ) -> Result<crate::domain::types::CmsCart, FabricError>;

    fn checkout_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: crate::domain::types::CheckoutCartRequest,
    ) -> Result<crate::domain::types::CmsOrder, FabricError>;

    fn lookup_order_tracking(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        order_id: &str,
        query: crate::domain::types::OrderTrackingQuery,
    ) -> Result<crate::domain::types::PublicOrderStatusView, FabricError>;

    fn reorder_into_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        order_id: &str,
        query: crate::domain::types::OrderTrackingQuery,
    ) -> Result<crate::domain::types::CmsCart, FabricError>;

    fn create_promotion(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreatePromotionRequest,
    ) -> Result<crate::domain::types::CmsPromotion, FabricError>;

    fn validate_promotion(
        &self,
        slug: &str,
        app_id: &str,
        req: crate::domain::types::ValidatePromoRequest,
    ) -> Result<crate::domain::types::ValidatePromoResponse, FabricError>;

    fn transfer_inventory(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::TransferInventoryRequest,
    ) -> Result<crate::domain::types::InventoryLevel, FabricError>;

    fn expire_reservations(&self, slug: &str, token: &str) -> Result<usize, FabricError>;

    fn expire_all_reservations(&self) -> Result<(usize, usize), FabricError> {
        Ok((0, 0))
    }

    fn capture_payment(
        &self,
        slug: &str,
        token: &str,
        order_id: &str,
    ) -> Result<crate::domain::types::CmsPayment, FabricError>;

    fn process_payment_webhook(
        &self,
        slug: &str,
        app_id: &str,
        req: crate::domain::types::PaymentWebhookRequest,
    ) -> Result<crate::domain::types::CmsOrder, FabricError>;

    fn record_shipment_event(
        &self,
        slug: &str,
        token: &str,
        shipment_id: &str,
        req: crate::domain::types::RecordShipmentEventRequest,
    ) -> Result<crate::domain::types::CmsShipment, FabricError>;

    fn resolve_exception(
        &self,
        slug: &str,
        token: &str,
        exception_id: &str,
        req: crate::domain::types::ResolveExceptionRequest,
    ) -> Result<crate::domain::types::OperationalException, FabricError>;

    fn merge_guest_cart(
        &self,
        slug: &str,
        app_id: &str,
        portal_token: &str,
        guest_token: &str,
    ) -> Result<(), FabricError>;

    fn get_product_detail(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        product_id: &str,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn get_product_page(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        q: crate::domain::types::ProductQueryContext,
    ) -> Result<crate::domain::types::ProductPageResponse, FabricError>;

    fn get_product_variants(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
    ) -> Result<Vec<crate::domain::types::CmsProductVariant>, FabricError>;

    fn get_product_availability(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
    ) -> Result<serde_json::Value, FabricError>;

    fn resolve_offer(
        &self,
        slug: &str,
        app_id: &str,
        ctx: crate::domain::types::OfferResolutionContext,
    ) -> Result<crate::domain::types::ResolvedOffer, FabricError>;

    #[allow(clippy::too_many_arguments)]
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
    ) -> Result<crate::domain::types::CartRevalidationReport, FabricError>;

    fn resolve_product_url(
        &self,
        slug: &str,
        app_id: &str,
        target_slug: &str,
        storefront_id: &str,
    ) -> Result<crate::domain::types::UrlResolutionOutcome, FabricError>;

    fn get_product_url(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        storefront_id: &str,
    ) -> Result<crate::domain::types::UrlResolutionOutcome, FabricError>;

    fn search_products(
        &self,
        slug: &str,
        app_id: &str,
        q: crate::domain::types::ProductQueryContext,
    ) -> Result<crate::domain::types::ProductSearchResponse, FabricError>;

    fn list_category_products(
        &self,
        slug: &str,
        app_id: &str,
        category_id: &str,
        q: crate::domain::types::ProductQueryContext,
    ) -> Result<crate::domain::types::ProductSearchResponse, FabricError>;

    fn get_product_recommendations(
        &self,
        slug: &str,
        app_id: &str,
        product_id: &str,
        storefront_id: &str,
        market: &str,
    ) -> Result<crate::domain::types::RecommendationsResponse, FabricError>;

    fn update_product_draft(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::UpdateProductDraftRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn configure_variants(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::ConfigureVariantsRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn change_product_slug(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::ChangeProductSlugRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn publish_product(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::PublishProductRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn unpublish_product(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn rollback_product(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::RollbackProductRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn retire_product(
        &self,
        slug: &str,
        token: &str,
        product_id: &str,
        req: crate::domain::types::RetireProductRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn merge_products(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::MergeProductsRequest,
    ) -> Result<crate::domain::types::CmsProduct, FabricError>;

    fn create_product_relationship(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::CreateRelationshipRequest,
    ) -> Result<crate::domain::types::ProductRelationship, FabricError>;

    fn stage_import_batch(
        &self,
        slug: &str,
        token: &str,
        req: crate::domain::types::StageImportBatchRequest,
    ) -> Result<crate::domain::types::CatalogImportBatch, FabricError>;

    fn commit_import_batch(
        &self,
        slug: &str,
        token: &str,
        batch_id: &str,
        req: crate::domain::types::CommitImportBatchRequest,
    ) -> Result<crate::domain::types::CatalogImportBatch, FabricError>;

    fn rebuild_projections(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<crate::domain::types::ProductProjectionsState, FabricError>;

    fn reconcile_projections(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<crate::domain::types::ReconcileReport, FabricError>;

    fn get_catalog_quality(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<crate::domain::types::CatalogQualityReport, FabricError>;

    fn sync_cart(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        req: crate::domain::types::CartSyncRequest,
    ) -> Result<crate::domain::types::CmsCart, FabricError>;

    fn request_order_tracking_link(
        &self,
        slug: &str,
        app_id: &str,
        order_id: &str,
        public_base_url: &str,
    ) -> Result<serde_json::Value, FabricError>;

    fn resend_order_email(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        order_id: &str,
        public_base_url: &str,
    ) -> Result<crate::domain::types::CmsEmailRecord, FabricError>;

    fn list_order_emails(
        &self,
        slug: &str,
        app_id: &str,
        token: &str,
        order_id: Option<&str>,
    ) -> Result<Vec<crate::domain::types::CmsEmailRecord>, FabricError>;

    fn ingest_inbound_email(
        &self,
        slug: &str,
        app_id: &str,
        req: crate::domain::types::InboundOrderEmailRequest,
        public_base_url: &str,
    ) -> Result<crate::domain::types::CmsEmailRecord, FabricError>;

    fn ensure_site_branding(
        &self,
        site_key: &str,
        app_id: &str,
        public_slug: &str,
        site_title: &str,
        published_url: Option<&str>,
    );

    fn has_d1_mirror(&self) -> bool;

    fn reset_d1_sync_tracker(&self);

    fn take_d1_sync_status(&self) -> bool;
}
