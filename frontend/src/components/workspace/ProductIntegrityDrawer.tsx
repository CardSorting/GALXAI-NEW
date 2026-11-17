// [LAYER: UI]
import { useEffect, useState } from "react";
import {
  CheckCircle2,
  ExternalLink,
  History,
  Link2,
  Package,
  RefreshCw,
  Tag,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import {
  ConfirmButton,
  Field,
  Input,
  StatusPill,
  Textarea,
} from "@/components/ui/FormControls";
import { useToast } from "@/components/ui/Toast";
import {
  changeProductSlug,
  formatCents,
  getAdminProductDetail,
  publishProduct,
  resolveProductOffer,
  resolveProductSlugUrl,
  retireProduct,
  rollbackProduct,
  unpublishProduct,
  updateProductDraft,
  type ProductDetailRecord,
  type ResolvedOfferRecord,
  type UrlResolutionRecord,
} from "@/lib/admin-ops-client";

interface ProductIntegrityDrawerProps {
  open: boolean;
  onClose: () => void;
  baseUrl: string;
  siteRef: string;
  token: string;
  tenantBearer?: string;
  productId: string | null;
  canWrite: boolean;
  onMutated: () => Promise<void>;
}

export function ProductIntegrityDrawer({
  open,
  onClose,
  baseUrl,
  siteRef,
  token,
  tenantBearer,
  productId,
  canWrite,
  onMutated,
}: ProductIntegrityDrawerProps) {
  const { toast } = useToast();
  const [section, setSection] = useState<"draft" | "history" | "offer">("draft");
  const [detail, setDetail] = useState<ProductDetailRecord | null>(null);
  const [loading, setLoading] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const [draftTitle, setDraftTitle] = useState("");
  const [draftPrice, setDraftPrice] = useState(0);
  const [draftHtml, setDraftHtml] = useState("");
  const [nextSlug, setNextSlug] = useState("");

  const [offerSf, setOfferSf] = useState("default");
  const [offerMarket, setOfferMarket] = useState("US");
  const [offerPromo, setOfferPromo] = useState("");
  const [offerResult, setOfferResult] = useState<ResolvedOfferRecord | null>(null);
  const [slugTestRes, setSlugTestRes] = useState<UrlResolutionRecord | null>(null);

  const loadDetail = async (pid: string) => {
    setLoading(true);
    setErr(null);
    try {
      const rec = await getAdminProductDetail(baseUrl, siteRef, token, pid, tenantBearer);
      setDetail(rec);
      setDraftTitle(rec.draft_content?.title ?? rec.title);
      setDraftPrice(rec.price_cents);
      setDraftHtml(rec.draft_content?.description_html ?? "");
      setNextSlug(rec.slug ?? "");
    } catch (e) {
      setErr(e instanceof Error ? e.message : "Failed to load product integrity detail.");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (open && productId) {
      setSection("draft");
      setOfferResult(null);
      setSlugTestRes(null);
      setStatusMsg(null);
      void loadDetail(productId);
    }
  }, [open, productId]);

  const runAction = async (fn: () => Promise<void>, successTitle: string) => {
    setErr(null);
    setStatusMsg(null);
    setLoading(true);
    try {
      await fn();
      if (productId) await loadDetail(productId);
      await onMutated();
      setStatusMsg(successTitle);
      toast({ title: successTitle, tone: "success" });
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErr(msg);
      toast({ title: "Catalog update blocked", description: msg, tone: "error" });
    } finally {
      setLoading(false);
    }
  };

  const stateTone =
    detail?.publish_state === "published"
      ? "success"
      : detail?.publish_state === "retired"
        ? "danger"
        : detail?.publish_state === "unpublished"
          ? "warning"
          : "info";

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={detail ? `${detail.title} (${detail.sku})` : "Product Domain Integrity"}
      description="Inspect draft vs. published state, manage canonical URL slugs, rollback snapshots, and verify live storefront offers."
      maxWidthClass="max-w-2xl"
    >
      <div className="space-y-4 max-h-[75vh] overflow-y-auto pr-1">
        {err && (
          <div role="alert" className="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive">
            {err}
          </div>
        )}
        {statusMsg && !err && (
          <div role="status" aria-live="polite" className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-700 dark:text-emerald-300">
            {statusMsg}
          </div>
        )}

        {detail && (
          <>
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border bg-background-lighter/70 p-3">
              <div className="flex flex-wrap items-center gap-2 text-xs">
                <StatusPill tone={stateTone}>{detail.publish_state ?? "published"}</StatusPill>
                <span className="font-mono text-[11px] text-muted-foreground">
                  v{detail.version} · Live v{detail.published_version ?? "—"}
                </span>
                {detail.slug && (
                  <span className="inline-flex items-center gap-1 rounded bg-muted px-2 py-0.5 font-mono text-[10px]">
                    <Link2 className="h-3 w-3 text-muted-foreground" />
                    /{detail.slug}
                  </span>
                )}
              </div>
              {canWrite && detail.publish_state !== "retired" && (
                <div className="flex flex-wrap items-center gap-1.5">
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={loading}
                    onClick={() =>
                      void runAction(async () => {
                        if (detail.publish_state === "published") {
                          await unpublishProduct(baseUrl, siteRef, token, detail.product_id, tenantBearer);
                        } else {
                          await publishProduct(baseUrl, siteRef, token, detail.product_id, tenantBearer);
                        }
                      }, detail.publish_state === "published" ? "Product unpublished" : "Product published")
                    }
                  >
                    {detail.publish_state === "published" ? "Unpublish" : "Publish Draft"}
                  </Button>
                  <ConfirmButton
                    label="Retire"
                    confirmLabel="Confirm Retire?"
                    disabled={loading}
                    onConfirm={() =>
                      runAction(async () => {
                        await retireProduct(baseUrl, siteRef, token, detail.product_id, "Retired in Studio Admin", tenantBearer);
                      }, "Product retired (HTTP 410)")
                    }
                  />
                </div>
              )}
            </div>

            <div role="tablist" aria-label="Product integrity inspector tabs" className="flex items-center gap-1 rounded-lg border border-border bg-background p-0.5">
              {(
                [
                  { id: "draft", label: "Draft & Slug", icon: Package },
                  { id: "history", label: `Versions (${detail.publication_history?.length ?? 0})`, icon: History },
                  { id: "offer", label: "Offer Simulator", icon: Tag },
                ] as const
              ).map((tab) => {
                const Icon = tab.icon;
                const active = section === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    role="tab"
                    aria-selected={active}
                    onClick={() => setSection(tab.id)}
                    className={`flex-1 inline-flex items-center justify-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium cursor-pointer transition-colors ${
                      active ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:text-foreground"
                    }`}
                  >
                    <Icon className="h-3.5 w-3.5" />
                    <span>{tab.label}</span>
                  </button>
                );
              })}
            </div>

            {section === "draft" && (
              <div className="space-y-4">
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    void runAction(async () => {
                      await updateProductDraft(
                        baseUrl,
                        siteRef,
                        token,
                        {
                          product_id: detail.product_id,
                          expected_version: detail.version,
                          price_cents: draftPrice,
                          content: {
                            title: draftTitle,
                            description_html: draftHtml,
                            seo_title: detail.draft_content?.seo_title ?? "",
                            seo_description: detail.draft_content?.seo_description ?? "",
                            media: detail.draft_content?.media ?? [],
                          },
                        },
                        tenantBearer,
                      );
                    }, `Draft saved (v${detail.version + 1})`);
                  }}
                  className="space-y-3 rounded-xl border border-border bg-background p-3.5"
                >
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                    <Field label="Draft Title">
                      <Input
                        value={draftTitle}
                        disabled={!canWrite}
                        onChange={(e) => setDraftTitle(e.target.value)}
                      />
                    </Field>
                    <Field label="Draft Price (cents)" hint={formatCents(draftPrice)}>
                      <Input
                        type="number"
                        min={0}
                        disabled={!canWrite}
                        value={draftPrice}
                        onChange={(e) => setDraftPrice(Number(e.target.value))}
                      />
                    </Field>
                  </div>
                  <Field label="Rich Description HTML (XSS-sanitized on save)">
                    <Textarea
                      rows={3}
                      disabled={!canWrite}
                      value={draftHtml}
                      placeholder="<p>Authoritative specification...</p>"
                      onChange={(e) => setDraftHtml(e.target.value)}
                    />
                  </Field>
                  {canWrite && (
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[11px] text-muted-foreground">
                        Draft edits remain invisible to shoppers until published.
                      </span>
                      <Button type="submit" variant="primary" size="sm" loading={loading}>
                        Save Draft (v{detail.version})
                      </Button>
                    </div>
                  )}
                </form>

                <div className="flex flex-wrap items-end gap-2 rounded-xl border border-border bg-background p-3.5">
                  <Field label="Canonical URL Slug (old slugs emit HTTP 301)" className="flex-1 min-w-44">
                    <Input
                      value={nextSlug}
                      disabled={!canWrite}
                      onChange={(e) => setNextSlug(e.target.value)}
                      placeholder="product-slug"
                    />
                  </Field>
                  {canWrite && (
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={loading || !nextSlug.trim()}
                      onClick={() =>
                        void runAction(async () => {
                          await changeProductSlug(
                            baseUrl,
                            siteRef,
                            token,
                            detail.product_id,
                            { new_slug: nextSlug, expected_version: detail.version },
                            tenantBearer,
                          );
                        }, `Slug updated to /${nextSlug}`)
                      }
                    >
                      Update Slug
                    </Button>
                  )}
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() =>
                      void resolveProductSlugUrl(baseUrl, siteRef, nextSlug || detail.slug || "")
                        .then(setSlugTestRes)
                        .catch(() => {})
                    }
                  >
                    <ExternalLink className="h-3.5 w-3.5" />
                    <span>Test Resolve</span>
                  </Button>
                  {slugTestRes && (
                    <p className="w-full text-[11px] text-muted-foreground">
                      HTTP {slugTestRes.http_status} · {slugTestRes.status}
                      {slugTestRes.canonical_url ? ` → ${slugTestRes.canonical_url}` : ""}
                    </p>
                  )}
                </div>
              </div>
            )}

            {section === "history" && (
              <div className="space-y-2">
                {(detail.publication_history ?? []).length === 0 ? (
                  <p className="py-6 text-center text-xs text-muted-foreground">
                    No published immutable versions yet. Publish a draft to create v1.
                  </p>
                ) : (
                  [...(detail.publication_history ?? [])].reverse().map((snap) => (
                    <div key={snap.version} className="flex items-center justify-between gap-3 rounded-xl border border-border bg-background p-3 text-xs">
                      <div className="space-y-0.5 min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="font-mono font-semibold">v{snap.version}</span>
                          <span className="font-medium truncate">{snap.content.title}</span>
                          {detail.published_version === snap.version && (
                            <StatusPill tone="success">
                              <CheckCircle2 className="h-3 w-3" /> Live
                            </StatusPill>
                          )}
                        </div>
                        <div className="text-[11px] text-muted-foreground">
                          /{snap.slug} · {formatCents(snap.price_cents)} · {snap.published_at.slice(0, 16).replace("T", " ")}
                        </div>
                      </div>
                      {canWrite && detail.published_version !== snap.version && (
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={loading}
                          onClick={() =>
                            void runAction(async () => {
                              await rollbackProduct(baseUrl, siteRef, token, detail.product_id, snap.version, tenantBearer);
                            }, `Rolled back to v${snap.version}`)
                          }
                        >
                          Restore v{snap.version}
                        </Button>
                      )}
                    </div>
                  ))
                )}
              </div>
            )}

            {section === "offer" && (
              <div className="space-y-3 rounded-xl border border-border bg-background p-3.5 text-xs">
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                  <Field label="Storefront ID">
                    <Input value={offerSf} onChange={(e) => setOfferSf(e.target.value)} />
                  </Field>
                  <Field label="Market">
                    <Input value={offerMarket} onChange={(e) => setOfferMarket(e.target.value)} />
                  </Field>
                  <Field label="Promo Code (optional)">
                    <Input value={offerPromo} onChange={(e) => setOfferPromo(e.target.value)} placeholder="WELCOME10" />
                  </Field>
                </div>
                <Button
                  size="sm"
                  variant="primary"
                  onClick={() =>
                    void resolveProductOffer(
                      baseUrl,
                      siteRef,
                      {
                        product_id: detail.product_id,
                        storefront_id: offerSf || "default",
                        market: offerMarket || "US",
                        quantity: 1,
                        promo_code: offerPromo.trim() || undefined,
                      },
                      tenantBearer,
                    )
                      .then(setOfferResult)
                      .catch((e) => setErr(e instanceof Error ? e.message : String(e)))
                  }
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                  <span>Evaluate Authoritative Offer</span>
                </Button>
                {offerResult && (
                  <div className="rounded-lg border border-border bg-card p-3 space-y-1.5">
                    <div className="flex items-center justify-between">
                      <StatusPill tone={offerResult.eligible ? "success" : "danger"}>
                        {offerResult.eligible ? "Eligible" : "Ineligible"}
                      </StatusPill>
                      <span className="font-semibold">
                        {formatCents(offerResult.unit_price_cents)} {offerResult.currency}
                      </span>
                    </div>
                    <div className="text-[11px] text-muted-foreground">
                      Basis: {offerResult.price_basis} · Available: {offerResult.available_qty}
                      {offerResult.promo_discount_cents > 0 ? ` · Promo -${formatCents(offerResult.promo_discount_cents)}` : ""}
                    </div>
                    {offerResult.ineligible_reason && (
                      <div className="text-[11px] text-destructive">{offerResult.ineligible_reason}</div>
                    )}
                    <div className="font-mono text-[10px] text-muted-foreground break-all">
                      {offerResult.offer_key}
                    </div>
                  </div>
                )}
              </div>
            )}
          </>
        )}
      </div>
    </Dialog>
  );
}
