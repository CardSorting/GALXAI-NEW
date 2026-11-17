// [LAYER: UI]
//! Reusable JSX fragment & runtime generators for Customer Cart Drawer,
//! Structured Checkout Ledger, Order Confirmation & Status Stepper,
//! Live Carrier Shipment Timeline, Guest Order Lookup, and Recent Orders History.

import { buildCmsMagicLinkRuntimeSource } from "./cms-cart-sync-source.ts";

export function buildCmsOrderTypesSource(): string {
  return `interface ClientCustomerAddress {
  label: string;
  line1: string;
  city: string;
  country: string;
  postal_code: string;
}

interface ClientShipmentEvent {
  event_id: string;
  status: string;
  detail: string;
  occurred_at: string;
  source: string;
}

interface ClientShipment {
  shipment_id: string;
  carrier: string;
  tracking_number: string;
  status: string;
  shipment_status?: string;
  shipped_at: string;
  events?: ClientShipmentEvent[];
}

interface ClientOrderLifecycleStep {
  key: string;
  label: string;
  state: string;
  detail: string;
  timestamp?: string;
}

interface ClientOrderStatusView {
  order_id: string;
  status: string;
  fulfillment_status: string;
  payment_status: string;
  payment_method?: string;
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
  customer_email_masked?: string;
  tracking_token?: string;
  steps: ClientOrderLifecycleStep[];
  shipments: ClientShipment[];
  can_reorder: boolean;
  can_request_return: boolean;
  created_at: string;
  updated_at: string;
}
`;
}

export function buildCmsOrderRuntimeSource(): string {
  return `  const recentOrdersKey = "galxai_client_recent_orders_" + (liveSlug || "preview");
  const [recentGuestOrders, setRecentGuestOrders] = useState<ClientPortalOrder[]>(() => {
    try {
      const raw = localStorage.getItem(recentOrdersKey);
      const parsed = raw ? JSON.parse(raw) : [];
      return Array.isArray(parsed) ? parsed : [];
    } catch { return []; }
  });
  const [activeOrderStatus, setActiveOrderStatus] = useState<ClientOrderStatusView | null>(null);
  const [orderTrackingLoading, setOrderTrackingLoading] = useState<boolean>(false);
  const [orderTrackingErr, setOrderTrackingErr] = useState<string>("");
  const [trackOrderIdInput, setTrackOrderIdInput] = useState<string>("");
  const [trackEmailInput, setTrackEmailInput] = useState<string>("");
  const [orderHistoryFilter, setOrderHistoryFilter] = useState<string>("all");
  const [cartDrawerOpen, setCartDrawerOpen] = useState<boolean>(false);
  const [shippingMethod, setShippingMethod] = useState<string>("standard");
  const [paymentMethod, setPaymentMethod] = useState<string>("card");
  const [shippingAddress, setShippingAddress] = useState<ClientCustomerAddress>({
    label: "Primary",
    line1: "",
    city: "",
    country: "US",
    postal_code: "",
  });

  const rememberRecentOrder = (ord: any) => {
    if (!ord || !ord.order_id) return;
    setRecentGuestOrders((prev) => {
      const next = [ord, ...prev.filter((x) => x.order_id !== ord.order_id)].slice(0, 20);
      try { localStorage.setItem(recentOrdersKey, JSON.stringify(next)); } catch {}
      return next;
    });
  };

  const fetchClientOrderTracking = async (orderId: string, tokenOverride?: string, emailOverride?: string) => {
    const cleanId = orderId.trim();
    if (!cleanId) return;
    setOrderTrackingErr("");
    setOrderTrackingLoading(true);
    if (!liveSlug) {
      const localOrd: any = [...portalOrders, ...recentGuestOrders].find((o) => o.order_id === cleanId);
      setOrderTrackingLoading(false);
      if (!localOrd) {
        setActiveOrderStatus(null);
        setOrderTrackingErr("Preview order " + cleanId + " not found in local session.");
        return;
      }
      setActiveOrderStatus({
        order_id: localOrd.order_id,
        status: localOrd.status || "confirmed",
        fulfillment_status: "pending",
        payment_status: "captured",
        payment_method: paymentMethod,
        items: localOrd.items || [],
        subtotal_cents: localOrd.subtotal_cents || localOrd.total_cents || 0,
        discount_cents: localOrd.discount_cents || 0,
        shipping_cents: localOrd.shipping_cents || 0,
        tax_cents: localOrd.tax_cents || 0,
        total_cents: localOrd.total_cents || 0,
        shipping_destination_summary: localOrd.shipping_address ? (localOrd.shipping_address.city + ", " + localOrd.shipping_address.country) : undefined,
        tracking_token: localOrd.tracking_token,
        steps: [
          { key: "placed", label: "Order Placed", state: "completed", detail: "Order received in preview.", timestamp: localOrd.created_at },
          { key: "payment", label: "Payment Confirmed", state: "completed", detail: "Preview payment confirmed.", timestamp: localOrd.created_at },
          { key: "preparing", label: "Preparing & Packed", state: "current", detail: "Awaiting warehouse dispatch." },
          { key: "in_transit", label: "In Transit", state: "upcoming", detail: "Carrier scan pending." },
          { key: "delivered", label: "Delivered", state: "upcoming", detail: "Awaiting delivery." },
        ],
        shipments: [],
        can_reorder: Array.isArray(localOrd.items) && localOrd.items.length > 0,
        can_request_return: true,
        created_at: localOrd.created_at || new Date().toISOString(),
        updated_at: localOrd.created_at || new Date().toISOString(),
      });
      return;
    }
    try {
      const qp: string[] = [];
      const tokParam = (tokenOverride || "").trim();
      const emlParam = (emailOverride || "").trim();
      if (tokParam) qp.push("order_token=" + encodeURIComponent(tokParam));
      if (emlParam) qp.push("email=" + encodeURIComponent(emlParam));
      const headers: Record<string, string> = { "x-cart-token": guestCartId };
      if (portalToken) headers["x-portal-token"] = portalToken;
      const url = "/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/orders/" + encodeURIComponent(cleanId) + "/tracking" + (qp.length ? ("?" + qp.join("&")) : "");
      const res = await fetch(url, { headers });
      const data = await res.json().catch(() => null);
      setOrderTrackingLoading(false);
      if (!res.ok || !data) {
        setActiveOrderStatus(null);
        setOrderTrackingErr((data && data.error && data.error.message) || "Order not found or email verification failed.");
        return;
      }
      setActiveOrderStatus(data);
    } catch {
      setOrderTrackingLoading(false);
      setOrderTrackingErr("Network error loading order status.");
    }
  };
${buildCmsMagicLinkRuntimeSource()}

  const reorderClientOrder = async (orderId: string, tokenOverride?: string, emailOverride?: string) => {
    setPortalErr("");
    setPortalMsg("");
    if (liveSlug) {
      const headers: Record<string, string> = { "content-type": "application/json", "x-cart-token": guestCartId };
      if (portalToken) headers["x-portal-token"] = portalToken;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/orders/" + encodeURIComponent(orderId) + "/reorder", {
        method: "POST",
        headers,
        body: JSON.stringify({ order_token: tokenOverride || undefined, email: emailOverride || undefined }),
      });
      const cartData = await res.json().catch(() => null);
      if (res.ok && cartData && Array.isArray(cartData.items)) {
        setPortalCartItems(cartData.items);
        saveLocalCartBackup(cartData.items, portalPromoCode);
        setPortalMsg("Added items from " + orderId + " back into your cart.");
        navigateTo("cart");
        return;
      }
      setPortalErr((cartData && cartData.error && cartData.error.message) || "Unable to reorder items (" + res.status + ").");
      return;
    }
    const localOrd: any = [...portalOrders, ...recentGuestOrders].find((o) => o.order_id === orderId);
    if (localOrd && Array.isArray(localOrd.items) && localOrd.items.length > 0) {
      setPortalCartItems(localOrd.items.map((i: any) => ({
        product_id: i.product_id,
        variant_id: i.variant_id || null,
        sku: i.sku,
        title: i.title,
        quantity: i.quantity,
        unit_price_cents: i.unit_price_cents,
      })));
      setPortalMsg("Items added back into cart.");
      navigateTo("cart");
    }
  };

  const mergedOrdersSeen: Record<string, boolean> = Object.create(null);
  const mergedOrdersList: any[] = [];
  [...portalOrders, ...recentGuestOrders].forEach((o: any) => {
    if (o && o.order_id && !mergedOrdersSeen[o.order_id]) {
      mergedOrdersSeen[o.order_id] = true;
      mergedOrdersList.push(o);
    }
  });
  const filteredOrdersList = mergedOrdersList.filter((o: any) => {
    if (orderHistoryFilter === "active") return o.status !== "fulfilled" && o.status !== "completed" && o.status !== "cancelled" && o.status !== "refunded";
    if (orderHistoryFilter === "fulfilled") return o.status === "fulfilled" || o.status === "completed";
    return true;
  });

  const cartSummaryCount = portalCartItems.reduce((s: number, i: ClientPortalCartItem) => s + i.quantity, 0);
  const cartSummarySubtotal = portalCartItems.reduce((s: number, i: ClientPortalCartItem) => s + i.unit_price_cents * i.quantity, 0);
  const cartSummaryDiscount = Math.min(portalPromoDiscountCents, cartSummarySubtotal);
  const cartSummaryNetSub = Math.max(0, cartSummarySubtotal - cartSummaryDiscount);
  const cartSummaryShip = shippingMethod === "express" ? 1200 : 0;
  const cartSummaryTax = cartSummaryNetSub > 0 ? Math.floor((cartSummaryNetSub * 825 + 5000) / 10000) : 0;
  const cartSummaryTotal = cartSummaryNetSub + cartSummaryShip + cartSummaryTax;

  useEffect(() => {
    if (!activeSlug.startsWith("orders/")) return;
    const targetOrderId = activeSlug.slice(7).trim();
    if (targetOrderId && (!activeOrderStatus || activeOrderStatus.order_id !== targetOrderId)) {
      void fetchClientOrderTracking(targetOrderId, parseHashToken(), trackEmailInput);
    }
  }, [activeSlug, liveSlug, portalToken]);
`;
}

export function buildCmsOrderStatusSection(): string {
  return `
          <section className="cms-surface border p-6 space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="accent-badge inline-block rounded-full px-2.5 py-0.5 text-[10px] font-semibold">ORDER STATUS &amp; LIVE TRACKING</div>
                <h2 className="text-xl font-bold tracking-tight mt-1">{"Order " + (activeSlug.startsWith("orders/") ? activeSlug.slice(7) : "")}</h2>
              </div>
              <div className="flex flex-wrap gap-2">
                <button type="button" onClick={() => navigateTo("orders")} className="cms-surface border px-3 py-1 text-xs font-medium">All Orders</button>
                <button type="button" onClick={() => navigateTo("shop")} className="cms-surface border px-3 py-1 text-xs font-medium">Shop Catalog</button>
              </div>
            </div>

            {orderTrackingLoading && <p className="cms-muted text-xs">Loading order tracking &amp; shipment timeline...</p>}
            {orderTrackingErr && (
              <div className="border border-rose-500/30 bg-rose-500/10 p-4 space-y-2 text-xs">
                <p role="alert" className="text-rose-500 font-medium">{orderTrackingErr}</p>
                <button type="button" onClick={() => navigateTo("track")} className="accent-btn px-3 py-1.5 text-xs font-semibold">
                  Verify Order ID + Email
                </button>
              </div>
            )}

            {activeOrderStatus && (
              <div className="space-y-5">
                {portalMsg && <div role="status" className="border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-600 dark:text-emerald-400 font-medium">{portalMsg}</div>}
                <div className="flex flex-wrap items-center justify-between gap-2 text-xs border-b border-current/10 pb-3">
                  <div className="cms-muted">
                    {"Placed " + new Date(activeOrderStatus.created_at).toLocaleString() + (activeOrderStatus.customer_email_masked ? (" · Receipt: " + activeOrderStatus.customer_email_masked) : "")}
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    <span className="accent-badge rounded-full px-2.5 py-0.5 text-[10px] font-semibold">{"Order: " + activeOrderStatus.status}</span>
                    <span className="cms-surface border rounded-full px-2.5 py-0.5 text-[10px]">{"Payment: " + activeOrderStatus.payment_status}</span>
                    <span className="cms-surface border rounded-full px-2.5 py-0.5 text-[10px]">{"Fulfillment: " + activeOrderStatus.fulfillment_status}</span>
                  </div>
                </div>

                <ol aria-label="Order fulfillment lifecycle" className="grid grid-cols-1 gap-2.5 sm:grid-cols-5">
                  {(activeOrderStatus.steps || []).map((st: ClientOrderLifecycleStep, idx: number) => (
                    <li key={st.key} className={st.state === "current" ? "cms-surface border-2 p-3 space-y-1" : "cms-surface border p-3 space-y-1"}>
                      <div className="flex items-center gap-2 text-xs font-semibold">
                        <span className={st.state === "completed" ? "accent-btn inline-flex h-5 w-5 items-center justify-center rounded-full text-[10px]" : "cms-surface border inline-flex h-5 w-5 items-center justify-center rounded-full text-[10px]"}>
                          {st.state === "completed" ? "✓" : st.state === "issue" ? "!" : String(idx + 1)}
                        </span>
                        <span>{st.label}</span>
                      </div>
                      <p className="cms-muted text-[11px] leading-relaxed">{st.detail}</p>
                    </li>
                  ))}
                </ol>

                <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                  <div className="cms-surface border p-4 space-y-2.5">
                    <h3 className="text-xs font-bold uppercase tracking-wider cms-muted">Carrier &amp; Scan Timeline</h3>
                    {(activeOrderStatus.shipments || []).length === 0 ? (
                      <p className="cms-muted text-xs">Preparing for dispatch — carrier tracking events will appear here automatically once shipped.</p>
                    ) : (
                      <div className="space-y-3">
                        {activeOrderStatus.shipments.map((shp: ClientShipment) => (
                          <div key={shp.shipment_id} className="border-t border-current/10 pt-2.5 space-y-1.5 text-xs">
                            <div className="flex items-center justify-between font-semibold">
                              <span>{shp.carrier + " · " + shp.tracking_number}</span>
                              <span className="accent-badge rounded-full px-2 py-0.5 text-[10px]">{shp.shipment_status || shp.status}</span>
                            </div>
                            <ul className="space-y-1 text-[11px]">
                              {(shp.events || []).slice().reverse().map((ev: ClientShipmentEvent) => (
                                <li key={ev.event_id} className="cms-muted">
                                  <strong className="uppercase">{ev.status.replace(/_/g, " ")}</strong>{" — " + ev.detail + " (" + new Date(ev.occurred_at).toLocaleString() + ")"}
                                </li>
                              ))}
                            </ul>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>

                  <div className="cms-surface border p-4 space-y-2.5 text-xs">
                    <h3 className="text-xs font-bold uppercase tracking-wider cms-muted">Itemized Receipt</h3>
                    <div className="space-y-1.5">
                      {(activeOrderStatus.items || []).map((li) => (
                        <div key={li.product_id + "_" + (li.variant_id || "")} className="flex items-center justify-between gap-2 border-t border-current/10 pt-1.5">
                          <div>
                            <div className="font-medium">{li.title}</div>
                            <div className="cms-muted font-mono text-[10px]">{li.sku + " × " + li.quantity}</div>
                          </div>
                          <span className="font-mono">{"$" + (li.line_total_cents / 100).toFixed(2)}</span>
                        </div>
                      ))}
                    </div>
                    <div className="border-t border-current/10 pt-2 space-y-1 text-[11px]">
                      <div className="flex justify-between cms-muted"><span>Subtotal</span><span>{"$" + (activeOrderStatus.subtotal_cents / 100).toFixed(2)}</span></div>
                      {activeOrderStatus.discount_cents > 0 && <div className="flex justify-between text-emerald-500"><span>Promo Discount</span><span>{"-$" + (activeOrderStatus.discount_cents / 100).toFixed(2)}</span></div>}
                      <div className="flex justify-between cms-muted"><span>Shipping</span><span>{activeOrderStatus.shipping_cents > 0 ? ("$" + (activeOrderStatus.shipping_cents / 100).toFixed(2)) : "Free ($0.00)"}</span></div>
                      <div className="flex justify-between cms-muted"><span>Tax</span><span>{"$" + (activeOrderStatus.tax_cents / 100).toFixed(2)}</span></div>
                      <div className="flex justify-between font-bold text-xs pt-1 border-t border-current/10"><span>Total Paid</span><span>{"$" + (activeOrderStatus.total_cents / 100).toFixed(2)}</span></div>
                    </div>
                    {activeOrderStatus.shipping_destination_summary && (
                      <div className="cms-muted text-[11px] pt-1">{"Destination: " + activeOrderStatus.shipping_destination_summary}</div>
                    )}
                  </div>
                </div>

                <div className="flex flex-wrap gap-2">
                  <button type="button" onClick={() => void fetchClientOrderTracking(activeOrderStatus.order_id, activeOrderStatus.tracking_token || parseHashToken(), trackEmailInput)} className="cms-surface border px-3 py-1.5 text-xs font-medium">
                    Refresh Tracking
                  </button>
                  {activeOrderStatus.can_reorder && (
                    <button type="button" onClick={() => void reorderClientOrder(activeOrderStatus.order_id, activeOrderStatus.tracking_token || parseHashToken(), trackEmailInput)} className="accent-btn px-3.5 py-1.5 text-xs font-semibold">
                      Buy Again
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => {
                      const link = window.location.origin + window.location.pathname + "#/orders/" + encodeURIComponent(activeOrderStatus.order_id) + (activeOrderStatus.tracking_token ? ("?token=" + encodeURIComponent(activeOrderStatus.tracking_token)) : "");
                      try { navigator.clipboard?.writeText(link); setPortalMsg("Status link copied."); } catch {}
                    }}
                    className="cms-surface border px-3 py-1.5 text-xs font-medium"
                  >
                    Copy Status Link
                  </button>
                </div>
              </div>
            )}
          </section>`;
}

export function buildCmsTrackAndOrdersSections(): string {
  return `
          <section className="cms-surface border p-6 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-lg font-bold tracking-tight">Track Your Order</h2>
                <p className="cms-muted text-xs">Look up live fulfillment and carrier updates with your Order ID and checkout email.</p>
              </div>
              <button type="button" onClick={() => navigateTo("orders")} className="cms-surface border px-3 py-1 text-xs">Recent Orders</button>
            </div>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 max-w-2xl">
              <input
                type="text"
                aria-label="Order ID"
                value={trackOrderIdInput}
                onChange={(e: React.ChangeEvent<HTMLInputElement>) => setTrackOrderIdInput(e.target.value)}
                placeholder="Order ID (e.g. ord_...)"
                className="cms-surface border px-3 py-2 text-xs"
              />
              <input
                type="email"
                aria-label="Checkout Receipt Email"
                value={trackEmailInput}
                onChange={(e: React.ChangeEvent<HTMLInputElement>) => setTrackEmailInput(e.target.value)}
                placeholder="Receipt email used at checkout"
                className="cms-surface border px-3 py-2 text-xs"
              />
            </div>
            {orderTrackingErr && <p role="alert" className="text-xs text-rose-500 font-medium">{orderTrackingErr}</p>}
            {portalMsg && <p role="status" className="text-xs text-emerald-500 font-medium">{portalMsg}</p>}
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => {
                  const oid = trackOrderIdInput.trim();
                  if (!oid) { setOrderTrackingErr("Enter an Order ID to track."); return; }
                  void fetchClientOrderTracking(oid, "", trackEmailInput.trim());
                  navigateTo("orders/" + encodeURIComponent(oid));
                }}
                className="accent-btn px-4 py-2 text-xs font-semibold"
              >
                Track Order
              </button>
              <button
                type="button"
                onClick={() => void requestClientOrderMagicLink(trackOrderIdInput)}
                className="cms-surface border px-4 py-2 text-xs font-semibold"
              >
                Email Tracking Link
              </button>
            </div>
            {recentGuestOrders.length > 0 && (
              <div className="pt-3 border-t border-current/10 space-y-2">
                <div className="cms-muted text-[11px] font-semibold uppercase tracking-wider">Recent Orders on This Browser</div>
                <div className="flex flex-wrap gap-2">
                  {recentGuestOrders.slice(0, 5).map((r: any) => (
                    <button
                      key={r.order_id}
                      type="button"
                      onClick={() => navigateTo("orders/" + encodeURIComponent(r.order_id) + (r.tracking_token ? ("?token=" + encodeURIComponent(r.tracking_token)) : ""))}
                      className="cms-surface border px-3 py-1 text-xs font-mono"
                    >
                      {r.order_id.slice(0, 14) + " · $" + ((r.total_cents || 0) / 100).toFixed(2)}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </section>`;
}

export function buildCmsRecentOrdersSection(): string {
  return `
              <section className="cms-surface border p-6 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h2 className="text-lg font-bold tracking-tight">Recent Orders ({mergedOrdersList.length})</h2>
                    <p className="cms-muted text-xs">Inspect live shipment milestones or add previous items back to your cart in one click.</p>
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {["all", "active", "fulfilled"].map((f) => (
                      <button
                        key={f}
                        type="button"
                        onClick={() => setOrderHistoryFilter(f)}
                        className={orderHistoryFilter === f ? "accent-btn px-3 py-1 text-xs font-semibold capitalize" : "cms-surface border px-3 py-1 text-xs capitalize"}
                      >
                        {f === "active" ? "In Progress" : f}
                      </button>
                    ))}
                  </div>
                </div>
                {filteredOrdersList.length === 0 ? (
                  <div className="cms-surface border p-5 text-xs space-y-2">
                    <p className="cms-muted">No orders match this view yet.</p>
                    <div className="flex gap-2">
                      <button type="button" onClick={() => navigateTo("shop")} className="accent-btn px-3 py-1.5 text-xs font-semibold">Shop Catalog</button>
                      <button type="button" onClick={() => navigateTo("track")} className="cms-surface border px-3 py-1.5 text-xs">Lookup Order by ID</button>
                    </div>
                  </div>
                ) : (
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    {filteredOrdersList.map((ord: any) => (
                      <div key={ord.order_id} className="cms-surface border p-4 space-y-2 text-xs">
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-mono font-semibold">{ord.order_id}</span>
                          <span className="accent-badge rounded-full px-2 py-0.5 text-[10px] font-semibold">{ord.status}</span>
                        </div>
                        <div className="cms-muted">
                          {"Total $" + ((ord.total_cents || 0) / 100).toFixed(2) + " · " + new Date(ord.created_at).toLocaleDateString()}
                        </div>
                        <div className="flex flex-wrap gap-2 pt-1">
                          <button
                            type="button"
                            onClick={() => navigateTo("orders/" + encodeURIComponent(ord.order_id) + (ord.tracking_token ? ("?token=" + encodeURIComponent(ord.tracking_token)) : ""))}
                            className="accent-btn px-3 py-1 text-[11px] font-semibold"
                          >
                            View Status &amp; Track
                          </button>
                          <button
                            type="button"
                            onClick={() => void reorderClientOrder(ord.order_id, ord.tracking_token || "")}
                            className="cms-surface border px-3 py-1 text-[11px]"
                          >
                            Buy Again
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </section>`;
}

export function buildCmsQuickCartDrawer(): string {
  return `
      {cartDrawerOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Shopping Cart Drawer"
          className="fixed inset-0 z-50 flex justify-end bg-black/45"
          onClick={() => setCartDrawerOpen(false)}
        >
          <div
            className="cms-surface border-l w-full max-w-md h-full p-5 flex flex-col justify-between gap-4 overflow-y-auto shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="space-y-4">
              <div className="flex items-center justify-between border-b border-current/10 pb-3">
                <h2 className="text-base font-bold">Shopping Cart</h2>
                <button type="button" aria-label="Close cart drawer" onClick={() => setCartDrawerOpen(false)} className="cms-surface border px-2.5 py-1 text-xs">Close ×</button>
              </div>
              {portalCartItems.length === 0 ? (
                <div className="cms-surface border p-4 text-xs space-y-2">
                  <p className="cms-muted">Your shopping cart is empty.</p>
                  <button type="button" onClick={() => { setCartDrawerOpen(false); navigateTo("shop"); }} className="accent-btn px-3 py-1.5 text-xs font-semibold">Browse Catalog</button>
                </div>
              ) : (
                <div className="space-y-2.5 text-xs">
                  {portalCartItems.map((item: ClientPortalCartItem) => (
                    <div key={item.product_id + "_" + (item.variant_id || "d")} className="cms-surface border p-3 flex items-center justify-between gap-2">
                      <div>
                        <div className="font-semibold">{item.title}</div>
                        <div className="cms-muted font-mono text-[10px]">{"$" + (item.unit_price_cents / 100).toFixed(2) + " × " + item.quantity}</div>
                      </div>
                      <div className="flex items-center gap-1">
                        <button type="button" aria-label={"Decrease " + item.title} onClick={() => void updatePortalCartQty(item, Math.max(0, item.quantity - 1))} className="cms-surface border px-2 py-0.5">-</button>
                        <button type="button" aria-label={"Increase " + item.title} onClick={() => void updatePortalCartQty(item, item.quantity + 1)} className="cms-surface border px-2 py-0.5">+</button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
            <div className="border-t border-current/10 pt-3 space-y-2 text-xs">
              <div className="flex justify-between font-bold">
                <span>Subtotal</span>
                <span>{"$" + (portalCartItems.reduce((s, i) => s + i.unit_price_cents * i.quantity, 0) / 100).toFixed(2)}</span>
              </div>
              <div className="flex gap-2">
                <button type="button" onClick={() => { setCartDrawerOpen(false); navigateTo("cart"); }} className="cms-surface border flex-1 py-2 text-xs font-semibold">View Full Cart</button>
                <button type="button" onClick={() => { setCartDrawerOpen(false); navigateTo("checkout"); }} className="accent-btn flex-1 py-2 text-xs font-semibold">Checkout</button>
              </div>
            </div>
          </div>
        </div>
      )}`;
}

export function buildCmsCartAndCheckoutJsx(showCheckoutDetails: boolean): string {
  return `
              {portalCartItems.length > 0 && (
                  <div className="cms-surface border p-4 space-y-3 text-xs">
                    <div className="flex items-center justify-between font-semibold">
                      <span>{"Shopping Cart (" + cartSummaryCount + (cartSummaryCount === 1 ? " item)" : " items)")}</span>
                      <span>{"Subtotal $" + (cartSummarySubtotal / 100).toFixed(2)}</span>
                    </div>
                    <div className="space-y-1.5">
                      {portalCartItems.map((item: ClientPortalCartItem) => {
                        const itemKey = item.product_id + "::" + (item.variant_id || "default");
                        return (
                          <div key={itemKey} className="flex flex-wrap items-center justify-between gap-2 border-t border-current/10 pt-2">
                            <div className="min-w-[140px]">
                              <div className="font-medium">{item.title}</div>
                              <div className="cms-muted font-mono text-[10px]">
                                {item.sku + (item.variant_id ? (" · var:" + item.variant_id) : "") + " · $" + (item.unit_price_cents / 100).toFixed(2) + " ea"}
                              </div>
                            </div>
                            <div className="flex items-center gap-1.5">
                              <button type="button" aria-label={"Decrease quantity for " + item.title} onClick={() => void updatePortalCartQty(item, Math.max(0, item.quantity - 1))} className="cms-surface border px-2 py-0.5 text-xs font-semibold">-</button>
                              <span className="font-mono min-w-[24px] text-center">{item.quantity}</span>
                              <button type="button" aria-label={"Increase quantity for " + item.title} onClick={() => void updatePortalCartQty(item, item.quantity + 1)} className="cms-surface border px-2 py-0.5 text-xs font-semibold">+</button>
                              <span className="font-mono w-16 text-right">{"$" + ((item.unit_price_cents * item.quantity) / 100).toFixed(2)}</span>
                              <button type="button" aria-label={"Remove " + item.title} onClick={() => void removeFromPortalCart(item)} className="cms-surface border px-2 py-0.5 text-[11px] text-rose-500">Remove</button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                    <div className="grid grid-cols-1 gap-3 border-t border-current/10 pt-3 sm:grid-cols-2">
                      <div className="space-y-2">
                        <div className="font-semibold text-[11px] uppercase tracking-wider cms-muted">Delivery &amp; Payment</div>
                        <select
                          aria-label="Delivery speed"
                          value={shippingMethod}
                          onChange={(e: React.ChangeEvent<HTMLSelectElement>) => setShippingMethod(e.target.value)}
                          className="cms-surface w-full border px-2.5 py-1.5 text-xs"
                        >
                          <option value="standard">Standard Ground (Free · 3-5 days)</option>
                          <option value="express">Express Priority ($12.00 · 1-2 days)</option>
                        </select>
                        <select
                          aria-label="Payment method"
                          value={paymentMethod}
                          onChange={(e: React.ChangeEvent<HTMLSelectElement>) => setPaymentMethod(e.target.value)}
                          className="cms-surface w-full border px-2.5 py-1.5 text-xs"
                        >
                          <option value="card">Credit / Debit Card</option>
                          <option value="express_wallet">Express Digital Wallet</option>
                          <option value="invoice_net30">Enterprise Invoice (Net-30)</option>
                        </select>
                        ${showCheckoutDetails ? `
                        <input
                          type="text"
                          aria-label="Street address"
                          value={shippingAddress.line1}
                          onChange={(e: React.ChangeEvent<HTMLInputElement>) => setShippingAddress((prev) => ({ ...prev, line1: e.target.value }))}
                          placeholder="Street address (optional for digital)"
                          className="cms-surface w-full border px-2.5 py-1.5 text-xs"
                        />
                        <div className="grid grid-cols-3 gap-1.5">
                          <input
                            type="text"
                            aria-label="City"
                            value={shippingAddress.city}
                            onChange={(e: React.ChangeEvent<HTMLInputElement>) => setShippingAddress((prev) => ({ ...prev, city: e.target.value }))}
                            placeholder="City"
                            className="cms-surface border px-2 py-1 text-xs"
                          />
                          <input
                            type="text"
                            aria-label="Postal code"
                            value={shippingAddress.postal_code}
                            onChange={(e: React.ChangeEvent<HTMLInputElement>) => setShippingAddress((prev) => ({ ...prev, postal_code: e.target.value }))}
                            placeholder="Postal"
                            className="cms-surface border px-2 py-1 text-xs"
                          />
                          <input
                            type="text"
                            aria-label="Country"
                            value={shippingAddress.country}
                            onChange={(e: React.ChangeEvent<HTMLInputElement>) => setShippingAddress((prev) => ({ ...prev, country: e.target.value }))}
                            placeholder="US"
                            className="cms-surface border px-2 py-1 text-xs"
                          />
                        </div>` : ""}
                      </div>
                      <div className="space-y-1.5 text-[11px] cms-surface border p-3">
                        <div className="flex justify-between cms-muted"><span>Subtotal</span><span>{"$" + (cartSummarySubtotal / 100).toFixed(2)}</span></div>
                        {cartSummaryDiscount > 0 && <div className="flex justify-between text-emerald-600 dark:text-emerald-400"><span>Promo Discount</span><span>{"-$" + (cartSummaryDiscount / 100).toFixed(2)}</span></div>}
                        <div className="flex justify-between cms-muted"><span>{shippingMethod === "express" ? "Express Shipping" : "Standard Shipping"}</span><span>{cartSummaryShip > 0 ? ("$" + (cartSummaryShip / 100).toFixed(2)) : "Free ($0.00)"}</span></div>
                        <div className="flex justify-between cms-muted"><span>Estimated Tax (8.25%)</span><span>{"$" + (cartSummaryTax / 100).toFixed(2)}</span></div>
                        <div className="flex justify-between font-bold text-xs border-t border-current/10 pt-1.5"><span>Estimated Order Total</span><span>{"$" + (cartSummaryTotal / 100).toFixed(2)}</span></div>
                      </div>
                    </div>
                    <div className="flex flex-wrap gap-2 pt-1">
                      <input
                        type="text"
                        value={portalPromoCode}
                        onChange={(e: React.ChangeEvent<HTMLInputElement>) => { setPortalPromoCode(e.target.value); setPortalPromoDiscountCents(0); setPortalPromoNote(""); }}
                        placeholder="Promo code (e.g. WELCOME10)"
                        className="cms-surface border px-2 py-1 text-xs flex-1 min-w-[140px]"
                      />
                      <button type="button" onClick={() => void validatePortalPromo()} className="cms-surface border px-2.5 py-1 text-xs">Apply Promo</button>
                      {!portalUser && (
                        <input
                          type="email"
                          value={portalGuestEmail}
                          onChange={(e: React.ChangeEvent<HTMLInputElement>) => setPortalGuestEmail(e.target.value)}
                          placeholder="Receipt email (optional)"
                          className="cms-surface border px-2 py-1 text-xs min-w-[170px]"
                        />
                      )}
                      <button type="button" onClick={() => void checkoutPortalCart()} className="accent-btn px-3 py-1 text-xs font-semibold">Checkout Cart</button>
                    </div>
                    {portalPromoNote && <div className="cms-muted text-[11px]">{portalPromoNote}</div>}
                  </div>
              )}`;
}

