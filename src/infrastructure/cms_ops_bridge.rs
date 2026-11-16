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
        Ok(state
            .products
            .iter()
            .filter(|p| p.active)
            .cloned()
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

    fn remove_cart_item(
        &self,
        slug: &str,
        app_id: &str,
        token: Option<&str>,
        guest_token: Option<&str>,
        product_id: &str,
    ) -> Result<crate::domain::types::CmsCart, FabricError> {
        self.remove_cart_item_impl(slug, app_id, token, guest_token, product_id)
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
}
