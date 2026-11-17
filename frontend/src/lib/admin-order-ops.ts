// [LAYER: UI]
//! Order tracking, 1-click reorder, and shipment scan event client contracts
//! shared across Studio Admin Order Inspector and Storefront surfaces.

export interface CustomerAddressRecord {
  label: string;
  line1: string;
  city: string;
  country: string;
  postal_code: string;
}

export interface CmsShipmentEventRecord {
  event_id: string;
  status:
    | "label_created"
    | "in_transit"
    | "out_for_delivery"
    | "delivered"
    | "exception"
    | "returned";
  detail: string;
  occurred_at: string;
  source: string;
}

export interface OrderLifecycleStepRecord {
  key: string;
  label: string;
  state: "completed" | "current" | "upcoming" | "issue";
  detail: string;
  timestamp?: string;
}

export interface OrderShipmentDetailRecord {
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

export interface PublicOrderStatusRecord {
  order_id: string;
  status: string;
  fulfillment_status: string;
  payment_status: string;
  payment_method?: string;
  refunded_cents: number;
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
  shipping_cents: number;
  tax_cents: number;
  total_cents: number;
  promo_code?: string;
  shipping_destination_summary?: string;
  shipping_address?: CustomerAddressRecord;
  customer_email_masked?: string;
  tracking_token?: string;
  steps: OrderLifecycleStepRecord[];
  shipments: OrderShipmentDetailRecord[];
  returns_count: number;
  latest_return_status?: string;
  can_reorder: boolean;
  can_request_return: boolean;
  viewer_scope: string;
  created_at: string;
  updated_at: string;
}

export interface RecordShipmentEventInput {
  event_id?: string;
  status:
    | "label_created"
    | "in_transit"
    | "out_for_delivery"
    | "delivered"
    | "exception"
    | "returned";
  detail: string;
  source?: string;
}

export interface CmsEmailMessageRecord {
  message_id: string;
  site_slug: string;
  order_id?: string | null;
  ticket_id?: string | null;
  direction: string;
  template_kind: string;
  sender_email: string;
  recipient_email: string;
  subject: string;
  text_preview: string;
  status: string;
  provider_message_id?: string | null;
  error_detail?: string | null;
  created_at: string;
}

export interface CartSyncItemInput {
  product_id: string;
  variant_id?: string | null;
  quantity: number;
}

async function orderOpsRequest<T>(
  baseUrl: string,
  siteRef: string,
  path: string,
  options: {
    method?: string;
    portalToken?: string;
    tenantBearer?: string;
    cartToken?: string;
    body?: unknown;
  } = {},
): Promise<T> {
  const headers: Record<string, string> = { "content-type": "application/json" };
  if (options.portalToken) headers["x-portal-token"] = options.portalToken;
  if (options.cartToken) headers["x-cart-token"] = options.cartToken;
  if (options.tenantBearer) headers["authorization"] = `Bearer ${options.tenantBearer}`;
  else if (options.portalToken) headers["authorization"] = `Bearer ${options.portalToken}`;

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
      errObj?.error?.message || `Order ops request failed (${res.status})`,
    ) as Error & { status?: number };
    err.status = res.status;
    throw err;
  }
  return parsed as T;
}

export function fetchOrderTracking(
  baseUrl: string,
  siteRef: string,
  orderId: string,
  opts: {
    portalToken?: string;
    tenantBearer?: string;
    cartToken?: string;
    email?: string;
    orderToken?: string;
  } = {},
): Promise<PublicOrderStatusRecord> {
  const params = new URLSearchParams();
  if (opts.email?.trim()) params.set("email", opts.email.trim());
  if (opts.orderToken?.trim()) params.set("order_token", opts.orderToken.trim());
  const qs = params.toString() ? `?${params.toString()}` : "";
  return orderOpsRequest<PublicOrderStatusRecord>(
    baseUrl,
    siteRef,
    `/ops/orders/${encodeURIComponent(orderId)}/tracking${qs}`,
    {
      portalToken: opts.portalToken,
      tenantBearer: opts.tenantBearer,
      cartToken: opts.cartToken,
    },
  );
}

export function reorderOrderIntoCart<TCart = unknown>(
  baseUrl: string,
  siteRef: string,
  orderId: string,
  opts: {
    portalToken?: string;
    tenantBearer?: string;
    cartToken?: string;
    email?: string;
    orderToken?: string;
  } = {},
): Promise<TCart> {
  return orderOpsRequest<TCart>(
    baseUrl,
    siteRef,
    `/ops/orders/${encodeURIComponent(orderId)}/reorder`,
    {
      method: "POST",
      portalToken: opts.portalToken,
      tenantBearer: opts.tenantBearer,
      cartToken: opts.cartToken,
      body: {
        email: opts.email?.trim() || undefined,
        order_token: opts.orderToken?.trim() || undefined,
      },
    },
  );
}

export function recordShipmentScanEvent(
  baseUrl: string,
  siteRef: string,
  token: string,
  shipmentId: string,
  input: RecordShipmentEventInput,
  tenantBearer?: string,
): Promise<OrderShipmentDetailRecord> {
  const eventId =
    input.event_id?.trim() ||
    `shpev_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 8)}`;
  return orderOpsRequest<OrderShipmentDetailRecord>(
    baseUrl,
    siteRef,
    `/ops/shipments/${encodeURIComponent(shipmentId)}/events`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
      body: { ...input, event_id: eventId },
    },
  );
}

export function fetchOrderEmails(
  baseUrl: string,
  siteRef: string,
  token: string,
  opts: { orderId?: string; tenantBearer?: string } = {},
): Promise<CmsEmailMessageRecord[]> {
  const params = new URLSearchParams();
  if (opts.orderId?.trim()) params.set("order_id", opts.orderId.trim());
  const qs = params.toString() ? `?${params.toString()}` : "";
  return orderOpsRequest<CmsEmailMessageRecord[]>(
    baseUrl,
    siteRef,
    `/ops/emails${qs}`,
    {
      portalToken: token,
      tenantBearer: opts.tenantBearer,
    },
  );
}

export function resendOrderStatusEmail(
  baseUrl: string,
  siteRef: string,
  token: string,
  orderId: string,
  tenantBearer?: string,
): Promise<CmsEmailMessageRecord> {
  return orderOpsRequest<CmsEmailMessageRecord>(
    baseUrl,
    siteRef,
    `/ops/orders/${encodeURIComponent(orderId)}/resend-email`,
    {
      method: "POST",
      portalToken: token,
      tenantBearer,
    },
  );
}

export function requestOrderTrackingLink(
  baseUrl: string,
  siteRef: string,
  orderId: string,
): Promise<{ accepted?: boolean; status?: string; message?: string }> {
  return orderOpsRequest<{ accepted?: boolean; status?: string; message?: string }>(
    baseUrl,
    siteRef,
    `/ops/orders/${encodeURIComponent(orderId)}/request-link`,
    {
      method: "POST",
    },
  );
}

export function syncCartWithServer<TCart = unknown>(
  baseUrl: string,
  siteRef: string,
  items: CartSyncItemInput[],
  opts: {
    portalToken?: string;
    tenantBearer?: string;
    cartToken?: string;
    promoCode?: string;
    mergeMode?: "if_empty" | "merge";
  } = {},
): Promise<TCart> {
  return orderOpsRequest<TCart>(
    baseUrl,
    siteRef,
    "/ops/cart/sync",
    {
      method: "POST",
      portalToken: opts.portalToken,
      tenantBearer: opts.tenantBearer,
      cartToken: opts.cartToken,
      body: {
        items,
        promo_code: opts.promoCode?.trim() || undefined,
        merge_mode: opts.mergeMode ?? "if_empty",
      },
    },
  );
}
