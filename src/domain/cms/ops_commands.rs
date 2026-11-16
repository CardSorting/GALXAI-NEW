// [LAYER: DOMAIN]
//! Command DTOs for Portal Auth, RBAC User Management, and Commission 16 Operations (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
pub use crate::domain::cms::ops_commerce::OrderLineInput;
use crate::domain::cms::ops_commerce::{CustomerAddress, OrderStatus};
use crate::domain::cms::ops_commerce_ext::{
    CmsProductVariant, ExceptionStatus, ProductLifecycleStatus, PromotionKind, ReturnDisposition,
    ShipmentStatus,
};
use crate::domain::cms::ops_support::{ReturnStatus, TaskStatus, TicketPriority, TicketStatus};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegisterPortalUserRequest {
    pub email: String,
    pub display_name: String,
    pub password: String,
    #[serde(default)]
    pub role: Option<CmsRole>,
    #[serde(default)]
    pub team: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoginPortalRequest {
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub required_portal: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateUserRoleRequest {
    #[serde(default)]
    pub role: Option<CmsRole>,
    #[serde(default)]
    pub status: Option<UserStatus>,
    #[serde(default)]
    pub team: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateCustomerRequest {
    pub email: String,
    pub name: String,
    #[serde(default)]
    pub segment: Option<String>,
    #[serde(default)]
    pub address: Option<CustomerAddress>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateSupplierRequest {
    pub name: String,
    pub contact_email: String,
    #[serde(default)]
    pub lead_time_days: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreateProductRequest {
    pub sku: String,
    pub title: String,
    #[serde(default)]
    pub category: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub supplier_id: Option<String>,
    #[serde(default)]
    pub initial_stock: Option<i64>,
    #[serde(default)]
    pub status: Option<ProductLifecycleStatus>,
    #[serde(default)]
    pub variants: Vec<CmsProductVariant>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub description_html: Option<String>,
    #[serde(default)]
    pub media: Vec<crate::domain::cms::product_domain::ProductMedia>,
    #[serde(default)]
    pub publish_state: Option<crate::domain::cms::product_domain::PublishState>,
    #[serde(default)]
    pub storefront_visibility: Option<std::collections::BTreeMap<String, Vec<String>>>,
    #[serde(default)]
    pub price_books: Vec<crate::domain::cms::product_contracts::PriceBookEntry>,
    #[serde(default)]
    pub config_schema: Option<crate::domain::cms::product_domain::ProductConfigSchema>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AdjustInventoryRequest {
    pub product_id: String,
    #[serde(default)]
    pub warehouse_id: Option<String>,
    pub delta: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreateOrderRequest {
    #[serde(default)]
    pub customer_id: Option<String>,
    #[serde(default)]
    pub warehouse_id: Option<String>,
    pub items: Vec<OrderLineInput>,
    #[serde(default)]
    pub discount_cents: Option<i64>,
    #[serde(default)]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub tax_bps: Option<i64>,
    #[serde(default)]
    pub shipping_cents: Option<i64>,
    #[serde(default)]
    pub shipping_address: Option<CustomerAddress>,
    #[serde(default)]
    pub payment_method: Option<String>,
    #[serde(default)]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub simulate_payment_timeout: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TransitionOrderRequest {
    pub status: OrderStatus,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct FulfillOrderRequest {
    pub carrier: String,
    pub tracking_number: String,
    #[serde(default)]
    pub items: Vec<OrderLineInput>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IssueRefundRequest {
    pub amount_cents: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateTicketRequest {
    #[serde(default)]
    pub customer_id: Option<String>,
    #[serde(default)]
    pub order_id: Option<String>,
    #[serde(default)]
    pub shipment_id: Option<String>,
    #[serde(default)]
    pub product_id: Option<String>,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub priority: Option<TicketPriority>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AddTicketMessageRequest {
    pub body: String,
    #[serde(default)]
    pub is_internal: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateTicketRequest {
    #[serde(default)]
    pub status: Option<TicketStatus>,
    #[serde(default)]
    pub priority: Option<TicketPriority>,
    #[serde(default)]
    pub assignee_user_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreateReturnRequest {
    pub order_id: String,
    pub reason: String,
    #[serde(default)]
    pub refund_amount_cents: i64,
    #[serde(default)]
    pub restock: bool,
    #[serde(default)]
    pub items: Vec<OrderLineInput>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProcessReturnRequest {
    pub status: ReturnStatus,
    #[serde(default)]
    pub approve_refund: bool,
    #[serde(default)]
    pub disposition: Option<ReturnDisposition>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateTaskRequest {
    pub kind: String,
    pub title: String,
    pub target_type: String,
    pub target_id: String,
    #[serde(default)]
    pub assigned_to_user_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ResolveTaskRequest {
    pub status: TaskStatus,
    #[serde(default)]
    pub resolution_note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RevokeUserSessionsResponse {
    pub user_id: String,
    pub revoked_count: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AddCartItemRequest {
    pub product_id: String,
    #[serde(default)]
    pub variant_id: Option<String>,
    pub quantity: i64,
    #[serde(default)]
    pub storefront_id: Option<String>,
    #[serde(default)]
    pub market: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub selections: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateCartItemRequest {
    #[serde(default)]
    pub variant_id: Option<String>,
    pub quantity: i64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CheckoutCartRequest {
    #[serde(default)]
    pub guest_email: Option<String>,
    #[serde(default)]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub storefront_id: Option<String>,
    #[serde(default)]
    pub market: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub expected_offer_keys: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub warehouse_id: Option<String>,
    #[serde(default)]
    pub shipping_cents: Option<i64>,
    #[serde(default)]
    pub tax_bps: Option<i64>,
    #[serde(default)]
    pub shipping_address: Option<CustomerAddress>,
    #[serde(default)]
    pub payment_method: Option<String>,
    #[serde(default)]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub simulate_payment_timeout: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreatePromotionRequest {
    pub code: String,
    pub kind: PromotionKind,
    pub value: i64,
    #[serde(default)]
    pub min_order_cents: Option<i64>,
    #[serde(default)]
    pub max_discount_cents: Option<i64>,
    #[serde(default)]
    pub usage_limit: Option<u32>,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ValidatePromoRequest {
    pub code: String,
    pub subtotal_cents: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ValidatePromoResponse {
    pub code: String,
    pub discount_cents: i64,
    pub valid: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TransferInventoryRequest {
    pub product_id: String,
    pub from_warehouse_id: String,
    pub to_warehouse_id: String,
    pub quantity: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PaymentWebhookRequest {
    pub event_id: String,
    pub order_id: String,
    pub provider_ref: String,
    pub outcome: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RecordShipmentEventRequest {
    pub event_id: String,
    pub status: ShipmentStatus,
    pub detail: String,
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ResolveExceptionRequest {
    pub status: ExceptionStatus,
    pub resolution_note: String,
}
