// [LAYER: UI]
import { useState } from "react";
import { Eye, ShoppingBag, Truck, UserCheck } from "lucide-react";
import { ConfirmButton, Input, Select } from "@/components/ui/FormControls";
import { useToast } from "@/components/ui/Toast";
import { CmsAdminCatalogSection } from "@/components/workspace/CmsAdminCatalogSection";
import { OrderLifecycleDrawer } from "@/components/workspace/OrderLifecycleDrawer";
import {
  formatCents,
  type CatalogQualityReportRecord,
  type CmsCustomerRecord,
  type CmsOrderRecord,
  type CmsProductRecord,
  type CmsPromotionRecord,
  type CmsShipmentRecord,
  type CustomerDetailResponse,
  type InventoryLevelRecord,
  type InventoryMovementRecord,
  type PortalUserView,
  type ReconcileReportRecord,
} from "@/lib/admin-ops-client";

interface CmsAdminCommerceViewProps {
  mode: "customers" | "catalog" | "orders";
  viewer: PortalUserView;
  permissions: string[];
  customers: CmsCustomerRecord[];
  suppliers: { supplier_id: string; name: string; contact_email: string; lead_time_days: number }[];
  products: CmsProductRecord[];
  warehouses?: { warehouse_id: string; code: string; name: string; location: string }[];
  inventory: InventoryLevelRecord[];
  movements: InventoryMovementRecord[];
  orders: CmsOrderRecord[];
  shipments: CmsShipmentRecord[];
  promotions?: CmsPromotionRecord[];
  onCreateCustomer: (payload: { name: string; email: string; segment: string }) => Promise<void>;
  onInspectCustomer: (customerId: string) => Promise<CustomerDetailResponse>;
  onCreateSupplier: (payload: { name: string; contact_email: string; lead_time_days: number }) => Promise<void>;
  onCreateProduct: (payload: {
    sku: string;
    title: string;
    slug?: string;
    publish_state?: "published" | "draft";
    price_cents: number;
    initial_stock: number;
  }) => Promise<void>;
  onAdjustInventory: (productId: string, delta: number, reason: string) => Promise<void>;
  onTransferInventory?: (payload: {
    product_id: string;
    from_warehouse_id: string;
    to_warehouse_id: string;
    quantity: number;
    reason: string;
  }) => Promise<void>;
  onExpireReservations?: () => Promise<void>;
  onCreatePromotion?: (payload: {
    code: string;
    kind: "percent_bps" | "fixed_cents";
    value: number;
  }) => Promise<void>;
  onPlaceOrder: (customerId: string | undefined, productId: string, qty: number) => Promise<void>;
  onToggleProductPublish?: (productId: string, nextPublished: boolean) => Promise<void>;
  onRebuildProjections?: () => Promise<void>;
  onReconcileProjections?: () => Promise<ReconcileReportRecord>;
  onInspectCatalogQuality?: () => Promise<CatalogQualityReportRecord>;
  onOpenProductIntegrity?: (productId: string) => void;
  onFulfillOrder: (orderId: string, carrier: string, tracking: string) => Promise<void>;
  onCancelOrder: (orderId: string) => Promise<void>;
  onRefundOrder: (orderId: string, amountCents: number, reason: string) => Promise<void>;
  baseUrl?: string;
  siteRef?: string;
  token?: string;
  tenantBearer?: string;
  selectedOrderId?: string | null;
  onSelectOrderId?: (orderId: string | null) => void;
  onMutated?: () => Promise<void>;
}

export function CmsAdminCommerceView(props: CmsAdminCommerceViewProps) {
  const {
    mode,
    viewer,
    permissions,
    customers,
    products,
    warehouses = [],
    promotions = [],
    orders,
    shipments,
    onCreateCustomer,
    onInspectCustomer,
    onFulfillOrder,
    onCancelOrder,
    onRefundOrder,
    baseUrl = "",
    siteRef = "",
    token = "",
    tenantBearer,
    selectedOrderId: controlledOrderId,
    onSelectOrderId,
    onMutated,
  } = props;

  const { toast } = useToast();
  const isCustomer = viewer.account_kind === "customer";
  const has = (p: string) => permissions.includes(p);

  const [cName, setCName] = useState("");
  const [cEmail, setCEmail] = useState("");
  const [cSegment, setCSegment] = useState("Enterprise");
  const [detail, setDetail] = useState<CustomerDetailResponse | null>(null);
  const [customerQuery, setCustomerQuery] = useState("");

  const [carrier, setCarrier] = useState("FedEx Priority");
  const [orderQuery, setOrderQuery] = useState("");
  const [orderStatusFilter, setOrderStatusFilter] = useState("all");
  const [localOrderId, setLocalOrderId] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const activeOrderId = controlledOrderId !== undefined ? controlledOrderId : localOrderId;
  const setActiveOrderId = onSelectOrderId ?? setLocalOrderId;

  const run = async (fn: () => Promise<void>, successTitle?: string) => {
    setErr(null);
    try {
      await fn();
      if (successTitle) toast({ title: successTitle, tone: "success" });
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErr(msg);
      toast({ title: "Action failed", description: msg, tone: "error" });
    }
  };

  if (mode === "customers") {
    const cq = customerQuery.trim().toLowerCase();
    const filteredCustomers = cq
      ? customers.filter(
          (c) =>
            c.name.toLowerCase().includes(cq) ||
            c.email.toLowerCase().includes(cq) ||
            c.segment.toLowerCase().includes(cq),
        )
      : customers;
    return (
      <div className="space-y-4">
        {err && <div role="alert" className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
          <div className="lg:col-span-2 rounded-xl border border-border bg-card p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <UserCheck className="h-4 w-4 text-primary" />
                <h2 className="text-sm font-semibold">Customers ({filteredCustomers.length})</h2>
              </div>
              <Input
                aria-label="Filter customers"
                value={customerQuery}
                onChange={(e) => setCustomerQuery(e.target.value)}
                placeholder="Search name, email, segment…"
                className="w-48 h-7"
              />
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-xs">
                <thead>
                  <tr className="border-b border-border text-left text-[11px] text-muted-foreground">
                    <th className="py-2">Customer</th>
                    <th className="py-2">Segment</th>
                    <th className="py-2">Portal Linked</th>
                    <th className="py-2">360° Record</th>
                  </tr>
                </thead>
                <tbody>
                  {filteredCustomers.length === 0 ? (
                    <tr>
                      <td colSpan={4} className="py-6 text-center text-muted-foreground">
                        {customers.length === 0
                          ? "No CRM customers yet. Create one on the right or register via the Customer Portal."
                          : "No customers match your search."}
                      </td>
                    </tr>
                  ) : (
                    filteredCustomers.map((c) => (
                      <tr key={c.customer_id} className="border-b border-border/60">
                        <td className="py-2">
                          <div className="font-medium">{c.name}</div>
                          <div className="text-[11px] text-muted-foreground">{c.email}</div>
                        </td>
                        <td className="py-2">{c.segment}</td>
                        <td className="py-2">{c.user_id ? "Linked Auth" : "CRM Only"}</td>
                        <td className="py-2">
                          <button
                            type="button"
                            onClick={() => void run(async () => setDetail(await onInspectCustomer(c.customer_id)))}
                            className="rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted cursor-pointer"
                          >
                            Inspect Orders &amp; Tickets
                          </button>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>

          {has("customers:write") && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void run(async () => {
                  await onCreateCustomer({ name: cName, email: cEmail, segment: cSegment });
                  setCName("");
                  setCEmail("");
                }, "Customer saved");
              }}
              className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs h-fit"
            >
              <h3 className="text-sm font-semibold">Create Customer Record</h3>
              <Input required aria-label="Customer full name" value={cName} onChange={(e) => setCName(e.target.value)} placeholder="Customer full name" />
              <Input required type="email" aria-label="Customer email" value={cEmail} onChange={(e) => setCEmail(e.target.value)} placeholder="buyer@company.com" />
              <Input aria-label="Customer segment" value={cSegment} onChange={(e) => setCSegment(e.target.value)} placeholder="Segment (Enterprise / Standard)" />
              <button type="submit" className="w-full rounded-lg bg-primary py-2 font-semibold text-primary-foreground cursor-pointer">
                Save Customer
              </button>
            </form>
          )}
        </div>

        {detail && (
          <div className="rounded-xl border border-primary/30 bg-card p-4 text-xs space-y-2">
            <div className="flex items-center justify-between">
              <strong className="text-sm">
                {detail.customer.name} ({detail.customer.email}) — Connected Records
              </strong>
              <button type="button" onClick={() => setDetail(null)} className="text-muted-foreground underline cursor-pointer">
                Close
              </button>
            </div>
            <p className="text-muted-foreground">
              Orders: {detail.orders.length} · Payments: {detail.payments.length} · Shipments:{" "}
              {detail.shipments.length} · Tickets: {detail.tickets.length} · Returns: {detail.returns.length}
            </p>
          </div>
        )}
      </div>
    );
  }

  if (mode === "catalog") {
    return (
      <CmsAdminCatalogSection
        {...props}
        isCustomer={isCustomer}
        products={products}
        warehouses={warehouses}
        promotions={promotions}
      />
    );
  }

  const oq = orderQuery.trim().toLowerCase();
  const filteredOrders = orders.filter((o) => {
    if (orderStatusFilter === "needs_action") {
      const needsShip =
        o.status !== "fulfilled" &&
        o.status !== "completed" &&
        o.status !== "cancelled" &&
        o.status !== "refunded";
      if (!needsShip) return false;
    } else if (orderStatusFilter !== "all" && o.status !== orderStatusFilter) {
      return false;
    }
    if (!oq) return true;
    return (
      o.order_id.toLowerCase().includes(oq) ||
      o.items.some((i) => i.title.toLowerCase().includes(oq) || i.sku.toLowerCase().includes(oq))
    );
  });

  const inspectedOrder = activeOrderId
    ? orders.find((o) => o.order_id === activeOrderId) ?? null
    : null;
  const inspectedOrderShipments = inspectedOrder
    ? shipments.filter((s) => s.order_id === inspectedOrder.order_id)
    : [];
  const pendingCaptureCount = orders.filter(
    (o) => o.payment_status === "authorized" || o.payment_status === "pending",
  ).length;
  const readyToFulfillCount = orders.filter(
    (o) =>
      o.status !== "fulfilled" &&
      o.status !== "completed" &&
      o.status !== "cancelled" &&
      o.status !== "refunded" &&
      (o.payment_status === "captured" || o.payment_status === "partially_refunded"),
  ).length;
  const deliveredShipmentsCount = shipments.filter(
    (s) => s.shipment_status === "delivered" || s.status === "delivered",
  ).length;

  return (
    <div className="space-y-4">
      {err && <div role="alert" className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
      <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        <div className="rounded-xl border border-border bg-card p-3">
          <div className="text-[11px] text-muted-foreground">Total Orders</div>
          <div className="text-lg font-bold">{orders.length}</div>
        </div>
        <div className="rounded-xl border border-border bg-card p-3">
          <div className="text-[11px] text-muted-foreground">Awaiting Capture</div>
          <div className="text-lg font-bold">{pendingCaptureCount}</div>
        </div>
        <div className="rounded-xl border border-border bg-card p-3">
          <div className="text-[11px] text-muted-foreground">Ready to Fulfill</div>
          <div className="text-lg font-bold">{readyToFulfillCount}</div>
        </div>
        <div className="rounded-xl border border-border bg-card p-3">
          <div className="text-[11px] text-muted-foreground">Delivered Shipments</div>
          <div className="text-lg font-bold">{deliveredShipmentsCount}</div>
        </div>
      </div>
      <div className="rounded-xl border border-border bg-card p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <ShoppingBag className="h-4 w-4 text-primary" />
            <h2 className="text-sm font-semibold">Orders, Payments &amp; Fulfillment ({filteredOrders.length})</h2>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Input
              aria-label="Filter orders"
              value={orderQuery}
              onChange={(e) => setOrderQuery(e.target.value)}
              placeholder="Search order or item…"
              className="w-40 h-7"
            />
            <Select
              aria-label="Filter by order status"
              value={orderStatusFilter}
              onChange={(e) => setOrderStatusFilter(e.target.value)}
              className="w-36 h-7"
            >
              <option value="all">All statuses</option>
              <option value="needs_action">Needs Action</option>
              <option value="pending">Pending</option>
              <option value="confirmed">Confirmed</option>
              <option value="processing">Processing</option>
              <option value="fulfilled">Fulfilled</option>
              <option value="cancelled">Cancelled</option>
              <option value="refunded">Refunded</option>
            </Select>
            {has("fulfillment:ship") && (
              <Input
                aria-label="Fulfillment carrier"
                value={carrier}
                onChange={(e) => setCarrier(e.target.value)}
                className="w-36 h-7"
                placeholder="Carrier"
              />
            )}
          </div>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-border text-left text-[11px] text-muted-foreground">
                <th className="py-2">Order</th>
                <th className="py-2">Items &amp; Total</th>
                <th className="py-2">Status / Payment</th>
                <th className="py-2">Shipment &amp; Actions</th>
              </tr>
            </thead>
            <tbody>
              {filteredOrders.length === 0 ? (
                <tr>
                  <td colSpan={4} className="py-6 text-center text-muted-foreground">
                    {orders.length === 0
                      ? "No orders yet. Place an order from Catalog & Inventory or customer storefront #/portal."
                      : "No orders match the current filter."}
                  </td>
                </tr>
              ) : (
                filteredOrders.map((o) => {
                  const shp = shipments.find((s) => s.order_id === o.order_id);
                  const scanCount = shp?.events?.length ?? 0;
                  return (
                    <tr key={o.order_id} className="border-b border-border/60">
                      <td className="py-2 font-mono text-[11px]">
                        <div>{o.order_id.slice(0, 14)}</div>
                        <div className="text-[10px] text-muted-foreground">
                          {new Date(o.created_at).toLocaleDateString()}
                        </div>
                      </td>
                      <td className="py-2">
                        <div>{o.items.map((i) => `${i.quantity}x ${i.title}`).join(", ")}</div>
                        <div className="font-semibold">{formatCents(o.total_cents)}</div>
                      </td>
                      <td className="py-2">
                        <div>{o.status}{o.fulfillment_status ? ` · ${o.fulfillment_status}` : ""}</div>
                        <div className="text-[11px] text-muted-foreground">
                          {o.payment_status}{o.promo_code ? ` · promo ${o.promo_code}` : ""}
                        </div>
                      </td>
                      <td className="py-2 space-x-1.5">
                        {shp ? (
                          <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/10 px-2 py-0.5 text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
                            <Truck className="h-3 w-3" />
                            {shp.carrier}: {shp.tracking_number}
                            {shp.shipment_status ? ` (${shp.shipment_status.replace(/_/g, " ")})` : ""}
                            {scanCount > 0 ? ` · ${scanCount} scan${scanCount === 1 ? "" : "s"}` : ""}
                          </span>
                        ) : (
                          has("fulfillment:ship") &&
                          o.status !== "cancelled" &&
                          o.status !== "refunded" && (
                            <button
                              type="button"
                              onClick={() =>
                                void run(() =>
                                  onFulfillOrder(o.order_id, carrier || "UPS", `TRK-${Date.now().toString(36).toUpperCase()}`),
                                  `Shipped order ${o.order_id.slice(0, 10)}`,
                                )
                              }
                              className="rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted cursor-pointer"
                            >
                              Ship &amp; Fulfill
                            </button>
                          )
                        )}
                        <button
                          type="button"
                          onClick={() => setActiveOrderId(o.order_id)}
                          className="inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted cursor-pointer"
                        >
                          <Eye className="h-3 w-3" />
                          Inspect &amp; Track
                        </button>
                        {has("payments:refund") && o.payment_status !== "refunded" && (
                          <ConfirmButton
                            label="Full Refund"
                            confirmLabel={`Confirm ${formatCents(o.total_cents)}?`}
                            tone="danger"
                            onConfirm={() => run(() => onRefundOrder(o.order_id, o.total_cents, "Admin refund"), `Refunded ${formatCents(o.total_cents)}`)}
                          />
                        )}
                        {has("orders:write") &&
                          (o.status === "pending" || o.status === "confirmed" || o.status === "processing") && (
                            <ConfirmButton
                              label="Cancel"
                              confirmLabel="Confirm Cancel?"
                              tone="warning"
                              onConfirm={() => run(() => onCancelOrder(o.order_id), "Order cancelled")}
                            />
                          )}
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
      <OrderLifecycleDrawer
        open={Boolean(inspectedOrder)}
        onClose={() => setActiveOrderId(null)}
        baseUrl={baseUrl}
        siteRef={siteRef}
        token={token}
        tenantBearer={tenantBearer}
        order={inspectedOrder}
        shipments={inspectedOrderShipments}
        permissions={permissions}
        isCustomer={isCustomer}
        onFulfillOrder={onFulfillOrder}
        onCancelOrder={onCancelOrder}
        onRefundOrder={onRefundOrder}
        onMutated={onMutated ?? (async () => {})}
      />
    </div>
  );
}
