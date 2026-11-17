// [LAYER: UI]
import { useCallback, useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import { CmsAdminAuthBar } from "@/components/workspace/CmsAdminAuthBar";
import { CmsAdminCommerceView } from "@/components/workspace/CmsAdminCommerceView";
import { CmsAdminRbacView } from "@/components/workspace/CmsAdminRbacView";
import { CmsAdminSupportView } from "@/components/workspace/CmsAdminSupportView";
import { ProductIntegrityDrawer } from "@/components/workspace/ProductIntegrityDrawer";
import { WorkspaceSubHeader } from "@/components/workspace/WorkspaceSubHeader";
import { Link, useParams, useSearchParams } from "react-router-dom";
import {
  createPromotion,
  expireReservations,
  formatCents,
  getCatalogQuality,
  portalFetch,
  publishProduct,
  rebuildProductProjections,
  reconcileProductProjections,
  resolveApiBase,
  resolveException,
  resolveTenantBearer,
  transferInventory,
  unpublishProduct,
  type AuthSessionResponse,
  type CustomerDetailResponse,
  type OpsWorkspaceSnapshot,
} from "@/lib/admin-ops-client";
import type { AppSettings, BuilderApp } from "@/types/galxai";

interface CmsAdminPanelProps {
  apps: BuilderApp[];
  settings: AppSettings;
}

type AdminTab = "overview" | "customers" | "catalog" | "orders" | "tickets" | "returns" | "tasks" | "rbac" | "audit";

export function CmsAdminPanel({ apps, settings }: CmsAdminPanelProps) {
  const { appId = "" } = useParams<{ appId: string }>();
  const nowIso = new Date().toISOString();
  const matchedApp = apps.find((a) => a.id === appId);
  const appMissing = Boolean(appId && !matchedApp && apps.length > 0);
  const app: BuilderApp = matchedApp ?? {
    id: appId,
    name: appId || "CMS App",
    description: "",
    model: "claude-sonnet-4-5",
    pool_id: "default",
    status: "Succeeded",
    versions: [],
    activeVersion: 1,
    files: [],
    messages: [],
    created_at: nowIso,
    updated_at: nowIso,
  };
  const siteRef = app.published?.isPublished && app.published.slug ? app.published.slug : app.id;
  const baseUrl = resolveApiBase(settings);
  const tenantBearer = resolveTenantBearer(settings);
  const storageKey = `galxai_studio_portal_tok_${app.id}`;

  const [token, setToken] = useState<string>(() => {
    try {
      return localStorage.getItem(storageKey) || "";
    } catch {
      return "";
    }
  });
  const [session, setSession] = useState<AuthSessionResponse | null>(null);
  const [snapshot, setSnapshot] = useState<OpsWorkspaceSnapshot | null>(null);
  const [searchParams, setSearchParams] = useSearchParams();
  const rawTab = searchParams.get("tab") as AdminTab | null;
  const tab: AdminTab = rawTab && ["overview", "customers", "catalog", "orders", "tickets", "returns", "tasks", "rbac", "audit"].includes(rawTab)
    ? rawTab
    : "overview";
  const selectedOrderId = searchParams.get("order");
  const setTab = useCallback(
    (next: AdminTab) => setSearchParams({ tab: next }, { replace: true }),
    [setSearchParams],
  );
  const selectOrder = useCallback(
    (oid: string | null) =>
      setSearchParams(oid ? { tab: "orders", order: oid } : { tab: "orders" }, { replace: true }),
    [setSearchParams],
  );
  const [inspectProductId, setInspectProductId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [curPassword, setCurPassword] = useState("");
  const [nextPassword, setNextPassword] = useState("");
  const [pwdMsg, setPwdMsg] = useState<string | null>(null);

  const persistToken = useCallback(
    (tok: string) => {
      setToken(tok);
      try {
        if (tok) localStorage.setItem(storageKey, tok);
        else localStorage.removeItem(storageKey);
      } catch {}
    },
    [storageKey],
  );

  const siteFetch = useCallback(
    <T,>(
      path: string,
      opts: { method?: string; portalToken?: string; body?: unknown } = {},
    ) => portalFetch<T>(baseUrl, siteRef, path, { tenantBearer, ...opts }),
    [baseUrl, siteRef, tenantBearer],
  );

  const loadSnapshot = useCallback(
    async (tok: string) => {
      if (!tok || !siteRef) return;
      setBusy(true);
      setError(null);
      try {
        const [me, snap] = await Promise.all([
          siteFetch<AuthSessionResponse>("/auth/me", { portalToken: tok }),
          siteFetch<OpsWorkspaceSnapshot>("/ops/overview", { portalToken: tok }),
        ]);
        setSession(me);
        setSnapshot(snap);
      } catch (e) {
        persistToken("");
        setSession(null);
        setSnapshot(null);
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        setBusy(false);
      }
    },
    [persistToken, siteFetch, siteRef],
  );

  const handleOwnerSso = useCallback(async () => {
    if (!siteRef) return;
    setBusy(true);
    setError(null);
    try {
      const auth = await siteFetch<AuthSessionResponse>("/auth/owner-sso", {
        method: "POST",
      });
      persistToken(auth.token);
      setSession(auth);
      await loadSnapshot(auth.token);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }, [loadSnapshot, persistToken, siteFetch, siteRef]);

  useEffect(() => {
    if (appMissing) {
      setError(null);
      return;
    }
    let storedTok = "";
    try {
      storedTok = localStorage.getItem(storageKey) || "";
    } catch {
      storedTok = "";
    }
    setToken(storedTok);
    setSession(null);
    setSnapshot(null);
    if (storedTok) {
      void loadSnapshot(storedTok);
    } else if (siteRef) {
      void handleOwnerSso();
    }
  }, [storageKey, siteRef, appMissing]);

  const handleLogin = async (email: string, password: string, required_portal: "admin" | "customer") => {
    const auth = await siteFetch<AuthSessionResponse>("/auth/login", {
      method: "POST",
      body: { email, password, required_portal },
    });
    persistToken(auth.token);
    setSession(auth);
    await loadSnapshot(auth.token);
  };

  const handleRegisterCustomer = async (display_name: string, email: string, password: string) => {
    const auth = await siteFetch<AuthSessionResponse>("/auth/register", {
      method: "POST",
      body: { display_name, email, password },
    });
    persistToken(auth.token);
    setSession(auth);
    await loadSnapshot(auth.token);
  };

  const handleLogout = async () => {
    if (token) {
      await siteFetch("/auth/logout", { method: "POST", portalToken: token }).catch(
        () => {},
      );
    }
    persistToken("");
    setSession(null);
    setSnapshot(null);
  };

  const perms = snapshot?.viewer_permissions ?? [];
  const isStaff = snapshot?.viewer.account_kind === "staff";
  const has = (p: string) => perms.includes(p);

  const navTabs: { id: AdminTab; label: string; badge?: number; visible: boolean }[] = isStaff
    ? [
        { id: "overview", label: "Overview", visible: true },
        { id: "customers", label: "Customers", visible: has("customers:read") },
        { id: "catalog", label: "Catalog & Inventory", visible: has("catalog:read") || has("inventory:read") },
        { id: "orders", label: "Orders & Fulfillment", visible: has("orders:read") || has("fulfillment:ship") },
        { id: "tickets", label: "Support Tickets", badge: snapshot?.counters.open_tickets, visible: has("tickets:read") },
        {
          id: "returns",
          label: "Returns & Refunds",
          badge: snapshot?.counters.pending_returns,
          visible: has("orders:read") || has("returns:approve") || has("payments:refund"),
        },
        {
          id: "tasks",
          label: "Tasks & Exceptions",
          badge: (snapshot?.counters.open_tasks ?? 0) + (snapshot?.counters.open_exceptions ?? 0),
          visible: has("tasks:write") || isStaff,
        },
        { id: "rbac", label: "Users & RBAC", visible: has("users:read") },
        { id: "audit", label: "Audit Log", visible: has("audit:read") },
      ]
    : [
        { id: "overview", label: "Customer Account Overview", visible: Boolean(snapshot) },
        { id: "catalog", label: "Shop Catalog", visible: Boolean(snapshot) },
        { id: "orders", label: "My Orders & Tracking", visible: Boolean(snapshot) },
        { id: "tickets", label: "My Support Tickets", visible: Boolean(snapshot) },
        { id: "returns", label: "My Returns", visible: Boolean(snapshot) },
      ];

  const visibleTabs = navTabs.filter((t) => t.visible);
  const activeTab = visibleTabs.some((t) => t.id === tab) ? tab : "overview";

  return (
    <div className="flex h-full flex-col overflow-hidden bg-background">
      <WorkspaceSubHeader
        appId={app.id}
        apps={apps}
        currentMode="admin"
        subtitle="Customer Auth, Staff RBAC, Unified Commerce & Commission 18 Product Integrity"
      />
      <CmsAdminAuthBar
        app={app}
        siteRef={siteRef}
        session={session}
        busy={busy}
        onOwnerSso={handleOwnerSso}
        onLogin={handleLogin}
        onRegisterCustomer={handleRegisterCustomer}
        onLogout={handleLogout}
      />

      <div className="flex-1 overflow-y-auto p-4 sm:p-6 space-y-5">
        {appMissing && (
          <div
            role="alert"
            className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-amber-500/35 bg-amber-500/10 px-4 py-2.5 text-xs text-amber-800 dark:text-amber-300"
          >
            <span>
              App <code className="font-mono font-semibold">{appId}</code> is not in the active workspace list. Switch to an existing app or return to Studio.
            </span>
            <div className="flex items-center gap-2">
              <Link
                to={`/admin/${apps[0].id}`}
                className="rounded-lg border border-amber-500/40 bg-background px-2.5 py-1 font-medium text-foreground hover:bg-muted"
              >
                Open {apps[0].name}
              </Link>
              <Link
                to="/studio"
                className="rounded-lg bg-primary px-2.5 py-1 font-medium text-primary-foreground hover:opacity-90"
              >
                Go to Studio
              </Link>
            </div>
          </div>
        )}
        {error && (
          <div role="alert" className="rounded-xl border border-destructive/30 bg-destructive/10 px-4 py-3 text-xs text-destructive">
            {error}
          </div>
        )}

        {!snapshot ? (
          busy ? (
            <div
              role="status"
              aria-live="polite"
              className="rounded-2xl border border-border bg-card p-8 text-center space-y-2"
            >
              <RefreshCw className="mx-auto h-5 w-5 animate-spin text-primary" />
              <p className="text-sm font-medium text-foreground">
                Connecting to {app.name} Operations…
              </p>
              <p className="text-xs text-muted-foreground">
                Verifying session boundary and loading tenant snapshot.
              </p>
            </div>
          ) : (
            <div className="rounded-2xl border border-border bg-card p-8 text-center space-y-3">
              <p className="text-sm font-medium text-foreground">
                Authenticate to inspect {app.name} Operations &amp; RBAC
              </p>
              <p className="text-xs text-muted-foreground">
                Click <strong>Owner SSO</strong> for instant Site Owner access, or test separated{" "}
                <strong>Staff Role</strong> and <strong>Customer CMS User</strong> logins above.
              </p>
              <button
                type="button"
                onClick={() => void handleOwnerSso()}
                className="rounded-lg bg-primary px-4 py-2 text-xs font-semibold text-primary-foreground cursor-pointer"
              >
                Sign in with Owner SSO
              </button>
            </div>
          )
        ) : (
          <>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div
                role="tablist"
                aria-label="Operations sections"
                className="flex items-center gap-1 overflow-x-auto no-scrollbar max-w-full rounded-xl border border-border bg-card p-1"
              >
                {visibleTabs.map((t, idx) => (
                  <button
                    key={t.id}
                    id={`admin-tab-${t.id}`}
                    type="button"
                    role="tab"
                    aria-selected={activeTab === t.id}
                    aria-controls={`admin-panel-${t.id}`}
                    onClick={() => setTab(t.id)}
                    onKeyDown={(e) => {
                      let nextIdx: number | null = null;
                      if (e.key === "ArrowRight") nextIdx = (idx + 1) % visibleTabs.length;
                      else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + visibleTabs.length) % visibleTabs.length;
                      else if (e.key === "Home") nextIdx = 0;
                      else if (e.key === "End") nextIdx = visibleTabs.length - 1;
                      if (nextIdx !== null) {
                        e.preventDefault();
                        setTab(visibleTabs[nextIdx].id);
                        (e.currentTarget.parentElement?.children[nextIdx] as HTMLElement | undefined)?.focus();
                      }
                    }}
                    className={
                      activeTab === t.id
                        ? "inline-flex shrink-0 items-center gap-1.5 rounded-lg bg-primary px-3 py-1.5 text-xs font-semibold text-primary-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                        : "inline-flex shrink-0 items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                    }
                  >
                    <span>{t.label}</span>
                    {typeof t.badge === "number" && t.badge > 0 && (
                      <span
                        className={
                          activeTab === t.id
                            ? "rounded-full bg-primary-foreground/20 px-1.5 py-0.2 font-mono text-[10px]"
                            : "rounded-full bg-muted px-1.5 py-0.2 font-mono text-[10px] text-foreground"
                        }
                      >
                        {t.badge}
                      </span>
                    )}
                  </button>
                ))}
              </div>
              <button
                type="button"
                onClick={() => void loadSnapshot(token)}
                className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-card px-2.5 py-1.5 text-xs text-muted-foreground hover:text-foreground cursor-pointer"
              >
                <RefreshCw className="h-3.5 w-3.5" />
                <span>Refresh</span>
              </button>
            </div>

            <div
              id={`admin-panel-${activeTab}`}
              role="tabpanel"
              aria-labelledby={`admin-tab-${activeTab}`}
              className="focus:outline-none"
            >
            {activeTab === "overview" && (
              <div className="space-y-4">
                <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
                  <div className="rounded-xl border border-border bg-card p-4">
                    <div className="text-[11px] text-muted-foreground">Active Portal Boundary</div>
                    <div className="mt-1 text-lg font-bold text-foreground">
                      {isStaff ? "Staff Admin" : "Customer Member"}
                    </div>
                    <div className="text-[11px] font-mono text-primary">{snapshot.viewer.role}</div>
                  </div>
                  <div className="rounded-xl border border-border bg-card p-4">
                    <div className="text-[11px] text-muted-foreground">Orders &amp; Gross Revenue</div>
                    <div className="mt-1 text-lg font-bold text-foreground">
                      {snapshot.counters.total_orders} · {formatCents(snapshot.counters.total_revenue_cents)}
                    </div>
                    <div className="text-[11px] text-muted-foreground">
                      Refunded: {formatCents(snapshot.counters.total_refunded_cents)}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => setTab("tickets")}
                    className="rounded-xl border border-border bg-card p-4 text-left hover:border-primary/40 transition-colors cursor-pointer"
                  >
                    <div className="text-[11px] text-muted-foreground">Open Tickets / Pending Returns</div>
                    <div className="mt-1 text-lg font-bold text-foreground">
                      {snapshot.counters.open_tickets} / {snapshot.counters.pending_returns}
                    </div>
                    <div className="text-[11px] text-muted-foreground">
                      Open Exceptions: {snapshot.counters.open_exceptions ?? 0} · Approvals: {snapshot.counters.open_tasks}
                    </div>
                  </button>
                  <div className="rounded-xl border border-border bg-card p-4 flex flex-col justify-between gap-2">
                    <div>
                      <div className="text-[11px] text-muted-foreground">Users (Staff vs Customer)</div>
                      <div className="mt-1 text-lg font-bold text-foreground">
                        {snapshot.counters.staff_count} / {snapshot.counters.customer_user_count}
                      </div>
                      <div className="text-[11px] text-muted-foreground">
                        CRM Customers: {snapshot.counters.total_customers}
                      </div>
                    </div>
                  </div>
                </div>

                {isStaff && (
                  <div className="flex flex-wrap items-center gap-2">
                    {(has("catalog:read") || has("inventory:read")) && (
                      <button
                        type="button"
                        onClick={() => setTab("catalog")}
                        className="rounded-lg border border-primary/35 bg-primary/10 px-3 py-1.5 text-xs font-medium text-primary hover:bg-primary/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                      >
                        Catalog &amp; C18 Product Integrity
                      </button>
                    )}
                    {(has("orders:read") || has("fulfillment:ship")) && (
                      <button
                        type="button"
                        onClick={() => setTab("orders")}
                        className="rounded-lg border border-border bg-card px-3 py-1.5 text-xs font-medium text-foreground hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                      >
                        Orders &amp; Fulfillment
                      </button>
                    )}
                    {has("users:read") && (
                      <button
                        type="button"
                        onClick={() => setTab("rbac")}
                        className="rounded-lg border border-border bg-card px-3 py-1.5 text-xs font-medium text-foreground hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                      >
                        Users &amp; RBAC
                      </button>
                    )}
                  </div>
                )}

                <div className="rounded-xl border border-border bg-card p-4 text-xs space-y-2">
                  <h2 className="text-sm font-semibold">Granted RBAC Permissions ({perms.length})</h2>
                  {perms.length === 0 ? (
                    <p className="text-muted-foreground">
                      This Customer CMS account holds zero administrative permissions and is restricted strictly to its own orders, tickets, and return requests.
                    </p>
                  ) : (
                    <div className="flex flex-wrap gap-1.5">
                      {perms.map((p) => (
                        <span key={p} className="rounded-md border border-border bg-background px-2 py-0.5 font-mono text-[11px]">
                          {p}
                        </span>
                      ))}
                    </div>
                  )}
                </div>

                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    setPwdMsg(null);
                    setError(null);
                    void siteFetch("/auth/password", {
                      method: "POST",
                      portalToken: token,
                      body: { current_password: curPassword, new_password: nextPassword },
                    })
                      .then(() => {
                        setCurPassword("");
                        setNextPassword("");
                        setPwdMsg("Password updated & other sessions revoked.");
                      })
                      .catch((err) => setError(err instanceof Error ? err.message : String(err)));
                  }}
                  className="rounded-xl border border-border bg-card p-4 text-xs flex flex-wrap items-center gap-2"
                >
                  <span className="font-semibold text-foreground mr-2">Rotate My Password:</span>
                  <input
                    type="password"
                    required
                    aria-label="Current password"
                    value={curPassword}
                    onChange={(e) => setCurPassword(e.target.value)}
                    placeholder="Current password"
                    className="rounded-lg border border-border bg-background px-2.5 py-1.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  />
                  <input
                    type="password"
                    required
                    aria-label="New password"
                    minLength={8}
                    value={nextPassword}
                    onChange={(e) => setNextPassword(e.target.value)}
                    placeholder="New password (8+ chars)"
                    className="rounded-lg border border-border bg-background px-2.5 py-1.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  />
                  <button
                    type="submit"
                    className="rounded-lg border border-border bg-background px-3 py-1.5 font-semibold hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                  >
                    Update Password
                  </button>
                  {pwdMsg && <span role="status" className="text-emerald-600 dark:text-emerald-400">{pwdMsg}</span>}
                </form>
              </div>
            )}

            {(activeTab === "customers" || activeTab === "catalog" || activeTab === "orders") && (
              <CmsAdminCommerceView
                mode={activeTab}
                viewer={snapshot.viewer}
                permissions={perms}
                customers={snapshot.customers}
                suppliers={snapshot.suppliers}
                products={snapshot.products}
                warehouses={snapshot.warehouses}
                inventory={snapshot.inventory}
                movements={snapshot.movements}
                orders={snapshot.orders}
                shipments={snapshot.shipments}
                promotions={snapshot.promotions}
                onTransferInventory={async (payload) => {
                  await transferInventory(baseUrl, siteRef, token, payload, tenantBearer);
                  await loadSnapshot(token);
                }}
                onExpireReservations={async () => {
                  await expireReservations(baseUrl, siteRef, token, tenantBearer);
                  await loadSnapshot(token);
                }}
                onCreatePromotion={async (payload) => {
                  await createPromotion(baseUrl, siteRef, token, payload, tenantBearer);
                  await loadSnapshot(token);
                }}
                onCreateCustomer={async (payload) => {
                  await siteFetch("/ops/customers", {
                    method: "POST",
                    portalToken: token,
                    body: payload,
                  });
                  await loadSnapshot(token);
                }}
                onCreateSupplier={async (payload) => {
                  await siteFetch("/ops/suppliers", {
                    method: "POST",
                    portalToken: token,
                    body: payload,
                  });
                  await loadSnapshot(token);
                }}
                onInspectCustomer={(customerId) =>
                  siteFetch<CustomerDetailResponse>(`/ops/customers/${customerId}`, {
                    portalToken: token,
                  })
                }
                onCreateProduct={async (payload) => {
                  await siteFetch("/ops/products", {
                    method: "POST",
                    portalToken: token,
                    body: payload,
                  });
                  await loadSnapshot(token);
                }}
                onAdjustInventory={async (product_id, delta, reason) => {
                  await siteFetch("/ops/inventory/adjust", {
                    method: "POST",
                    portalToken: token,
                    body: { product_id, delta, reason },
                  });
                  await loadSnapshot(token);
                }}
                onPlaceOrder={async (customer_id, product_id, quantity) => {
                  await siteFetch("/ops/orders", {
                    method: "POST",
                    portalToken: token,
                    body: { customer_id, items: [{ product_id, quantity }] },
                  });
                  await loadSnapshot(token);
                }}
                onToggleProductPublish={async (productId, nextPublished) => {
                  if (nextPublished) {
                    await publishProduct(baseUrl, siteRef, token, productId, tenantBearer);
                  } else {
                    await unpublishProduct(baseUrl, siteRef, token, productId, tenantBearer);
                  }
                  await loadSnapshot(token);
                }}
                onRebuildProjections={async () => {
                  await rebuildProductProjections(baseUrl, siteRef, token, tenantBearer);
                  await loadSnapshot(token);
                }}
                onReconcileProjections={async () => {
                  const rep = await reconcileProductProjections(baseUrl, siteRef, token, tenantBearer);
                  await loadSnapshot(token);
                  return rep;
                }}
                onInspectCatalogQuality={() =>
                  getCatalogQuality(baseUrl, siteRef, token, tenantBearer)
                }
                onOpenProductIntegrity={(productId) => setInspectProductId(productId)}
                onFulfillOrder={async (orderId, carrier, tracking_number) => {
                  await siteFetch(`/ops/orders/${orderId}/fulfill`, {
                    method: "POST",
                    portalToken: token,
                    body: { carrier, tracking_number },
                  });
                  await loadSnapshot(token);
                }}
                baseUrl={baseUrl}
                siteRef={siteRef}
                token={token}
                tenantBearer={tenantBearer}
                selectedOrderId={selectedOrderId}
                onSelectOrderId={selectOrder}
                onMutated={() => loadSnapshot(token)}
                onCancelOrder={async (orderId) => {
                  await siteFetch(`/ops/orders/${orderId}/status`, {
                    method: "POST",
                    portalToken: token,
                    body: { status: "cancelled" },
                  });
                  await loadSnapshot(token);
                }}
                onRefundOrder={async (orderId, amount_cents, reason) => {
                  await siteFetch(`/ops/orders/${orderId}/refund`, {
                    method: "POST",
                    portalToken: token,
                    body: { amount_cents, reason },
                  });
                  await loadSnapshot(token);
                }}
              />
            )}

            {(activeTab === "tickets" || activeTab === "returns" || activeTab === "tasks" || activeTab === "audit") && (
              <CmsAdminSupportView
                mode={activeTab}
                onOpenOrder={(oid) => selectOrder(oid)}
                viewer={snapshot.viewer}
                permissions={perms}
                customers={snapshot.customers}
                orders={snapshot.orders}
                tickets={snapshot.tickets}
                returns={snapshot.returns}
                tasks={snapshot.tasks}
                exceptions={snapshot.exceptions}
                auditLogs={snapshot.audit_logs}
                onResolveException={async (exceptionId, note) => {
                  await resolveException(baseUrl, siteRef, token, exceptionId, note, tenantBearer);
                  await loadSnapshot(token);
                }}
                onCreateTask={async (payload) => {
                  await siteFetch("/ops/tasks", {
                    method: "POST",
                    portalToken: token,
                    body: payload,
                  });
                  await loadSnapshot(token);
                }}
                onResolveTask={async (taskId, status) => {
                  await siteFetch(`/ops/tasks/${taskId}/resolve`, {
                    method: "POST",
                    portalToken: token,
                    body: { status },
                  });
                  await loadSnapshot(token);
                }}
                onCreateTicket={async (payload) => {
                  await siteFetch("/ops/tickets", {
                    method: "POST",
                    portalToken: token,
                    body: payload,
                  });
                  await loadSnapshot(token);
                }}
                onReplyTicket={async (ticketId, body, is_internal) => {
                  await siteFetch(`/ops/tickets/${ticketId}/messages`, {
                    method: "POST",
                    portalToken: token,
                    body: { body, is_internal },
                  });
                  await loadSnapshot(token);
                }}
                onResolveTicket={async (ticketId, status) => {
                  await siteFetch(`/ops/tickets/${ticketId}`, {
                    method: "PUT",
                    portalToken: token,
                    body: { status },
                  });
                  await loadSnapshot(token);
                }}
                onCreateReturn={async (order_id, reason, refund_amount_cents) => {
                  await siteFetch("/ops/returns", {
                    method: "POST",
                    portalToken: token,
                    body: { order_id, reason, refund_amount_cents, restock: true },
                  });
                  await loadSnapshot(token);
                }}
                onProcessReturn={async (returnId, status) => {
                  await siteFetch(`/ops/returns/${returnId}/process`, {
                    method: "POST",
                    portalToken: token,
                    body: { status, approve_refund: status === "refunded" },
                  });
                  await loadSnapshot(token);
                }}
              />
            )}

            {activeTab === "rbac" && (
              <CmsAdminRbacView
                users={snapshot.users}
                permissions={perms}
                currentUserId={snapshot.viewer.user_id}
                onProvisionUser={async (payload) => {
                  await siteFetch("/ops/users", {
                    method: "POST",
                    portalToken: token,
                    body: payload,
                  });
                  await loadSnapshot(token);
                }}
                onUpdateRole={async (userId, role, status) => {
                  await siteFetch(`/ops/users/${userId}/role`, {
                    method: "PUT",
                    portalToken: token,
                    body: { role, status },
                  });
                  await loadSnapshot(token);
                }}
                onRevokeSessions={(userId) =>
                  siteFetch<{ revoked_count: number }>(
                    `/ops/users/${userId}/revoke-sessions`,
                    { method: "POST", portalToken: token },
                  )
                }
              />
            )}
            </div>
          </>
        )}
      </div>
      <ProductIntegrityDrawer
        open={Boolean(inspectProductId)}
        onClose={() => setInspectProductId(null)}
        baseUrl={baseUrl}
        siteRef={siteRef}
        token={token}
        tenantBearer={tenantBearer}
        productId={inspectProductId}
        canWrite={has("catalog:write")}
        onMutated={() => loadSnapshot(token)}
      />
    </div>
  );
}
