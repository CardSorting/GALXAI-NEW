// [LAYER: UI]
import { useEffect, useState } from "react";
import {
  CheckCircle2,
  ExternalLink,
  Mail,
  MapPin,
  PackageCheck,
  RefreshCw,
  Truck,
} from "lucide-react";
import { Dialog } from "@/components/ui/Dialog";
import {
  ConfirmButton,
  Input,
  Select,
  StatusPill,
} from "@/components/ui/FormControls";
import { useToast } from "@/components/ui/Toast";
import {
  fetchOrderEmails,
  fetchOrderTracking,
  formatCents,
  portalFetch,
  recordShipmentScanEvent,
  resendOrderStatusEmail,
  type CmsEmailMessageRecord,
  type CmsOrderRecord,
  type CmsShipmentRecord,
  type PublicOrderStatusRecord,
  type RecordShipmentEventInput,
} from "@/lib/admin-ops-client";
import { resolveBackendPath } from "@/lib/site-urls";

interface OrderLifecycleDrawerProps {
  open: boolean;
  onClose: () => void;
  baseUrl: string;
  siteRef: string;
  token: string;
  tenantBearer?: string;
  order: CmsOrderRecord | null;
  shipments: CmsShipmentRecord[];
  permissions: string[];
  isCustomer: boolean;
  onFulfillOrder: (orderId: string, carrier: string, tracking: string) => Promise<void>;
  onCancelOrder: (orderId: string) => Promise<void>;
  onRefundOrder: (orderId: string, amountCents: number, reason: string) => Promise<void>;
  onMutated: () => Promise<void>;
}

export function OrderLifecycleDrawer({
  open,
  onClose,
  baseUrl,
  siteRef,
  token,
  tenantBearer,
  order,
  shipments,
  permissions,
  isCustomer,
  onFulfillOrder,
  onCancelOrder,
  onRefundOrder,
  onMutated,
}: OrderLifecycleDrawerProps) {
  const { toast } = useToast();
  const has = (p: string) => permissions.includes(p);

  const [trackingView, setTrackingView] = useState<PublicOrderStatusRecord | null>(null);
  const [emailLogs, setEmailLogs] = useState<CmsEmailMessageRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const [shipCarrier, setShipCarrier] = useState("FedEx Priority");
  const [shipTrk, setShipTrk] = useState("");
  const [scanStatus, setScanStatus] =
    useState<RecordShipmentEventInput["status"]>("out_for_delivery");
  const [scanDetail, setScanDetail] = useState("Arrived at local destination facility");

  const loadTracking = async (oid: string) => {
    setLoading(true);
    setErr(null);
    try {
      const canReadEmails = !isCustomer && (has("orders:read") || has("orders:write"));
      const [view, emails] = await Promise.all([
        fetchOrderTracking(baseUrl, siteRef, oid, {
          portalToken: token,
          tenantBearer,
        }),
        canReadEmails
          ? fetchOrderEmails(baseUrl, siteRef, token, {
              orderId: oid,
              tenantBearer,
            }).catch(() => [] as CmsEmailMessageRecord[])
          : Promise.resolve([] as CmsEmailMessageRecord[]),
      ]);
      setTrackingView(view);
      setEmailLogs(emails);
    } catch (e) {
      setErr(e instanceof Error ? e.message : "Unable to load order tracking detail.");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (open && order) {
      setShipTrk(`TRK-${Date.now().toString(36).toUpperCase()}`);
      void loadTracking(order.order_id);
    }
  }, [open, order?.order_id]);

  const activeShipments = trackingView?.shipments ?? shipments;
  const portalOrderPath = order
    ? `/v1/cms/sites/${encodeURIComponent(siteRef)}/portal?view=order&order_id=${encodeURIComponent(order.order_id)}${order.tracking_token ? `&order_token=${encodeURIComponent(order.tracking_token)}` : ""}`
    : "";
  const publicStatusUrl = portalOrderPath
    ? baseUrl
      ? `${baseUrl}${portalOrderPath}`
      : resolveBackendPath(portalOrderPath)
    : "";

  const handlePostScan = async (shipmentId: string) => {
    if (!order || !scanDetail.trim()) return;
    setLoading(true);
    setErr(null);
    try {
      await recordShipmentScanEvent(
        baseUrl,
        siteRef,
        token,
        shipmentId,
        {
          status: scanStatus,
          detail: scanDetail.trim(),
          source: "studio_admin",
        },
        tenantBearer,
      );
      toast({
        title: `Tracking updated (${scanStatus.replace(/_/g, " ")})`,
        tone: "success",
      });
      await Promise.all([loadTracking(order.order_id), onMutated()]);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErr(msg);
      toast({ title: "Tracking update failed", description: msg, tone: "error" });
    } finally {
      setLoading(false);
    }
  };

  const handleCapturePayment = async () => {
    if (!order) return;
    setLoading(true);
    setErr(null);
    try {
      await portalFetch(
        baseUrl,
        siteRef,
        `/ops/orders/${encodeURIComponent(order.order_id)}/capture`,
        { method: "POST", portalToken: token, tenantBearer },
      );
      toast({ title: `Captured payment for ${order.order_id.slice(0, 12)}`, tone: "success" });
      await Promise.all([loadTracking(order.order_id), onMutated()]);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErr(msg);
      toast({ title: "Payment capture failed", description: msg, tone: "error" });
    } finally {
      setLoading(false);
    }
  };

  const handleResendEmail = async () => {
    if (!order) return;
    setLoading(true);
    setErr(null);
    try {
      const sent = await resendOrderStatusEmail(baseUrl, siteRef, token, order.order_id, tenantBearer);
      const statusLabel = (sent?.status || "queued").replace(/_/g, " ");
      toast({
        title: `Status email dispatched (${statusLabel})`,
        tone: "success",
      });
      const updated = await fetchOrderEmails(baseUrl, siteRef, token, {
        orderId: order.order_id,
        tenantBearer,
      }).catch(() => [] as CmsEmailMessageRecord[]);
      setEmailLogs(
        updated.length > 0
          ? updated
          : sent?.message_id
            ? [sent, ...emailLogs]
            : emailLogs,
      );
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErr(msg);
      toast({ title: "Status email dispatch failed", description: msg, tone: "error" });
    } finally {
      setLoading(false);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={order ? `Order ${order.order_id}` : "Order Inspector & Tracking"}
      description="Inspect lifecycle stages, shipping destination, itemized totals, and append live carrier tracking scans."
      maxWidthClass="max-w-2xl"
    >
      {order && (
        <div className="space-y-4 max-h-[76vh] overflow-y-auto pr-1 text-xs">
          {err && (
            <div role="alert" className="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-destructive">
              {err}
            </div>
          )}

          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border bg-background-lighter/70 p-3">
            <div className="flex flex-wrap items-center gap-2">
              <StatusPill
                tone={
                  order.status === "fulfilled" || order.status === "completed"
                    ? "success"
                    : order.status === "cancelled" || order.status === "refunded"
                      ? "danger"
                      : "info"
                }
              >
                {order.status}
              </StatusPill>
              <StatusPill tone="info">Pay: {order.payment_status}</StatusPill>
              {order.fulfillment_status && (
                <StatusPill tone="neutral">Fulfill: {order.fulfillment_status}</StatusPill>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                onClick={() => void loadTracking(order.order_id)}
                disabled={loading}
                className="inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted cursor-pointer"
              >
                <RefreshCw className={`h-3 w-3 ${loading ? "animate-spin" : ""}`} />
                Refresh
              </button>
              <a
                href={publicStatusUrl}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted"
              >
                <span>Customer Status Page</span>
                <ExternalLink className="h-3 w-3 text-muted-foreground" />
              </a>
            </div>
          </div>

          {trackingView && (
            <ol aria-label="Order lifecycle steps" className="grid grid-cols-1 gap-2 sm:grid-cols-5">
              {trackingView.steps.map((st, idx) => (
                <li
                  key={st.key}
                  className={
                    st.state === "completed"
                      ? "rounded-xl border border-emerald-500/40 bg-emerald-500/8 p-2.5 space-y-1"
                      : st.state === "current"
                        ? "rounded-xl border border-primary/50 bg-primary/8 p-2.5 space-y-1"
                        : st.state === "issue"
                          ? "rounded-xl border border-destructive/40 bg-destructive/8 p-2.5 space-y-1"
                          : "rounded-xl border border-border bg-card p-2.5 space-y-1"
                  }
                >
                  <div className="flex items-center gap-1.5 font-semibold text-[11px]">
                    {st.state === "completed" ? (
                      <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500 shrink-0" />
                    ) : (
                      <span className="inline-flex h-4 w-4 items-center justify-center rounded-full border border-border text-[10px]">
                        {idx + 1}
                      </span>
                    )}
                    <span className="truncate">{st.label}</span>
                  </div>
                  <p className="text-[10px] text-muted-foreground leading-snug">{st.detail}</p>
                </li>
              ))}
            </ol>
          )}

          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            <div className="rounded-xl border border-border bg-card p-3 space-y-2">
              <div className="font-semibold text-[11px] uppercase tracking-wider text-muted-foreground">
                Line Items &amp; Ledger
              </div>
              <div className="space-y-1.5">
                {order.items.map((it) => (
                  <div
                    key={`${it.product_id}_${it.variant_id ?? "d"}`}
                    className="flex items-center justify-between border-b border-border/60 pb-1"
                  >
                    <div>
                      <div className="font-medium">{it.title}</div>
                      <div className="font-mono text-[10px] text-muted-foreground">
                        {it.sku} × {it.quantity}
                      </div>
                    </div>
                    <span className="font-mono">{formatCents(it.line_total_cents)}</span>
                  </div>
                ))}
              </div>
              <div className="space-y-0.5 pt-1 text-[11px] text-muted-foreground">
                <div className="flex justify-between">
                  <span>Subtotal</span>
                  <span>{formatCents(order.subtotal_cents)}</span>
                </div>
                {order.discount_cents > 0 && (
                  <div className="flex justify-between text-emerald-600 dark:text-emerald-400">
                    <span>Promo ({order.promo_code ?? "DISC"})</span>
                    <span>-{formatCents(order.discount_cents)}</span>
                  </div>
                )}
                <div className="flex justify-between">
                  <span>Shipping</span>
                  <span>{order.shipping_cents ? formatCents(order.shipping_cents) : "$0.00"}</span>
                </div>
                <div className="flex justify-between">
                  <span>Tax</span>
                  <span>{formatCents(order.tax_cents)}</span>
                </div>
                <div className="flex justify-between font-bold text-foreground border-t border-border pt-1">
                  <span>Total</span>
                  <span>{formatCents(order.total_cents)}</span>
                </div>
              </div>
            </div>

            <div className="rounded-xl border border-border bg-card p-3 space-y-2">
              <div className="flex items-center gap-1.5 font-semibold text-[11px] uppercase tracking-wider text-muted-foreground">
                <MapPin className="h-3.5 w-3.5" />
                Destination &amp; Payment
              </div>
              {order.shipping_address ? (
                <div className="space-y-0.5 text-[11px]">
                  <div className="font-medium">{order.shipping_address.label}</div>
                  <div>{order.shipping_address.line1}</div>
                  <div className="text-muted-foreground">
                    {order.shipping_address.city}, {order.shipping_address.country}{" "}
                    {order.shipping_address.postal_code}
                  </div>
                </div>
              ) : (
                <p className="text-[11px] text-muted-foreground">
                  {trackingView?.shipping_destination_summary ||
                    "Express / digital delivery (no street address supplied)."}
                </p>
              )}
              <div className="border-t border-border/60 pt-2 text-[11px] text-muted-foreground space-y-0.5">
                {trackingView?.customer_email_masked && (
                  <div>Receipt Email: {trackingView.customer_email_masked}</div>
                )}
                {trackingView?.payment_method && (
                  <div>Payment Method: {trackingView.payment_method}</div>
                )}
                <div>Placed: {new Date(order.created_at).toLocaleString()}</div>
              </div>

              {!isCustomer && (
                <div className="flex flex-wrap gap-1.5 pt-1">
                  {has("orders:write") &&
                    (order.payment_status === "authorized" ||
                      order.payment_status === "pending") && (
                      <button
                        type="button"
                        disabled={loading}
                        onClick={() => void handleCapturePayment()}
                        className="rounded-md bg-emerald-600 px-2.5 py-1 text-[11px] font-semibold text-white hover:bg-emerald-700 cursor-pointer"
                      >
                        Capture Payment
                      </button>
                    )}
                  {has("payments:refund") && order.payment_status !== "refunded" && (
                    <ConfirmButton
                      label="Full Refund"
                      confirmLabel={`Refund ${formatCents(order.total_cents)}?`}
                      tone="danger"
                      onConfirm={async () => {
                        await onRefundOrder(order.order_id, order.total_cents, "Admin refund");
                        await loadTracking(order.order_id);
                      }}
                    />
                  )}
                  {has("orders:write") &&
                    (order.status === "pending" ||
                      order.status === "confirmed" ||
                      order.status === "processing") && (
                      <ConfirmButton
                        label="Cancel Order"
                        confirmLabel="Confirm Cancel?"
                        tone="warning"
                        onConfirm={async () => {
                          await onCancelOrder(order.order_id);
                          await loadTracking(order.order_id);
                        }}
                      />
                    )}
                </div>
              )}
            </div>
          </div>

          <div className="rounded-xl border border-border bg-card p-3.5 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-1.5 font-semibold text-xs">
                <Truck className="h-4 w-4 text-primary" />
                Shipments &amp; Live Carrier Timeline ({activeShipments.length})
              </div>
            </div>

            {activeShipments.length === 0 ? (
              !isCustomer &&
              has("fulfillment:ship") &&
              order.status !== "cancelled" &&
              order.status !== "refunded" ? (
                <div className="flex flex-wrap items-center gap-2 rounded-lg border border-dashed border-border p-3">
                  <Input
                    aria-label="Shipment carrier"
                    value={shipCarrier}
                    onChange={(e) => setShipCarrier(e.target.value)}
                    placeholder="Carrier"
                    className="w-36 h-7"
                  />
                  <Input
                    aria-label="Tracking number"
                    value={shipTrk}
                    onChange={(e) => setShipTrk(e.target.value)}
                    placeholder="Tracking #"
                    className="w-40 h-7"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      void (async () => {
                        await onFulfillOrder(
                          order.order_id,
                          shipCarrier || "FedEx Priority",
                          shipTrk || `TRK-${Date.now().toString(36).toUpperCase()}`,
                        );
                        await loadTracking(order.order_id);
                      })()
                    }
                    className="inline-flex items-center gap-1 rounded-md bg-primary px-3 py-1.5 text-[11px] font-semibold text-primary-foreground cursor-pointer"
                  >
                    <PackageCheck className="h-3.5 w-3.5" />
                    Ship &amp; Fulfill
                  </button>
                </div>
              ) : (
                <p className="text-muted-foreground">
                  No carrier shipment created yet. Capture payment if pending, then fulfill the order.
                </p>
              )
            ) : (
              <div className="space-y-3">
                {activeShipments.map((shp) => (
                  <div
                    key={shp.shipment_id}
                    className="rounded-lg border border-border/80 bg-background-lighter/50 p-3 space-y-2.5"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <span className="font-semibold">{shp.carrier}</span>
                        <span className="mx-1.5 text-muted-foreground">·</span>
                        <span className="font-mono">{shp.tracking_number}</span>
                      </div>
                      <StatusPill
                        tone={shp.shipment_status === "delivered" ? "success" : "info"}
                      >
                        {shp.shipment_status ?? shp.status}
                      </StatusPill>
                    </div>

                    <ul className="space-y-1 border-t border-border/60 pt-2 text-[11px]">
                      {(shp.events ?? []).length === 0 ? (
                        <li className="text-muted-foreground">Awaiting initial scan event.</li>
                      ) : (
                        (shp.events ?? [])
                          .slice()
                          .reverse()
                          .map((ev) => (
                            <li key={ev.event_id} className="flex flex-wrap items-baseline justify-between gap-2">
                              <span>
                                <strong className="uppercase text-foreground">
                                  {ev.status.replace(/_/g, " ")}
                                </strong>{" "}
                                — {ev.detail}
                              </span>
                              <span className="text-[10px] text-muted-foreground">
                                {new Date(ev.occurred_at).toLocaleString()}
                              </span>
                            </li>
                          ))
                      )}
                    </ul>

                    {!isCustomer && has("fulfillment:ship") && (
                      <div className="flex flex-wrap items-center gap-2 border-t border-border/60 pt-2">
                        <Select
                          aria-label="Carrier scan status"
                          value={scanStatus}
                          onChange={(e) =>
                            setScanStatus(e.target.value as RecordShipmentEventInput["status"])
                          }
                          className="w-40 h-7"
                        >
                          <option value="in_transit">In Transit</option>
                          <option value="out_for_delivery">Out for Delivery</option>
                          <option value="delivered">Delivered</option>
                          <option value="exception">Delivery Exception</option>
                        </Select>
                        <Input
                          aria-label="Carrier scan detail"
                          value={scanDetail}
                          onChange={(e) => setScanDetail(e.target.value)}
                          placeholder="Hub / delivery detail..."
                          className="flex-1 min-w-[180px] h-7"
                        />
                        <button
                          type="button"
                          disabled={loading}
                          onClick={() => void handlePostScan(shp.shipment_id)}
                          className="rounded-md bg-primary px-2.5 py-1 text-[11px] font-semibold text-primary-foreground cursor-pointer"
                        >
                          Post Tracking Update
                        </button>
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>

          {!isCustomer && (has("orders:read") || has("orders:write")) && (
            <div className="rounded-xl border border-border bg-card p-3 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 font-semibold text-[11px] uppercase tracking-wider text-muted-foreground">
                  <Mail className="h-3.5 w-3.5" />
                  Email Operations (Cloudflare Email Service)
                </div>
                {has("orders:write") && (
                  <button
                    type="button"
                    disabled={loading}
                    onClick={() => void handleResendEmail()}
                    className="rounded-md bg-primary px-2.5 py-1 text-[11px] font-semibold text-primary-foreground cursor-pointer disabled:opacity-50"
                  >
                    Send Status Email
                  </button>
                )}
              </div>
              {emailLogs.length === 0 ? (
                <p className="text-[11px] text-muted-foreground">
                  No transactional or inbound emails logged for this order yet.
                </p>
              ) : (
                <ul className="space-y-1.5">
                  {emailLogs.map((em) => (
                    <li
                      key={em.message_id}
                      className="rounded-lg border border-border/80 bg-background-lighter/50 px-2.5 py-2 text-[11px] space-y-1"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="font-medium text-foreground">
                          <span className="uppercase font-mono text-[10px] mr-1.5">
                            {em.direction}
                          </span>
                          {em.template_kind.replace(/_/g, " ")} →{" "}
                          {em.direction === "inbound" ? em.sender_email : em.recipient_email}
                        </span>
                        <StatusPill
                          tone={
                            em.status === "failed"
                              ? "danger"
                              : em.status === "sent_cloudflare" || em.status === "sent_worker_binding"
                                ? "success"
                                : "info"
                          }
                        >
                          {em.status}
                        </StatusPill>
                      </div>
                      <div className="text-muted-foreground truncate">{em.subject}</div>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </div>
      )}
    </Dialog>
  );
}
