// [LAYER: UI]
//! Typed API client & RBAC metadata separating Customer CMS Users from Staff Admin Roles.

import type { AppSettings } from "@/types/galxai";

export type AccountKind = "customer" | "staff";

export type CmsRole =
  | "site_owner"
  | "ops_admin"
  | "commerce_manager"
  | "support_agent"
  | "warehouse_operator"
  | "auditor_readonly"
  | "customer_standard"
  | "customer_vip";

export const STAFF_ROLE_OPTIONS: { value: CmsRole; label: string; scope: string }[] = [
  { value: "site_owner", label: "Site Owner", scope: "Full governance, staff RBAC, finance, ops & audit" },
  { value: "ops_admin", label: "Operations Admin", scope: "Full customer, commerce, inventory, support & RBAC" },
  { value: "commerce_manager", label: "Commerce Manager", scope: "Catalog, customers, orders, refunds & returns" },
  { value: "support_agent", label: "Support Agent", scope: "Customers, orders view, tickets, internal notes & SLA" },
  { value: "warehouse_operator", label: "Warehouse Operator", scope: "Warehouses, inventory adjustments & shipments" },
  { value: "auditor_readonly", label: "Read-Only Auditor", scope: "Compliance inspection across customers, orders & audit logs" },
];

export const CUSTOMER_ROLE_OPTIONS: { value: CmsRole; label: string; scope: string }[] = [
  { value: "customer_standard", label: "Customer Member", scope: "Storefront shopper/member (own orders, tickets, returns only)" },
  { value: "customer_vip", label: "VIP Customer", scope: "Priority customer account (zero admin portal access)" },
];

export interface PortalUserView {
  user_id: string;
  email: string;
  display_name: string;
  account_kind: AccountKind;
  role: CmsRole;
  status: "active" | "suspended";
  team?: string;
  customer_id?: string;
  created_at: string;
  last_login_at?: string;
}

export interface AuthSessionResponse {
  token: string;
  user: PortalUserView;
  permissions: string[];
  expires_at: string;
}

export interface CmsCustomerRecord {
  customer_id: string;
  user_id?: string;
  email: string;
  name: string;
  segment: string;
  status: string;
  internal_notes: string[];
  created_at: string;
}

export interface CmsProductRecord {
  product_id: string;
  sku: string;
  title: string;
  category: string;
  price_cents: number;
  currency: string;
  active: boolean;
  supplier_id?: string;
}

export interface InventoryLevelRecord {
  product_id: string;
  warehouse_id: string;
  on_hand: number;
  reserved: number;
  committed?: number;
  damaged?: number;
  quarantined?: number;
  in_transit?: number;
  updated_at: string;
}

export interface CmsOrderRecord {
  order_id: string;
  customer_id: string;
  warehouse_id: string;
  items: {
    product_id: string;
    sku: string;
    title: string;
    quantity: number;
    unit_price_cents: number;
    line_total_cents: number;
  }[];
  subtotal_cents: number;
  discount_cents: number;
  tax_cents: number;
  total_cents: number;
  status: string;
  payment_status: string;
  fulfillment_status?: string;
  promo_code?: string;
  policy_version?: string;
  created_at: string;
}

export interface CmsPaymentRecord {
  payment_id: string;
  order_id: string;
  customer_id: string;
  amount_cents: number;
  refunded_cents: number;
  status: string;
  method: string;
}

export interface CmsRefundRecord {
  refund_id: string;
  order_id: string;
  payment_id: string;
  amount_cents: number;
  reason: string;
  approved_by_user_id: string;
  created_at: string;
}

export interface CmsShipmentRecord {
  shipment_id: string;
  order_id: string;
  customer_id: string;
  carrier: string;
  tracking_number: string;
  status: string;
  shipped_at: string;
}

export interface TicketMessageRecord {
  message_id: string;
  author_user_id: string;
  author_name: string;
  author_role: CmsRole;
  is_internal: boolean;
  body: string;
  created_at: string;
}

export interface CmsTicketRecord {
  ticket_id: string;
  customer_id: string;
  order_id?: string;
  shipment_id?: string;
  subject: string;
  priority: "low" | "normal" | "high" | "urgent";
  status: "open" | "in_progress" | "waiting_customer" | "resolved" | "closed";
  assignee_user_id?: string;
  sla_due_at: string;
  messages: TicketMessageRecord[];
  created_at: string;
}

export interface CmsReturnRecord {
  return_id: string;
  order_id: string;
  customer_id: string;
  reason: string;
  refund_amount_cents: number;
  restock: boolean;
  status: "requested" | "approved" | "rejected" | "received" | "refunded";
  created_at: string;
}

export interface CmsTaskRecord {
  task_id: string;
  kind: string;
  title: string;
  target_type: string;
  target_id: string;
  status: "open" | "approved" | "rejected" | "completed";
  resolution_note?: string;
  created_at: string;
}

export interface AuditRecordView {
  event_id: string;
  actor_user_id?: string;
  actor_email?: string;
  actor_role?: CmsRole;
  action: string;
  target_type: string;
  target_id?: string;
  outcome: "allowed" | "denied";
  reason?: string;
  created_at: string;
}

export interface InventoryMovementRecord {
  movement_id: string;
  product_id: string;
  warehouse_id: string;
  kind: string;
  delta: number;
  reference_id?: string;
  reason: string;
  actor_user_id: string;
  created_at: string;
}

export interface CmsPromotionRecord {
  promo_id: string;
  code: string;
  kind: "percentage" | "fixed_cents" | "free_shipping";
  value: number;
  min_subtotal_cents: number;
  max_redemptions?: number;
  redemptions: number;
  active: boolean;
  expires_at?: string;
}

export interface OperationalExceptionRecord {
  exception_id: string;
  kind: string;
  severity: string;
  status: "open" | "resolved";
  reference_type: string;
  reference_id: string;
  summary: string;
  resolution_note?: string;
  created_at: string;
  resolved_at?: string;
}

export interface OpsWorkspaceSnapshot {
  slug: string;
  app_id: string;
  state_version?: number;
  viewer: PortalUserView;
  viewer_permissions: string[];
  counters: {
    total_customers: number;
    total_orders: number;
    total_revenue_cents: number;
    total_refunded_cents: number;
    open_tickets: number;
    pending_returns: number;
    open_tasks: number;
    open_exceptions?: number;
    staff_count: number;
    customer_user_count: number;
  };
  customers: CmsCustomerRecord[];
  suppliers: { supplier_id: string; name: string; contact_email: string; lead_time_days: number }[];
  products: CmsProductRecord[];
  warehouses: { warehouse_id: string; code: string; name: string; location: string }[];
  inventory: InventoryLevelRecord[];
  movements: InventoryMovementRecord[];
  orders: CmsOrderRecord[];
  payments: CmsPaymentRecord[];
  refunds: CmsRefundRecord[];
  shipments: CmsShipmentRecord[];
  tickets: CmsTicketRecord[];
  returns: CmsReturnRecord[];
  tasks: CmsTaskRecord[];
  promotions?: CmsPromotionRecord[];
  exceptions?: OperationalExceptionRecord[];
  users: PortalUserView[];
  audit_logs: AuditRecordView[];
}

export interface CustomerDetailResponse {
  customer: CmsCustomerRecord;
  orders: CmsOrderRecord[];
  payments: CmsPaymentRecord[];
  refunds: CmsRefundRecord[];
  shipments: CmsShipmentRecord[];
  tickets: CmsTicketRecord[];
  returns: CmsReturnRecord[];
}

export function resolveApiBase(settings?: AppSettings): string {
  const configured = settings?.apiBaseUrl?.trim();
  if (configured) return configured.replace(/\/+$/, "");
  return "";
}

export function resolveTenantBearer(settings?: AppSettings): string {
  const sTok = settings?.bearerToken?.trim();
  if (sTok) return sTok;
  try {
    return localStorage.getItem("galxai_api_token") || "tok_tenant_a_secret";
  } catch {
    return "tok_tenant_a_secret";
  }
}

export async function portalFetch<T>(
  baseUrl: string,
  siteRef: string,
  path: string,
  options: {
    method?: string;
    portalToken?: string;
    tenantBearer?: string;
    body?: unknown;
  } = {},
): Promise<T> {
  const headers: Record<string, string> = {
    "content-type": "application/json",
  };
  if (options.portalToken) {
    headers["x-portal-token"] = options.portalToken;
  }
  if (options.tenantBearer) {
    headers["authorization"] = `Bearer ${options.tenantBearer}`;
  } else if (options.portalToken) {
    headers["authorization"] = `Bearer ${options.portalToken}`;
  }
  const url = `${baseUrl}/v1/cms/sites/${encodeURIComponent(siteRef)}${path}`;
  const res = await fetch(url, {
    method: options.method ?? "GET",
    headers,
    body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
  });
  const text = await res.text();
  let parsed: unknown = null;
  try {
    parsed = JSON.parse(text);
  } catch {
    parsed = text;
  }
  if (!res.ok) {
    const errObj = parsed as { error?: { message?: string } };
    throw new Error(
      errObj?.error?.message || `Portal request failed (${res.status})`,
    );
  }
  return parsed as T;
}

export function formatCents(cents: number): string {
  return `$${(Number(cents || 0) / 100).toFixed(2)}`;
}

export function createPromotion(
  baseUrl: string,
  siteRef: string,
  token: string,
  body: { code: string; kind: "percentage" | "fixed_cents" | "free_shipping"; value: number; min_subtotal_cents?: number; max_redemptions?: number },
  tenantBearer?: string,
) {
  return portalFetch<CmsPromotionRecord>(baseUrl, siteRef, "/ops/promotions", {
    method: "POST",
    portalToken: token,
    tenantBearer,
    body,
  });
}

export function transferInventory(
  baseUrl: string,
  siteRef: string,
  token: string,
  body: { product_id: string; from_warehouse_id: string; to_warehouse_id: string; quantity: number; reason: string },
  tenantBearer?: string,
) {
  return portalFetch<{ movements: InventoryMovementRecord[] }>(baseUrl, siteRef, "/ops/inventory/transfer", {
    method: "POST",
    portalToken: token,
    tenantBearer,
    body,
  });
}

export function expireReservations(
  baseUrl: string,
  siteRef: string,
  token: string,
  tenantBearer?: string,
) {
  return portalFetch<{ released_count: number }>(baseUrl, siteRef, "/ops/inventory/expire-reservations", {
    method: "POST",
    portalToken: token,
    tenantBearer,
    body: {},
  });
}

export function resolveException(
  baseUrl: string,
  siteRef: string,
  token: string,
  exceptionId: string,
  resolutionNote: string,
  tenantBearer?: string,
) {
  return portalFetch<OperationalExceptionRecord>(
    baseUrl,
    siteRef,
    `/ops/exceptions/${encodeURIComponent(exceptionId)}/resolve`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: { resolution_note: resolutionNote },
    },
  );
}
