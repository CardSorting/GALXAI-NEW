// [LAYER: DOMAIN]
//! Command DTOs for Portal Auth, RBAC User Management, and Commission 16 Operations (0% I/O).

use serde::{Deserialize, Serialize};

use crate::domain::cms::ops_auth::{CmsRole, UserStatus};
use crate::domain::cms::ops_commerce::{CustomerAddress, OrderStatus};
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

#[derive(Debug, Clone, Deserialize, Serialize)]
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
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AdjustInventoryRequest {
    pub product_id: String,
    #[serde(default)]
    pub warehouse_id: Option<String>,
    pub delta: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OrderLineInput {
    pub product_id: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateOrderRequest {
    #[serde(default)]
    pub customer_id: Option<String>,
    #[serde(default)]
    pub warehouse_id: Option<String>,
    pub items: Vec<OrderLineInput>,
    #[serde(default)]
    pub discount_cents: Option<i64>,
    #[serde(default)]
    pub tax_bps: Option<i64>,
    #[serde(default)]
    pub payment_method: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TransitionOrderRequest {
    pub status: OrderStatus,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FulfillOrderRequest {
    pub carrier: String,
    pub tracking_number: String,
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

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateReturnRequest {
    pub order_id: String,
    pub reason: String,
    pub refund_amount_cents: i64,
    #[serde(default)]
    pub restock: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProcessReturnRequest {
    pub status: ReturnStatus,
    #[serde(default)]
    pub approve_refund: bool,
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
