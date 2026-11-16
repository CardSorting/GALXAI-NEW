// [LAYER: UI]
import { useState } from "react";
import { Package, ShoppingBag, Truck, UserCheck } from "lucide-react";
import { useToast } from "@/components/ui/Toast";
import {
  formatCents,
  type CmsCustomerRecord,
  type CmsOrderRecord,
  type CmsProductRecord,
  type CmsPromotionRecord,
  type CmsShipmentRecord,
  type CustomerDetailResponse,
  type InventoryLevelRecord,
  type InventoryMovementRecord,
  type PortalUserView,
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
    kind: "percentage" | "fixed_cents" | "free_shipping";
    value: number;
  }) => Promise<void>;
  onPlaceOrder: (customerId: string | undefined, productId: string, qty: number) => Promise<void>;
  onFulfillOrder: (orderId: string, carrier: string, tracking: string) => Promise<void>;
  onCancelOrder: (orderId: string) => Promise<void>;
  onRefundOrder: (orderId: string, amountCents: number, reason: string) => Promise<void>;
}

export function CmsAdminCommerceView({
  mode,
  viewer,
  permissions,
  customers,
  suppliers,
  products,
  warehouses = [],
  inventory,
  movements,
  orders,
  shipments,
  promotions = [],
  onCreateCustomer,
  onInspectCustomer,
  onCreateSupplier,
  onCreateProduct,
  onAdjustInventory,
  onTransferInventory,
  onExpireReservations,
  onCreatePromotion,
  onPlaceOrder,
  onFulfillOrder,
  onCancelOrder,
  onRefundOrder,
}: CmsAdminCommerceViewProps) {
  const [cName, setCName] = useState("");
  const [cEmail, setCEmail] = useState("");
  const [cSegment, setCSegment] = useState("Enterprise");
  const [detail, setDetail] = useState<CustomerDetailResponse | null>(null);

  const [sName, setSName] = useState("");
  const [sEmail, setSEmail] = useState("");
  const [sLead, setSLead] = useState(3);
  const [pSku, setPSku] = useState("");
  const [pTitle, setPTitle] = useState("");
  const [pPriceCents, setPPriceCents] = useState(4900);
  const [pStock, setPStock] = useState(10);

  const [orderCustId, setOrderCustId] = useState(customers[0]?.customer_id ?? "");
  const [carrier, setCarrier] = useState("FedEx Priority");
  const [orderQuery, setOrderQuery] = useState("");
  const [orderStatusFilter, setOrderStatusFilter] = useState("all");
  const [xferProductId, setXferProductId] = useState(products[0]?.product_id ?? "");
  const [xferFromWh, setXferFromWh] = useState(warehouses[0]?.warehouse_id ?? "wh_primary");
  const [xferToWh, setXferToWh] = useState(warehouses[1]?.warehouse_id ?? "wh_east");
  const [xferQty, setXferQty] = useState(2);
  const [promoCode, setPromoCode] = useState("");
  const [promoKind, setPromoKind] = useState<"percentage" | "fixed_cents" | "free_shipping">("percentage");
  const [promoValue, setPromoValue] = useState(15);
  const { toast } = useToast();
  const [customerQuery, setCustomerQuery] = useState("");
  const [err, setErr] = useState<string | null>(null);

  const isCustomer = viewer.account_kind === "customer";
  const has = (p: string) => permissions.includes(p);

  const run = async (fn: () => Promise<void>, successTitle?: string) => {
    setErr(null);
    try {
      await fn();
      if (successTitle) toast({ title: successTitle, tone: "success" });
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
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
        {err && <div className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
          <div className="lg:col-span-2 rounded-xl border border-border bg-card p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <UserCheck className="h-4 w-4 text-primary" />
                <h2 className="text-sm font-semibold">Customers ({filteredCustomers.length})</h2>
              </div>
              <input
                aria-label="Filter customers"
                value={customerQuery}
                onChange={(e) => setCustomerQuery(e.target.value)}
                placeholder="Search name, email, segment…"
                className="rounded-md border border-border bg-background px-2.5 py-1 text-xs w-48"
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
                });
              }}
              className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs"
            >
              <h3 className="text-sm font-semibold">Create Customer Record</h3>
              <input
                required
                value={cName}
                onChange={(e) => setCName(e.target.value)}
                placeholder="Customer full name"
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              />
              <input
                required
                type="email"
                value={cEmail}
                onChange={(e) => setCEmail(e.target.value)}
                placeholder="buyer@company.com"
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              />
              <input
                value={cSegment}
                onChange={(e) => setCSegment(e.target.value)}
                placeholder="Segment (Enterprise / Standard)"
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              />
              <button
                type="submit"
                className="w-full rounded-lg bg-primary py-2 font-semibold text-primary-foreground cursor-pointer"
              >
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
      <div className="space-y-4">
        {err && <div className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
          <div className="lg:col-span-2 rounded-xl border border-border bg-card p-4 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <Package className="h-4 w-4 text-primary" />
                <h2 className="text-sm font-semibold">Products &amp; Inventory ({products.length})</h2>
              </div>
              {!isCustomer && has("orders:write") && customers.length > 0 && (
                <select
                  aria-label="Select customer for quick order"
                  value={orderCustId || customers[0]?.customer_id || ""}
                  onChange={(e) => setOrderCustId(e.target.value)}
                  className="rounded-md border border-border bg-background px-2 py-1 text-xs"
                >
                  {customers.map((c) => (
                    <option key={c.customer_id} value={c.customer_id}>
                      Order for: {c.name}
                    </option>
                  ))}
                </select>
              )}
            </div>
            <div className="overflow-x-auto">
        <table className="w-full text-xs">
              <thead>
                <tr className="border-b border-border text-left text-[11px] text-muted-foreground">
                  <th className="py-2">SKU &amp; Product</th>
                  <th className="py-2">Price</th>
                  <th className="py-2">On Hand / Reserved</th>
                  <th className="py-2">Operations</th>
                </tr>
              </thead>
              <tbody>
                {products.map((p) => {
                  const lvl = inventory.find((i) => i.product_id === p.product_id);
                  const avail = lvl ? Math.max(0, lvl.on_hand - lvl.reserved - (lvl.committed ?? 0)) : 0;
                  const extra =
                    (lvl?.damaged ?? 0) > 0 || (lvl?.quarantined ?? 0) > 0
                      ? ` · ${lvl?.damaged ?? 0} dmg · ${lvl?.quarantined ?? 0} quar`
                      : "";
                  return (
                    <tr key={p.product_id} className="border-b border-border/60">
                      <td className="py-2">
                        <div className="font-medium">{p.title}</div>
                        <div className="font-mono text-[10px] text-muted-foreground">{p.sku}</div>
                      </td>
                      <td className="py-2">{formatCents(p.price_cents)}</td>
                      <td className="py-2">
                        {lvl ? `${lvl.on_hand} hand · ${lvl.reserved} rsv · ${avail} avail${extra}` : "0"}
                      </td>
                      <td className="py-2 flex flex-wrap gap-1.5">
                        {(isCustomer || has("orders:write")) && (
                          <button
                            type="button"
                            onClick={() =>
                              void run(() =>
                                onPlaceOrder(
                                  isCustomer ? undefined : orderCustId || customers[0]?.customer_id,
                                  p.product_id,
                                  1,
                                ),
                              )
                            }
                            className="rounded-md bg-primary px-2 py-1 text-[11px] font-semibold text-primary-foreground cursor-pointer"
                          >
                            Order 1
                          </button>
                        )}
                        {has("inventory:adjust") && (
                          <button
                            type="button"
                            onClick={() =>
                              void run(() => onAdjustInventory(p.product_id, 10, "Studio warehouse restock"))
                            }
                            className="rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted cursor-pointer"
                          >
                            +10 Stock
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            </div>
          </div>

          {has("catalog:write") && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void run(async () => {
                  await onCreateProduct({
                    sku: pSku,
                    title: pTitle,
                    price_cents: pPriceCents,
                    initial_stock: pStock,
                  });
                  setPSku("");
                  setPTitle("");
                });
              }}
              className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs"
            >
              <h3 className="text-sm font-semibold">Add Catalog Product &amp; SKU</h3>
              <input
                required
                value={pSku}
                onChange={(e) => setPSku(e.target.value)}
                placeholder="SKU (e.g. ZN-SUITE-99)"
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              />
              <input
                required
                value={pTitle}
                onChange={(e) => setPTitle(e.target.value)}
                placeholder="Product Title"
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              />
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">Unit Price (cents)</span>
                <input
                  type="number"
                  min={0}
                  value={pPriceCents}
                  onChange={(e) => setPPriceCents(Number(e.target.value))}
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
                />
              </label>
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">Initial Warehouse Stock</span>
                <input
                  type="number"
                  min={0}
                  value={pStock}
                  onChange={(e) => setPStock(Number(e.target.value))}
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
                />
              </label>
              <button
                type="submit"
                className="w-full rounded-lg bg-primary py-2 font-semibold text-primary-foreground cursor-pointer"
              >
                Create Product
              </button>
            </form>
          )}
        </div>

        {(suppliers.length > 0 || movements.length > 0 || has("catalog:write")) && (
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {movements.length > 0 && (
              <div className="rounded-xl border border-border bg-card p-4 space-y-2 text-xs">
                <h3 className="text-sm font-semibold">Inventory Ledger Movements ({movements.length})</h3>
                <div className="max-h-48 overflow-y-auto space-y-1">
                  {movements.slice(0, 15).map((m) => (
                    <div key={m.movement_id} className="flex items-center justify-between border-b border-border/50 py-1">
                      <span className="font-mono text-[11px]">{m.kind} · {m.reason}</span>
                      <span className="font-semibold">{m.delta > 0 ? `+${m.delta}` : m.delta}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}
            <div className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs">
              <h3 className="text-sm font-semibold">Suppliers ({suppliers.length})</h3>
              <div className="space-y-1">
                {suppliers.map((s) => (
                  <div key={s.supplier_id} className="flex items-center justify-between border-b border-border/50 py-1">
                    <span>{s.name} ({s.contact_email})</span>
                    <span className="font-mono text-[11px] text-muted-foreground">{s.lead_time_days}d lead</span>
                  </div>
                ))}
              </div>
              {has("catalog:write") && (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    void run(async () => {
                      await onCreateSupplier({ name: sName, contact_email: sEmail, lead_time_days: sLead });
                      setSName("");
                      setSEmail("");
                    });
                  }}
                  className="grid grid-cols-3 gap-2 pt-2"
                >
                  <input required value={sName} onChange={(e) => setSName(e.target.value)} placeholder="Supplier Name" className="rounded-md border border-border bg-background px-2 py-1" />
                  <input required type="email" value={sEmail} onChange={(e) => setSEmail(e.target.value)} placeholder="supply@vendor.io" className="rounded-md border border-border bg-background px-2 py-1" />
                  <div className="flex gap-1">
                    <input type="number" min={1} value={sLead} onChange={(e) => setSLead(Number(e.target.value))} aria-label="Lead days" className="w-14 rounded-md border border-border bg-background px-2 py-1" />
                    <button type="submit" className="flex-1 rounded-md bg-primary px-2 py-1 font-semibold text-primary-foreground cursor-pointer">Add</button>
                  </div>
                </form>
              )}
            </div>
          </div>
        )}

        {(has("inventory:adjust") || has("promotions:write") || promotions.length > 0) && (
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {has("inventory:adjust") && (
              <div className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs">
                <div className="flex items-center justify-between gap-2">
                  <h3 className="text-sm font-semibold">Multi-Warehouse Stock &amp; Reservations</h3>
                  {onExpireReservations && (
                    <button
                      type="button"
                      onClick={() => void run(() => onExpireReservations())}
                      className="rounded-md border border-border px-2.5 py-1 text-[11px] font-medium hover:bg-muted cursor-pointer"
                    >
                      Sweep Expired Reservations
                    </button>
                  )}
                </div>
                {onTransferInventory && warehouses.length > 1 && products.length > 0 && (
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      void run(() =>
                        onTransferInventory({
                          product_id: xferProductId || products[0].product_id,
                          from_warehouse_id: xferFromWh,
                          to_warehouse_id: xferToWh,
                          quantity: xferQty,
                          reason: "Studio warehouse transfer",
                        }),
                      );
                    }}
                    className="grid grid-cols-2 gap-2 pt-1"
                  >
                    <select value={xferProductId || products[0].product_id} onChange={(e) => setXferProductId(e.target.value)} className="rounded-md border border-border bg-background px-2 py-1">
                      {products.map((p) => <option key={p.product_id} value={p.product_id}>{p.sku}</option>)}
                    </select>
                    <input type="number" min={1} value={xferQty} onChange={(e) => setXferQty(Number(e.target.value))} className="rounded-md border border-border bg-background px-2 py-1" />
                    <select value={xferFromWh} onChange={(e) => setXferFromWh(e.target.value)} className="rounded-md border border-border bg-background px-2 py-1">
                      {warehouses.map((w) => <option key={w.warehouse_id} value={w.warehouse_id}>From: {w.code}</option>)}
                    </select>
                    <select value={xferToWh} onChange={(e) => setXferToWh(e.target.value)} className="rounded-md border border-border bg-background px-2 py-1">
                      {warehouses.map((w) => <option key={w.warehouse_id} value={w.warehouse_id}>To: {w.code}</option>)}
                    </select>
                    <button type="submit" className="col-span-2 rounded-md bg-primary py-1.5 font-semibold text-primary-foreground cursor-pointer">
                      Transfer Stock Between Warehouses
                    </button>
                  </form>
                )}
              </div>
            )}

            {(has("promotions:write") || promotions.length > 0) && (
              <div className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs">
                <h3 className="text-sm font-semibold">Promotions &amp; Discount Codes ({promotions.length})</h3>
                <div className="space-y-1 max-h-28 overflow-y-auto">
                  {promotions.map((pr) => (
                    <div key={pr.promo_id} className="flex items-center justify-between border-b border-border/50 py-1">
                      <span className="font-mono font-semibold">{pr.code}</span>
                      <span className="text-muted-foreground">{pr.kind} ({pr.value}) · {pr.redemptions} used</span>
                    </div>
                  ))}
                </div>
                {has("promotions:write") && onCreatePromotion && (
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      void run(async () => {
                        await onCreatePromotion({ code: promoCode, kind: promoKind, value: promoValue });
                        setPromoCode("");
                      });
                    }}
                    className="grid grid-cols-3 gap-2 pt-1"
                  >
                    <input required value={promoCode} onChange={(e) => setPromoCode(e.target.value)} placeholder="Code (SAVE20)" className="rounded-md border border-border bg-background px-2 py-1 uppercase" />
                    <select value={promoKind} onChange={(e) => setPromoKind(e.target.value as "percentage" | "fixed_cents" | "free_shipping")} className="rounded-md border border-border bg-background px-2 py-1">
                      <option value="percentage">% Off</option>
                      <option value="fixed_cents">Cents Off</option>
                      <option value="free_shipping">Free Shipping</option>
                    </select>
                    <div className="flex gap-1">
                      <input type="number" min={0} value={promoValue} onChange={(e) => setPromoValue(Number(e.target.value))} className="w-16 rounded-md border border-border bg-background px-2 py-1" />
                      <button type="submit" className="flex-1 rounded-md bg-primary px-2 py-1 font-semibold text-primary-foreground cursor-pointer">Add</button>
                    </div>
                  </form>
                )}
              </div>
            )}
          </div>
        )}
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {err && <div className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
      <div className="rounded-xl border border-border bg-card p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <ShoppingBag className="h-4 w-4 text-primary" />
            <h2 className="text-sm font-semibold">Orders, Payments &amp; Fulfillment ({orders.length})</h2>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <input
              aria-label="Filter orders"
              value={orderQuery}
              onChange={(e) => setOrderQuery(e.target.value)}
              placeholder="Search order or item…"
              className="rounded-md border border-border bg-background px-2.5 py-1 text-xs w-40"
            />
            <select
              aria-label="Filter by order status"
              value={orderStatusFilter}
              onChange={(e) => setOrderStatusFilter(e.target.value)}
              className="rounded-md border border-border bg-background px-2 py-1 text-xs"
            >
              <option value="all">All statuses</option>
              <option value="pending">Pending</option>
              <option value="confirmed">Confirmed</option>
              <option value="processing">Processing</option>
              <option value="fulfilled">Fulfilled</option>
              <option value="cancelled">Cancelled</option>
              <option value="refunded">Refunded</option>
            </select>
            {has("fulfillment:ship") && (
              <input
                aria-label="Fulfillment carrier"
                value={carrier}
                onChange={(e) => setCarrier(e.target.value)}
                className="rounded-md border border-border bg-background px-2.5 py-1 text-xs w-36"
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
            {(() => {
              const q = orderQuery.trim().toLowerCase();
              const filteredOrders = orders.filter((o) => {
                if (orderStatusFilter !== "all" && o.status !== orderStatusFilter) return false;
                if (!q) return true;
                return (
                  o.order_id.toLowerCase().includes(q) ||
                  o.items.some((i) => i.title.toLowerCase().includes(q) || i.sku.toLowerCase().includes(q))
                );
              });
              if (filteredOrders.length === 0) {
                return (
                  <tr>
                    <td colSpan={4} className="py-6 text-center text-muted-foreground">
                      {orders.length === 0
                        ? "No orders yet. Place a quick order from Catalog & Inventory or customer storefront #/portal."
                        : "No orders match the current filter."}
                    </td>
                  </tr>
                );
              }
              return filteredOrders.map((o) => {
              const shp = shipments.find((s) => s.order_id === o.order_id);
              return (
                <tr key={o.order_id} className="border-b border-border/60">
                  <td className="py-2 font-mono text-[11px]">{o.order_id.slice(0, 14)}</td>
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
                            )
                          }
                          className="rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted cursor-pointer"
                        >
                          Ship &amp; Fulfill
                        </button>
                      )
                    )}
                    {has("payments:refund") && o.payment_status !== "refunded" && (
                      <button
                        type="button"
                        onClick={() => void run(() => onRefundOrder(o.order_id, o.total_cents, "Admin refund"))}
                        className="rounded-md border border-destructive/30 px-2 py-1 text-[11px] text-destructive hover:bg-destructive/10 cursor-pointer"
                      >
                        Full Refund
                      </button>
                    )}
                    {has("orders:write") &&
                      (o.status === "pending" || o.status === "confirmed" || o.status === "processing") && (
                        <button
                          type="button"
                          onClick={() => void run(() => onCancelOrder(o.order_id))}
                          className="rounded-md border border-border px-2 py-1 text-[11px] text-muted-foreground hover:text-destructive cursor-pointer"
                        >
                          Cancel
                        </button>
                      )}
                  </td>
                </tr>
              );
            });
            })()}
          </tbody>
        </table>
        </div>
      </div>
    </div>
  );
}
