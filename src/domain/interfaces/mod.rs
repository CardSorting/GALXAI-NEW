// [LAYER: DOMAIN]
//! Formal Contractual Sovereignty traits for infrastructure adapters.
//! Following HEAV3NS-JOY conventions: Every infrastructure capability consumed by Core
//! is bound to a formal `I<ClassName>` contract in `src/domain/interfaces/`.

use chrono::{DateTime, Utc};

use crate::domain::cms::{
    CmsAppRecord, CmsSyndicationFeed, CreateCmsAppRequest, MicroUpdateRequest, PublishCmsRequest,
};
use crate::domain::types::{
    EncryptedCredential, ExecutionRun, FabricError, ProviderKind, ResultManifest, Shard,
    WorkloadPool,
};

/// Formal contract for tenant credential encryption and key derivation.
pub trait ICredentialVault {
    fn encrypt_credential(
        &self,
        tenant_id: &str,
        shard_id: &str,
        revision: u32,
        plaintext_api_key: &str,
    ) -> Result<EncryptedCredential, FabricError>;
    fn decrypt_credential(
        &self,
        tenant_id: &str,
        shard_id: &str,
        cred: &EncryptedCredential,
    ) -> Result<String, FabricError>;
}

/// Formal contract for D1 system of record, run lifecycle, and transactional outbox.
pub trait ID1Ledger {
    fn register_tenant_token(&self, tenant_id: &str, token: &str);
    fn authenticate_token(&self, token: &str) -> Result<String, FabricError>;
    fn upsert_shard(&self, shard: Shard) -> Result<(), FabricError>;
    fn get_shard_for_tenant(&self, tenant_id: &str, shard_id: &str) -> Result<Shard, FabricError>;
    fn list_shards_for_tenant(&self, tenant_id: &str) -> Vec<Shard>;
    fn upsert_pool(&self, pool: WorkloadPool) -> Result<(), FabricError>;
    fn get_pool_for_tenant(
        &self,
        tenant_id: &str,
        pool_id: &str,
    ) -> Result<WorkloadPool, FabricError>;
    fn list_pools_for_tenant(&self, tenant_id: &str) -> Vec<WorkloadPool>;
    fn get_run_for_tenant(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError>;
    fn list_runs_for_tenant(&self, tenant_id: &str) -> Vec<ExecutionRun>;
}

/// Formal contract for R2 immutable object storage, event segments, CAS deduplication, and ResultManifest durability.
pub trait IR2ObjectStore {
    fn put_bytes(&self, key: &str, data: Vec<u8>);
    fn put_if_absent(&self, key: &str, data: Vec<u8>) -> bool;
    fn get_bytes(&self, key: &str) -> Result<Vec<u8>, FabricError>;
    fn load_manifest(&self, tenant_id: &str, run_id: &str) -> Result<ResultManifest, FabricError>;
    fn put_cas_blob(&self, tenant_id: &str, data: Vec<u8>) -> (String, String);
    fn get_cas_blob(&self, tenant_id: &str, expected_hash: &str) -> Result<Vec<u8>, FabricError>;
    fn cas_blob_exists(&self, tenant_id: &str, hash_hex: &str) -> bool;
    fn is_cas_blob_referenced(&self, tenant_id: &str, hash_hex: &str) -> bool;
    fn delete_cas_blob(&self, tenant_id: &str, hash_hex: &str) -> Result<bool, FabricError>;
    fn garbage_collect_cas_blobs(&self, tenant_id: &str) -> Result<Vec<String>, FabricError>;
}

/// Callback invoked incrementally as UTF-8 text deltas arrive from an upstream SSE stream.
pub type TextDeltaCallback = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// Formal contract for inference provider requests.
pub trait IProviderRequest {
    fn model_name(&self) -> &str;
    fn is_streaming(&self) -> bool;
}

/// Formal contract for provider adapter dispatch and fault simulation.
pub trait IProviderAdapterRegistry {
    fn clear_faults(&self);
}

/// Formal contract for tenant BYOK shard access and availability.
pub trait IShard {
    fn shard_id(&self) -> &str;
    fn tenant_id(&self) -> &str;
    fn provider(&self) -> ProviderKind;
    fn max_concurrency(&self) -> usize;
    fn is_available_at(&self, now: DateTime<Utc>) -> bool;
    fn has_capacity(&self) -> bool;
}

impl IShard for Shard {
    fn shard_id(&self) -> &str {
        &self.shard_id
    }
    fn tenant_id(&self) -> &str {
        &self.tenant_id
    }
    fn provider(&self) -> ProviderKind {
        self.provider
    }
    fn max_concurrency(&self) -> usize {
        self.max_concurrency
    }
    fn is_available_at(&self, now: DateTime<Utc>) -> bool {
        Shard::is_available_at(self, now)
    }
    fn has_capacity(&self) -> bool {
        Shard::has_capacity(self)
    }
}

/// Formal contract for the multi-tenant HEAV3NS-PRESS + HEAV3NS-MICRO CMS bridge.
pub trait ICmsBridge: Send + Sync {
    fn create_app(
        &self,
        tenant_id: &str,
        req: CreateCmsAppRequest,
    ) -> Result<CmsAppRecord, FabricError>;

    fn get_app(&self, tenant_id: &str, app_id: &str) -> Result<CmsAppRecord, FabricError>;

    fn list_apps(&self, tenant_id: &str) -> Vec<CmsAppRecord>;

    fn apply_micro_update(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: MicroUpdateRequest,
    ) -> Result<CmsAppRecord, FabricError>;

    fn publish_to_press(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: PublishCmsRequest,
    ) -> Result<CmsAppRecord, FabricError>;

    fn unpublish_from_press(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<CmsAppRecord, FabricError>;

    fn delete_app(&self, tenant_id: &str, app_id: &str) -> Result<(), FabricError>;

    fn get_published_by_slug(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsAppRecord, FabricError>;

    fn resolve_site_by_host(
        &self,
        host: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsAppRecord, FabricError>;

    fn get_syndication_feed(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsSyndicationFeed, FabricError>;

    fn record_site_visit(
        &self,
        slug: &str,
        page_slug: &str,
        visitor_fingerprint: &str,
        referrer: Option<&str>,
        channel: Option<&str>,
        viewer_tenant_id: Option<&str>,
    ) -> Result<(), FabricError>;

    fn record_bio_link_click(
        &self,
        slug: &str,
        link_id: &str,
        visitor_fingerprint: &str,
        channel: Option<&str>,
        viewer_tenant_id: Option<&str>,
    ) -> Result<String, FabricError>;

    fn get_site_analytics(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<crate::domain::types::CmsSiteAnalytics, FabricError>;

    fn get_site_analytics_by_slug(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<crate::domain::types::CmsSiteAnalytics, FabricError>;

    fn post_chat_message(
        &self,
        input: crate::domain::types::PostChatMessageInput<'_>,
    ) -> Result<crate::domain::types::PostChatOutcome, FabricError>;

    fn get_chat_thread(
        &self,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<
        (
            crate::domain::types::CmsChatThread,
            Vec<crate::domain::types::CmsChatMessage>,
        ),
        FabricError,
    >;

    fn list_owner_chat_threads(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<Vec<crate::domain::types::CmsChatThread>, FabricError>;

    fn set_chat_thread_status(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
        status: &str,
    ) -> Result<crate::domain::types::CmsChatThread, FabricError>;

    fn set_chat_thread_tags(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
        tags: &[String],
    ) -> Result<crate::domain::types::CmsChatThread, FabricError>;

    fn suggest_owner_chat_reply(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
    ) -> Result<(String, Vec<String>), FabricError>;

    fn mark_chat_thread_seen(
        &self,
        slug: &str,
        thread_id: &str,
        viewer_role: crate::domain::types::ChatSenderRole,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<crate::domain::types::CmsChatThread, FabricError>;

    fn set_owner_chat_presence(
        &self,
        tenant_id: &str,
        app_id: &str,
        online: bool,
    ) -> Result<(), FabricError>;

    fn get_owner_chat_presence(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<bool, FabricError>;

    fn rate_chat_thread(
        &self,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        rating: u8,
        comment: Option<&str>,
        viewer_tenant_id: Option<&str>,
    ) -> Result<crate::domain::types::CmsChatThread, FabricError>;

    /// Starts optional cross-replica cache invalidation listener (`PSUBSCRIBE`), returning `true`
    /// if distributed Pub/Sub invalidation is enabled.
    fn start_coherence_subscriber(&self) -> bool {
        false
    }
}

/// Formal contract for multi-tenant CMS Customer/Admin Auth, RBAC, and Commission 16 Operations.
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

    // Commission 18: Product Domain Integrity contracts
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
}
