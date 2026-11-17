// [LAYER: UI]
import { useState } from "react";
import { Package, SlidersHorizontal } from "lucide-react";
import { Input, Select, StatusPill } from "@/components/ui/FormControls";
import { useToast } from "@/components/ui/Toast";
import {
  formatCents,
  type CatalogQualityReportRecord,
  type CmsCustomerRecord,
  type CmsProductRecord,
  type CmsPromotionRecord,
  type InventoryLevelRecord,
  type InventoryMovementRecord,
  type ReconcileReportRecord,
} from "@/lib/admin-ops-client";

export interface CmsAdminCatalogSectionProps {
  isCustomer: boolean;
  permissions: string[];
  customers: CmsCustomerRecord[];
  suppliers: { supplier_id: string; name: string; contact_email: string; lead_time_days: number }[];
  products: CmsProductRecord[];
  warehouses: { warehouse_id: string; code: string; name: string; location: string }[];
  inventory: InventoryLevelRecord[];
  movements: InventoryMovementRecord[];
  promotions: CmsPromotionRecord[];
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
}

export function CmsAdminCatalogSection({
  isCustomer,
  permissions,
  customers,
  suppliers,
  products,
  warehouses,
  inventory,
  movements,
  promotions,
  onCreateSupplier,
  onCreateProduct,
  onAdjustInventory,
  onTransferInventory,
  onExpireReservations,
  onCreatePromotion,
  onPlaceOrder,
  onToggleProductPublish,
  onRebuildProjections,
  onReconcileProjections,
  onInspectCatalogQuality,
  onOpenProductIntegrity,
}: CmsAdminCatalogSectionProps) {
  const { toast } = useToast();
  const has = (p: string) => permissions.includes(p);

  const [err, setErr] = useState<string | null>(null);
  const [orderCustId, setOrderCustId] = useState(customers[0]?.customer_id ?? "");
  const [catalogQuery, setCatalogQuery] = useState("");
  const [catalogStateFilter, setCatalogStateFilter] = useState("all");
  const [qualityReport, setQualityReport] = useState<CatalogQualityReportRecord | null>(null);

  const [pSku, setPSku] = useState("");
  const [pTitle, setPTitle] = useState("");
  const [pSlug, setPSlug] = useState("");
  const [pPubState, setPPubState] = useState<"published" | "draft">("published");
  const [pPriceCents, setPPriceCents] = useState(4900);
  const [pStock, setPStock] = useState(10);

  const [sName, setSName] = useState("");
  const [sEmail, setSEmail] = useState("");
  const [sLead, setSLead] = useState(3);

  const [xferProductId, setXferProductId] = useState(products[0]?.product_id ?? "");
  const [xferFromWh, setXferFromWh] = useState(warehouses[0]?.warehouse_id ?? "wh_primary");
  const [xferToWh, setXferToWh] = useState(warehouses[1]?.warehouse_id ?? "wh_east");
  const [xferQty, setXferQty] = useState(2);

  const [promoCode, setPromoCode] = useState("");
  const [promoKind, setPromoKind] = useState<"percent_bps" | "fixed_cents">("percent_bps");
  const [promoValue, setPromoValue] = useState(15);

  const run = async (fn: () => Promise<void>, successTitle?: string) => {
    setErr(null);
    try {
      await fn();
      if (successTitle) toast({ title: successTitle, tone: "success" });
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErr(msg);
      toast({ title: "Catalog action failed", description: msg, tone: "error" });
    }
  };

  const cq = catalogQuery.trim().toLowerCase();
  const filteredProducts = products.filter((p) => {
    const pState = p.publish_state ?? "published";
    if (catalogStateFilter !== "all" && pState !== catalogStateFilter) return false;
    if (!cq) return true;
    return (
      p.title.toLowerCase().includes(cq) ||
      p.sku.toLowerCase().includes(cq) ||
      (p.slug ?? "").toLowerCase().includes(cq)
    );
  });

  return (
    <div className="space-y-4">
      {err && <div role="alert" className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
      {qualityReport && (
        <div role="status" className="rounded-xl border border-border bg-card px-4 py-2.5 text-xs space-y-1.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span>
              <strong>Catalog Quality:</strong> {qualityReport.findings.length} finding(s) · {qualityReport.events_count} outbox event(s) · Index v{qualityReport.projections.source_version}
            </span>
            <button type="button" onClick={() => setQualityReport(null)} className="text-[11px] text-muted-foreground underline cursor-pointer">
              Dismiss
            </button>
          </div>
          {qualityReport.findings.length > 0 && (
            <ul className="space-y-1 border-t border-border/60 pt-1.5">
              {qualityReport.findings.slice(0, 3).map((f) => (
                <li key={f.finding_id} className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground">
                  <span>
                    <strong className="uppercase text-foreground">{f.severity}</strong> ({f.category}): {f.message}
                  </span>
                  {onOpenProductIntegrity && f.product_id && (
                    <button
                      type="button"
                      onClick={() => onOpenProductIntegrity(f.product_id)}
                      className="text-primary underline underline-offset-2 cursor-pointer"
                    >
                      Inspect
                    </button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="lg:col-span-2 rounded-xl border border-border bg-card p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <Package className="h-4 w-4 text-primary" />
              <h2 className="text-sm font-semibold">Products &amp; Inventory ({filteredProducts.length})</h2>
              {has("catalog:write") && onRebuildProjections && (
                <button
                  type="button"
                  onClick={() => void run(onRebuildProjections, "Search projection rebuilt")}
                  className="rounded-md border border-border px-2 py-0.5 text-[11px] hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                >
                  Rebuild Index
                </button>
              )}
              {has("catalog:write") && onReconcileProjections && (
                <button
                  type="button"
                  onClick={() =>
                    void run(async () => {
                      const rep = await onReconcileProjections();
                      toast({
                        title: rep.repaired_count > 0 ? `Repaired ${rep.repaired_count} index drift(s)` : "Search projection in sync",
                        tone: "info",
                      });
                    })
                  }
                  className="rounded-md border border-border px-2 py-0.5 text-[11px] hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                >
                  Reconcile
                </button>
              )}
              {has("catalog:read") && onInspectCatalogQuality && (
                <button
                  type="button"
                  onClick={() => void run(async () => setQualityReport(await onInspectCatalogQuality()), "Quality scan refreshed")}
                  className="rounded-md border border-border px-2 py-0.5 text-[11px] hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                >
                  Quality Check
                </button>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <Input
                aria-label="Filter catalog products"
                value={catalogQuery}
                onChange={(e) => setCatalogQuery(e.target.value)}
                placeholder="Filter SKU, title, slug…"
                className="w-40 h-7 text-[11px]"
              />
              <Select
                aria-label="Filter by publish state"
                value={catalogStateFilter}
                onChange={(e) => setCatalogStateFilter(e.target.value)}
                className="w-28 h-7 text-[11px]"
              >
                <option value="all">All states</option>
                <option value="published">Published</option>
                <option value="draft">Draft</option>
                <option value="validated">Validated</option>
                <option value="approved">Approved</option>
                <option value="scheduled">Scheduled</option>
                <option value="unpublished">Unpublished</option>
                <option value="retired">Retired</option>
              </Select>
              {!isCustomer && has("orders:write") && (
                customers.length > 0 ? (
                  <Select
                    aria-label="Select customer for quick order"
                    value={orderCustId || customers[0]?.customer_id || ""}
                    onChange={(e) => setOrderCustId(e.target.value)}
                    className="w-36 h-7 text-[11px]"
                  >
                    {customers.map((c) => (
                      <option key={c.customer_id} value={c.customer_id}>
                        For: {c.name}
                      </option>
                    ))}
                  </Select>
                ) : (
                  <span className="rounded-md border border-border/80 bg-muted/40 px-2 py-1 text-[10px] text-muted-foreground">
                    Add customer first for quick order
                  </span>
                )
              )}
            </div>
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
                {filteredProducts.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="py-6 text-center text-muted-foreground">
                      No catalog products match the current filter.
                    </td>
                  </tr>
                ) : filteredProducts.map((p) => {
                  const whLevels = inventory.filter((i) => i.product_id === p.product_id);
                  const totalOnHand = whLevels.reduce((sum, i) => sum + i.on_hand, 0);
                  const totalReserved = whLevels.reduce((sum, i) => sum + i.reserved, 0);
                  const totalDamaged = whLevels.reduce((sum, i) => sum + (i.damaged ?? 0), 0);
                  const totalQuarantined = whLevels.reduce((sum, i) => sum + (i.quarantined ?? 0), 0);
                  const avail = whLevels.reduce(
                    (sum, i) =>
                      sum + Math.max(0, i.on_hand - i.reserved - (i.damaged ?? 0) - (i.quarantined ?? 0)),
                    0,
                  );
                  const hasOrderCustomer = isCustomer || customers.length > 0;
                  const canOrder = hasOrderCustomer && avail > 0 && (!p.publish_state || p.publish_state === "published");
                  const extra =
                    totalDamaged > 0 || totalQuarantined > 0
                      ? ` · ${totalDamaged} dmg · ${totalQuarantined} quar`
                      : "";
                  const tone =
                    p.publish_state === "retired"
                      ? "danger"
                      : p.publish_state === "unpublished"
                        ? "warning"
                        : p.publish_state === "draft" ||
                            p.publish_state === "validated" ||
                            p.publish_state === "approved" ||
                            p.publish_state === "scheduled"
                          ? "info"
                          : "success";
                  return (
                    <tr key={p.product_id} className="border-b border-border/60">
                      <td className="py-2 pr-2">
                        <div className="font-medium flex items-center gap-1.5 flex-wrap">
                          <span>{p.title}</span>
                          {p.publish_state && <StatusPill tone={tone}>{p.publish_state}</StatusPill>}
                        </div>
                        <div className="font-mono text-[10px] text-muted-foreground">
                          {p.sku}{p.slug ? ` · /${p.slug}` : ""}
                        </div>
                      </td>
                      <td className="py-2 pr-2 font-medium tabular-nums">{formatCents(p.price_cents)}</td>
                      <td className="py-2 pr-2">
                        {whLevels.length > 0 ? `${totalOnHand} hand · ${totalReserved} rsv · ${avail} avail${extra}` : "0"}
                      </td>
                      <td className="py-2 flex flex-wrap gap-1.5">
                        {!isCustomer && has("catalog:read") && onOpenProductIntegrity && (
                          <button
                            type="button"
                            onClick={() => onOpenProductIntegrity(p.product_id)}
                            className="inline-flex items-center gap-1 rounded-md border border-primary/35 bg-primary/8 px-2 py-1 text-[11px] font-medium text-primary hover:bg-primary/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                          >
                            <SlidersHorizontal className="h-3 w-3" />
                            <span>Inspect</span>
                          </button>
                        )}
                        {(isCustomer || has("orders:write")) && (
                          <button
                            type="button"
                            disabled={!canOrder}
                            title={
                              !hasOrderCustomer
                                ? "Add a customer in Customers tab before placing a staff order"
                                : !canOrder
                                  ? "Product must be published and in stock"
                                  : "Place 1-unit order"
                            }
                            onClick={() =>
                              void run(() =>
                                onPlaceOrder(
                                  isCustomer ? undefined : orderCustId || customers[0]?.customer_id,
                                  p.product_id,
                                  1,
                                ),
                                `Ordered 1x ${p.sku}`,
                              )
                            }
                            className="rounded-md bg-primary px-2 py-1 text-[11px] font-semibold text-primary-foreground disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
                          >
                            Order 1
                          </button>
                        )}
                        {has("inventory:adjust") && (
                          <button
                            type="button"
                            onClick={() =>
                              void run(() => onAdjustInventory(p.product_id, 10, "Studio warehouse restock"), `Added +10 stock for ${p.sku}`)
                            }
                            className="rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted cursor-pointer"
                          >
                            +10 Stock
                          </button>
                        )}
                        {has("catalog:write") && onToggleProductPublish && p.publish_state !== "retired" && (
                          <button
                            type="button"
                            onClick={() =>
                              void run(() =>
                                onToggleProductPublish(
                                  p.product_id,
                                  p.publish_state !== "published",
                                ),
                                p.publish_state === "published" ? `Unpublished ${p.sku}` : `Published ${p.sku}`,
                              )
                            }
                            className="rounded-md border border-border px-2 py-1 text-[11px] hover:bg-muted cursor-pointer"
                          >
                            {p.publish_state === "published" ? "Unpublish" : "Publish"}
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
                  slug: pSlug.trim() || undefined,
                  publish_state: pPubState,
                  price_cents: pPriceCents,
                  initial_stock: pStock,
                });
                setPSku("");
                setPTitle("");
                setPSlug("");
              }, `Created product ${pSku.toUpperCase()}`);
            }}
            className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs h-fit"
          >
            <h3 className="text-sm font-semibold">Add Catalog Product &amp; SKU</h3>
            <Input required aria-label="Product SKU" value={pSku} onChange={(e) => setPSku(e.target.value)} placeholder="SKU (e.g. ZN-SUITE-99)" />
            <Input required aria-label="Product Title" value={pTitle} onChange={(e) => setPTitle(e.target.value)} placeholder="Product Title" />
            <Input aria-label="Canonical URL slug (optional)" value={pSlug} onChange={(e) => setPSlug(e.target.value)} placeholder="URL slug (optional, e.g. zent-suite)" />
            <label className="block space-y-1">
              <div className="flex justify-between text-[11px] text-muted-foreground">
                <span>Unit Price (cents)</span>
                <span className="font-semibold text-foreground">{formatCents(pPriceCents)}</span>
              </div>
              <Input type="number" min={0} value={pPriceCents} onChange={(e) => setPPriceCents(Number(e.target.value))} />
            </label>
            <div className="grid grid-cols-2 gap-2">
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">Initial Stock</span>
                <Input type="number" min={0} value={pStock} onChange={(e) => setPStock(Number(e.target.value))} />
              </label>
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">Initial State</span>
                <Select aria-label="Initial publish state" value={pPubState} onChange={(e) => setPPubState(e.target.value as "published" | "draft")}>
                  <option value="published">Published Live</option>
                  <option value="draft">Draft Only</option>
                </Select>
              </label>
            </div>
            <button type="submit" className="w-full rounded-lg bg-primary py-2 font-semibold text-primary-foreground hover:opacity-90 cursor-pointer">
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
                  }, "Supplier added");
                }}
                className="grid grid-cols-3 gap-2 pt-2"
              >
                <Input required aria-label="Supplier Name" value={sName} onChange={(e) => setSName(e.target.value)} placeholder="Supplier Name" className="h-7" />
                <Input required type="email" aria-label="Supplier Email" value={sEmail} onChange={(e) => setSEmail(e.target.value)} placeholder="supply@vendor.io" className="h-7" />
                <div className="flex gap-1">
                  <Input type="number" min={1} value={sLead} onChange={(e) => setSLead(Number(e.target.value))} aria-label="Lead days" className="w-14 h-7" />
                  <button
                    type="submit"
                    aria-label="Add supplier"
                    className="flex-1 rounded-md bg-primary px-2 py-1 font-semibold text-primary-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                  >
                    Add
                  </button>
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
                    onClick={() => void run(() => onExpireReservations(), "Expired reservations swept")}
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
                      "Warehouse stock transferred",
                    );
                  }}
                  className="grid grid-cols-2 gap-2 pt-1"
                >
                  <Select aria-label="Product SKU for transfer" value={xferProductId || products[0].product_id} onChange={(e) => setXferProductId(e.target.value)} className="h-7">
                    {products.map((p) => <option key={p.product_id} value={p.product_id}>{p.sku}</option>)}
                  </Select>
                  <Input type="number" min={1} aria-label="Transfer quantity" value={xferQty} onChange={(e) => setXferQty(Number(e.target.value))} className="h-7" />
                  <Select aria-label="Source warehouse" value={xferFromWh} onChange={(e) => setXferFromWh(e.target.value)} className="h-7">
                    {warehouses.map((w) => <option key={w.warehouse_id} value={w.warehouse_id}>From: {w.code}</option>)}
                  </Select>
                  <Select aria-label="Destination warehouse" value={xferToWh} onChange={(e) => setXferToWh(e.target.value)} className="h-7">
                    {warehouses.map((w) => <option key={w.warehouse_id} value={w.warehouse_id}>To: {w.code}</option>)}
                  </Select>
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
                    <span className="text-muted-foreground">
                      {pr.kind === "percent_bps"
                        ? `${(pr.value / 100).toFixed(pr.value % 100 === 0 ? 0 : 1)}% off`
                        : `${formatCents(pr.value)} off`}{" "}
                      · {pr.used_count ?? 0} used
                    </span>
                  </div>
                ))}
              </div>
              {has("promotions:write") && onCreatePromotion && (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const apiVal = promoKind === "percent_bps" ? Math.round(promoValue * 100) : promoValue;
                    void run(async () => {
                      await onCreatePromotion({ code: promoCode, kind: promoKind, value: apiVal });
                      setPromoCode("");
                    }, `Created promo ${promoCode.toUpperCase()}`);
                  }}
                  className="grid grid-cols-3 gap-2 pt-1"
                >
                  <Input required aria-label="Promo code" value={promoCode} onChange={(e) => setPromoCode(e.target.value)} placeholder="SAVE20" className="uppercase h-7" />
                  <Select aria-label="Discount kind" value={promoKind} onChange={(e) => setPromoKind(e.target.value as "percent_bps" | "fixed_cents")} className="h-7">
                    <option value="percent_bps">% Off</option>
                    <option value="fixed_cents">Cents Off</option>
                  </Select>
                  <div className="flex gap-1">
                    <Input
                      type="number"
                      min={1}
                      max={promoKind === "percent_bps" ? 100 : undefined}
                      aria-label={promoKind === "percent_bps" ? "Percent off (1-100)" : "Cents off"}
                      value={promoValue}
                      onChange={(e) => setPromoValue(Number(e.target.value))}
                      className="w-16 h-7"
                    />
                    <button
                      type="submit"
                      aria-label="Add promotion"
                      className="flex-1 rounded-md bg-primary px-2 py-1 font-semibold text-primary-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                    >
                      Add
                    </button>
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
