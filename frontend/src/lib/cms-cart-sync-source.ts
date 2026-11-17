// [LAYER: UI]
//! Reusable localStorage-backed cart backup & server synchronization + magic tracking link helpers
//! embedded into generated CMS React portals (`cms-portal-source.ts` / `cms-order-views-source.ts`).

export function buildCmsCartSyncSource(): string {
  return `  const portalCartBackupKey = "galxai_cart_backup_" + (liveSlug || "preview");
  const didAttemptCartSyncRef = React.useRef<boolean>(false);

  const saveLocalCartBackup = (items: ClientPortalCartItem[], promo?: string) => {
    try {
      if (!Array.isArray(items) || items.length === 0) {
        localStorage.removeItem(portalCartBackupKey);
        return;
      }
      const compact = items
        .filter((i: ClientPortalCartItem) => i && i.product_id && i.quantity > 0)
        .map((i: ClientPortalCartItem) => ({
          product_id: i.product_id,
          variant_id: i.variant_id || undefined,
          quantity: i.quantity,
        }));
      if (compact.length === 0) {
        localStorage.removeItem(portalCartBackupKey);
        return;
      }
      localStorage.setItem(
        portalCartBackupKey,
        JSON.stringify({
          items: compact,
          promo_code: promo && promo.trim() ? promo.trim() : undefined,
          updated_at: new Date().toISOString(),
        }),
      );
    } catch {}
  };

  const syncLocalCartBackupIfEmpty = async (tokOverride: string): Promise<ClientPortalCartItem[] | null> => {
    if (!liveSlug || didAttemptCartSyncRef.current) return null;
    didAttemptCartSyncRef.current = true;
    try {
      const raw = localStorage.getItem(portalCartBackupKey);
      if (!raw) return null;
      const parsed = JSON.parse(raw);
      const items = parsed && Array.isArray(parsed.items) ? parsed.items : [];
      if (items.length === 0) return null;
      const headers: Record<string, string> = {
        "content-type": "application/json",
        "x-cart-token": guestCartId,
      };
      if (tokOverride) headers["x-portal-token"] = tokOverride;
      const res = await fetch("/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/cart/sync", {
        method: "POST",
        headers,
        body: JSON.stringify({
          items,
          promo_code: typeof parsed.promo_code === "string" ? parsed.promo_code : undefined,
          merge_mode: "if_empty",
        }),
      });
      if (!res.ok) return null;
      const synced = await res.json().catch(() => null);
      if (synced && Array.isArray(synced.items)) {
        saveLocalCartBackup(synced.items, typeof parsed.promo_code === "string" ? parsed.promo_code : "");
        return synced.items;
      }
    } catch {}
    return null;
  };`;
}

export function buildCmsMagicLinkRuntimeSource(): string {
  return `  const requestClientOrderMagicLink = async (orderId: string) => {
    const cleanId = orderId.trim();
    if (!cleanId) {
      setOrderTrackingErr("Enter an Order ID to email a tracking link.");
      return;
    }
    setOrderTrackingErr("");
    setPortalErr("");
    if (!liveSlug) {
      setPortalMsg("Preview mode: tracking link email would be dispatched via Cloudflare Email Service for " + cleanId + ".");
      return;
    }
    try {
      const res = await fetch(
        "/v1/cms/sites/" + encodeURIComponent(liveSlug) + "/ops/orders/" + encodeURIComponent(cleanId) + "/request-link",
        { method: "POST" },
      );
      const data = await res.json().catch(() => null);
      if (!res.ok) {
        setOrderTrackingErr((data && data.error && data.error.message) || "Unable to request tracking link (" + res.status + ").");
        return;
      }
      setPortalMsg(
        (data && data.message) ||
          "If a matching order exists, a one-click tracking link has been emailed via Cloudflare Email Service.",
      );
    } catch {
      setOrderTrackingErr("Network error requesting order tracking link.");
    }
  };`;
}
