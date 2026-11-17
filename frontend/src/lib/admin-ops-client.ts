// [LAYER: UI]
//! Typed API client & RBAC metadata separating Customer CMS Users from Staff Admin Roles.

import type { AppSettings } from "@/types/galxai";
import type {
  CmsShipmentEventRecord,
  CustomerAddressRecord,
} from "./admin-order-ops.ts";

export * from "./admin-order-ops.ts";

export type AccountKind = "customer" | "staff";

export type PublishState =
  | "draft"
  | "validated"
  | "approved"
  | "scheduled"
  | "published"
  | "unpublished"
  | "retired";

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
  slug?: string;
  publish_state?: PublishState;
  published_version?: number;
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
    variant_id?: string | null;
    sku: string;
    title: string;
    quantity: number;
    unit_price_cents: number;
    line_total_cents: number;
  }[];
  subtotal_cents: number;
  discount_cents: number;
  shipping_cents?: number;
  tax_cents: number;
  total_cents: number;
  status: string;
  payment_status: string;
  fulfillment_status?: string;
  promo_code?: string;
  tracking_token?: string;
  shipping_address?: CustomerAddressRecord;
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
  shipment_status?: string;
  events?: CmsShipmentEventRecord[];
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
  kind: "percent_bps" | "fixed_cents";
  value: number;
  min_order_cents: number;
  max_discount_cents?: number;
  usage_limit?: number;
  used_count: number;
  active: boolean;
  expires_at?: string;
}

export interface ProductMediaRecord {
  media_id: string;
  url: string;
  alt_text: string;
  sort_order: number;
  is_private?: boolean;
}

export interface ProductContentRecord {
  title: string;
  description_html: string;
  seo_title: string;
  seo_description: string;
  media?: ProductMediaRecord[];
}

export interface ProductPublicationVersionRecord {
  version: number;
  slug: string;
  price_cents: number;
  currency: string;
  content: ProductContentRecord;
  published_at: string;
  published_by_user_id: string;
}

export interface ProductDetailRecord extends CmsProductRecord {
  version: number;
  draft_version: number;
  published_version?: number;
  draft_content?: ProductContentRecord;
  published_snapshot?: ProductPublicationVersionRecord;
  publication_history?: ProductPublicationVersionRecord[];
}

export interface ResolvedOfferRecord {
  offer_key: string;
  product_id: string;
  variant_sku: string;
  storefront_id: string;
  market: string;
  currency: string;
  unit_price_cents: number;
  price_basis: string;
  promo_discount_cents: number;
  available_qty: number;
  eligible: boolean;
  ineligible_reason?: string;
  product_version: number;
}

export interface ReconcileReportRecord {
  missing_in_projection: string[];
  stale_in_projection: string[];
  unpublished_leaks: string[];
  repaired_count: number;
}

export interface CatalogQualityReportRecord {
  findings: {
    finding_id: string;
    product_id: string;
    severity: string;
    category: string;
    message: string;
  }[];
  events_count: number;
  projections: {
    source_version: number;
    dirty: boolean;
    search_index: unknown[];
  };
}

export interface UrlResolutionRecord {
  status: string;
  product_id?: string;
  canonical_slug?: string;
  canonical_url?: string;
  http_status: number;
}

export interface OperationalExceptionRecord {
  exception_id: string;
  entity_type: string;
  entity_id: string;
  category: string;
  severity: string;
  required_action: string;
  status: "open" | "investigating" | "escalated" | "resolved";
  evidence?: string[];
  resolution_note?: string;
  detected_at?: string;
  updated_at?: string;
  // Legacy aliases retained optionally for backwards compatibility
  kind?: string;
  reference_type?: string;
  reference_id?: string;
  summary?: string;
  created_at?: string;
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
    signal: AbortSignal.timeout(8000),
  });
  const text = await res.text();
  if (res.ok && (res.status === 204 || !text)) {
    return undefined as T;
  }
  let parsed: unknown = null;
  try {
    parsed = JSON.parse(text);
  } catch {
    parsed = text;
  }
  if (!res.ok) {
    const errObj = parsed as { error?: { message?: string } };
    const err = new Error(
      errObj?.error?.message || `Portal request failed (${res.status})`,
    ) as Error & { status?: number };
    err.status = res.status;
    throw err;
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
  body: {
    code: string;
    kind: "percent_bps" | "fixed_cents";
    value: number;
    min_order_cents?: number;
    usage_limit?: number;
  },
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
  return portalFetch<InventoryLevelRecord>(baseUrl, siteRef, "/ops/inventory/transfer", {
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
  return portalFetch<{ released: number }>(baseUrl, siteRef, "/ops/inventory/expire-reservations", {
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
  status: "resolved" | "ignored" = "resolved",
) {
  return portalFetch<OperationalExceptionRecord>(
    baseUrl,
    siteRef,
    `/ops/exceptions/${encodeURIComponent(exceptionId)}/resolve`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: { status, resolution_note: resolutionNote },
    },
  );
}

export function publishProduct(
  baseUrl: string,
  siteRef: string,
  token: string,
  productId: string,
  tenantBearer?: string,
) {
  return portalFetch<CmsProductRecord>(
    baseUrl,
    siteRef,
    `/ops/products/${encodeURIComponent(productId)}/publish`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: {},
    },
  );
}

export function unpublishProduct(
  baseUrl: string,
  siteRef: string,
  token: string,
  productId: string,
  tenantBearer?: string,
) {
  return portalFetch<CmsProductRecord>(
    baseUrl,
    siteRef,
    `/ops/products/${encodeURIComponent(productId)}/unpublish`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: {},
    },
  );
}

export function rebuildProductProjections(
  baseUrl: string,
  siteRef: string,
  token: string,
  tenantBearer?: string,
) {
  return portalFetch<{ source_version: number; search_index: unknown[] }>(
    baseUrl,
    siteRef,
    "/ops/projections/rebuild",
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: {},
    },
  );
}

export function reconcileProductProjections(
  baseUrl: string,
  siteRef: string,
  token: string,
  tenantBearer?: string,
) {
  return portalFetch<ReconcileReportRecord>(
    baseUrl,
    siteRef,
    "/ops/projections/reconcile",
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: {},
    },
  );
}

export function getCatalogQuality(
  baseUrl: string,
  siteRef: string,
  token: string,
  tenantBearer?: string,
) {
  return portalFetch<CatalogQualityReportRecord>(
    baseUrl,
    siteRef,
    "/ops/products/quality",
    {
      method: "GET",
      portalToken: token,
      tenantBearer,
    },
  );
}

export function getAdminProductDetail(
  baseUrl: string,
  siteRef: string,
  token: string,
  productId: string,
  tenantBearer?: string,
) {
  return portalFetch<ProductDetailRecord>(
    baseUrl,
    siteRef,
    `/ops/products/${encodeURIComponent(productId)}`,
    {
      method: "GET",
      portalToken: token,
      tenantBearer,
    },
  );
}

export function updateProductDraft(
  baseUrl: string,
  siteRef: string,
  token: string,
  body: {
    product_id: string;
    expected_version: number;
    price_cents?: number;
    content?: Partial<ProductContentRecord> & { title: string };
  },
  tenantBearer?: string,
) {
  return portalFetch<ProductDetailRecord>(
    baseUrl,
    siteRef,
    "/ops/products/draft",
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body,
    },
  );
}

export function changeProductSlug(
  baseUrl: string,
  siteRef: string,
  token: string,
  productId: string,
  body: { new_slug: string; expected_version: number; storefront_id?: string },
  tenantBearer?: string,
) {
  return portalFetch<ProductDetailRecord>(
    baseUrl,
    siteRef,
    `/ops/products/${encodeURIComponent(productId)}/slug`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body,
    },
  );
}

export function rollbackProduct(
  baseUrl: string,
  siteRef: string,
  token: string,
  productId: string,
  targetVersion: number,
  tenantBearer?: string,
) {
  return portalFetch<ProductDetailRecord>(
    baseUrl,
    siteRef,
    `/ops/products/${encodeURIComponent(productId)}/rollback`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: { target_version: targetVersion },
    },
  );
}

export function retireProduct(
  baseUrl: string,
  siteRef: string,
  token: string,
  productId: string,
  reason: string,
  tenantBearer?: string,
) {
  return portalFetch<ProductDetailRecord>(
    baseUrl,
    siteRef,
    `/ops/products/${encodeURIComponent(productId)}/retire`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: { reason },
    },
  );
}

export function resolveProductOffer(
  baseUrl: string,
  siteRef: string,
  body: {
    product_id: string;
    storefront_id?: string;
    market?: string;
    currency?: string;
    quantity?: number;
    promo_code?: string;
  },
  tenantBearer?: string,
) {
  return portalFetch<ResolvedOfferRecord>(
    baseUrl,
    siteRef,
    "/ops/offers/resolve",
    {
      method: "POST",
      tenantBearer,
      body,
    },
  );
}

export async function resolveProductSlugUrl(
  baseUrl: string,
  siteRef: string,
  targetSlug: string,
  storefrontId = "default",
): Promise<UrlResolutionRecord> {
  const url = `${baseUrl}/v1/cms/sites/${encodeURIComponent(siteRef)}/product-url/resolve?slug=${encodeURIComponent(targetSlug)}&storefront_id=${encodeURIComponent(storefrontId)}`;
  const res = await fetch(url, { redirect: "manual" });
  const text = await res.text().catch(() => "");
  try {
    return JSON.parse(text) as UrlResolutionRecord;
  } catch {
    return { status: res.type === "opaqueredirect" ? "redirect" : `http_${res.status}`, http_status: res.status };
  }
}
