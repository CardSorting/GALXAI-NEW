// [LAYER: UI]
import { useCallback, useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  Copy,
  KeyRound,
  LogOut,
  Shield,
  UserPlus,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { useToast } from "@/components/ui/Toast";
import {
  createScopedToken,
  getPlatformMe,
  listAuthAudit,
  listPlatformRoles,
  listScopedTokens,
  loginPlatformAccount,
  logoutPlatformAccount,
  revokeScopedToken,
  signupPlatformAccount,
  type InferenceTierKind,
  type IssuedScopedTokenResponse,
  type PlatformAuditRecord,
  type PlatformAuthPrincipal,
  type PlatformRoleInfo,
  type ScopedTokenSummary,
} from "@/lib/platform-auth-client";
import { cn } from "@/lib/utils";
import type { AppSettings } from "@/types/galxai";

interface PlatformAuthCardProps {
  settings: AppSettings;
  onUpdateSettings: (next: AppSettings) => void;
}

export function PlatformAuthCard({
  settings,
  onUpdateSettings,
}: PlatformAuthCardProps) {
  const { toast } = useToast();
  const [authTab, setAuthTab] = useState<"signup" | "login">("signup");
  const [email, setEmail] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [workspaceName, setWorkspaceName] = useState("");
  const [password, setPassword] = useState("");
  const [planTier, setPlanTier] = useState<InferenceTierKind>("standard");
  const [submitting, setSubmitting] = useState(false);
  const [authError, setAuthError] = useState<string | null>(null);

  const [principal, setPrincipal] = useState<PlatformAuthPrincipal | null>(null);
  const [roles, setRoles] = useState<PlatformRoleInfo[]>([]);
  const [tokens, setTokens] = useState<ScopedTokenSummary[]>([]);
  const [auditLogs, setAuditLogs] = useState<PlatformAuditRecord[]>([]);

  const [newTokLabel, setNewTokLabel] = useState("");
  const [newTokRole, setNewTokRole] = useState("inference_developer");
  const [minting, setMinting] = useState(false);
  const [mintedToken, setMintedToken] =
    useState<IssuedScopedTokenResponse | null>(null);
  const [copiedToken, setCopiedToken] = useState(false);

  const onUpdateSettingsRef = useRef(onUpdateSettings);
  useEffect(() => {
    onUpdateSettingsRef.current = onUpdateSettings;
  }, [onUpdateSettings]);

  const loadAccountState = useCallback(
    async (cfg: AppSettings) => {
      if (cfg.connectionMode === "simulation" || !cfg.bearerToken.trim()) {
        setPrincipal(null);
        setTokens([]);
        setAuditLogs([]);
        return;
      }
      try {
        const [me, roleDefs] = await Promise.all([
          getPlatformMe(cfg),
          listPlatformRoles(cfg).catch(() => [] as PlatformRoleInfo[]),
        ]);
        setPrincipal(me);
        setRoles(roleDefs);
        if (me.permissions.includes("tokens:read")) {
          const list = await listScopedTokens(cfg).catch(
            () => [] as ScopedTokenSummary[],
          );
          setTokens(list);
        } else {
          setTokens([]);
        }
        if (me.permissions.includes("audit:read")) {
          const logs = await listAuthAudit(cfg).catch(
            () => [] as PlatformAuditRecord[],
          );
          setAuditLogs(logs.slice(0, 8));
        } else {
          setAuditLogs([]);
        }
      } catch (err) {
        if (
          err instanceof Error &&
          (err as { status?: number }).status === 401 &&
          cfg.bearerToken.trim().startsWith("gx_tok_")
        ) {
          onUpdateSettingsRef.current({ ...cfg, bearerToken: "" });
        }
        setPrincipal(null);
        setTokens([]);
        setAuditLogs([]);
      }
    },
    [],
  );

  useEffect(() => {
    void loadAccountState(settings);
  }, [loadAccountState, settings]);

  const handleSignup = async (e: React.FormEvent) => {
    e.preventDefault();
    setAuthError(null);
    setSubmitting(true);
    try {
      const session = await signupPlatformAccount(settings, {
        email: email.trim(),
        display_name: displayName.trim(),
        password,
        workspace_name: workspaceName.trim() || undefined,
        plan_tier: planTier,
      });
      const nextSettings: AppSettings = {
        ...settings,
        connectionMode: "live",
        tenantId: session.tenant_id,
        bearerToken: session.bearer_token,
      };
      onUpdateSettings(nextSettings);
      setPassword("");
      setMintedToken(null);
      await loadAccountState(nextSettings);
      toast({
        title: "Account created & connected",
        description: `Tenant ${session.tenant_id} (${session.plan_tier} tier)`,
        tone: "success",
      });
    } catch (err) {
      setAuthError(
        err instanceof Error ? err.message : "Failed to create account.",
      );
    } finally {
      setSubmitting(false);
    }
  };

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setAuthError(null);
    setSubmitting(true);
    try {
      const session = await loginPlatformAccount(settings, {
        email: email.trim(),
        password,
      });
      const nextSettings: AppSettings = {
        ...settings,
        connectionMode: "live",
        tenantId: session.tenant_id,
        bearerToken: session.bearer_token,
      };
      onUpdateSettings(nextSettings);
      setPassword("");
      setMintedToken(null);
      await loadAccountState(nextSettings);
      toast({
        title: "Signed in",
        description: `${session.email} (${session.role_id})`,
        tone: "success",
      });
    } catch (err) {
      setAuthError(err instanceof Error ? err.message : "Sign-in failed.");
    } finally {
      setSubmitting(false);
    }
  };

  const handleLogout = async () => {
    try {
      await logoutPlatformAccount(settings);
    } catch {
      // ignore network error on logout
    }
    const nextSettings: AppSettings = {
      ...settings,
      bearerToken: "",
    };
    onUpdateSettings(nextSettings);
    setPrincipal(null);
    setTokens([]);
    setAuditLogs([]);
    setMintedToken(null);
    toast({ title: "Signed out of live session", tone: "info" });
  };

  const handleMintToken = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTokLabel.trim()) return;
    setMinting(true);
    setAuthError(null);
    try {
      const issued = await createScopedToken(settings, {
        label: newTokLabel.trim(),
        role_id: newTokRole,
      });
      setMintedToken(issued);
      setNewTokLabel("");
      await loadAccountState(settings);
      toast({
        title: "Scoped API token created",
        description: `${issued.label} (${issued.role_id})`,
        tone: "success",
      });
    } catch (err) {
      setAuthError(
        err instanceof Error ? err.message : "Failed to issue token.",
      );
    } finally {
      setMinting(false);
    }
  };

  const handleRevoke = async (tokenId: string) => {
    setAuthError(null);
    try {
      await revokeScopedToken(settings, tokenId);
      await loadAccountState(settings);
      toast({ title: "Token revoked", description: tokenId, tone: "info" });
    } catch (err) {
      setAuthError(
        err instanceof Error ? err.message : "Failed to revoke token.",
      );
    }
  };

  return (
    <section
      id="account"
      className="rounded-xl border border-border bg-card p-5 space-y-4 scroll-mt-6"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-sm font-medium text-foreground flex items-center gap-2">
            <Shield className="h-4 w-4 text-primary" />
            <span>Workspace Account &amp; RBAC Tokens</span>
          </h2>
          <p className="text-xs text-muted-foreground mt-0.5">
            Create an isolated tenant workspace, sign in with your credentials,
            or manage role-scoped API tokens.
          </p>
        </div>
        {principal && (
          <Button variant="outline" size="sm" onClick={() => void handleLogout()}>
            <LogOut className="h-3.5 w-3.5" />
            <span>Sign Out</span>
          </Button>
        )}
      </div>

      {principal && (
        <div
          role="status"
          className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3 text-xs space-y-1"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 font-semibold text-emerald-700 dark:text-emerald-300">
              <CheckCircle2 className="h-3.5 w-3.5" />
              <span>
                {principal.display_name
                  ? `${principal.display_name} (${principal.email ?? principal.tenant_id})`
                  : `Authenticated Tenant: ${principal.tenant_id}`}
              </span>
            </span>
            <span className="rounded-full border border-emerald-500/30 bg-background/80 px-2 py-0.5 font-mono text-[10px] font-semibold">
              {principal.role_id} · {principal.plan_tier ?? "standard"}
            </span>
          </div>
          <div className="text-[11px] text-muted-foreground font-mono">
            tenant={principal.tenant_id} · {principal.permissions.length} granted
            permissions
          </div>
        </div>
      )}

      {authError && (
        <div
          role="alert"
          className="flex items-start gap-2 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
        >
          <AlertCircle className="h-4 w-4 shrink-0 mt-0.5" />
          <span>{authError}</span>
        </div>
      )}

      {/* Sign Up / Sign In Tabs */}
      <div className="space-y-3 border-t border-border/60 pt-3">
        <div role="tablist" aria-label="Account authentication mode" className="inline-flex rounded-lg border border-border bg-background p-0.5">
          <button
            type="button"
            role="tab"
            aria-selected={authTab === "signup"}
            onClick={() => {
              setAuthTab("signup");
              setAuthError(null);
            }}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-md px-3 py-1 text-xs font-medium cursor-pointer transition-colors",
              authTab === "signup"
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <UserPlus className="h-3.5 w-3.5" />
            <span>Create Account</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={authTab === "login"}
            onClick={() => {
              setAuthTab("login");
              setAuthError(null);
            }}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-md px-3 py-1 text-xs font-medium cursor-pointer transition-colors",
              authTab === "login"
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <KeyRound className="h-3.5 w-3.5" />
            <span>Sign In</span>
          </button>
        </div>

        {authTab === "signup" ? (
          <form onSubmit={(e) => void handleSignup(e)} className="grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
            <label className="space-y-1">
              <span className="text-muted-foreground">Display Name</span>
              <input
                required
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder="Jane Operator"
                className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
            </label>
            <label className="space-y-1">
              <span className="text-muted-foreground">Workspace Name</span>
              <input
                value={workspaceName}
                onChange={(e) => setWorkspaceName(e.target.value)}
                placeholder="Acme Inference Lab"
                className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
            </label>
            <label className="space-y-1">
              <span className="text-muted-foreground">Work Email</span>
              <input
                required
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="jane@acme.dev"
                className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
            </label>
            <label className="space-y-1">
              <span className="text-muted-foreground">Password (8+ chars)</span>
              <input
                required
                minLength={8}
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="••••••••"
                className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
            </label>
            <label className="space-y-1">
              <span className="text-muted-foreground">Plan Tier</span>
              <select
                value={planTier}
                onChange={(e) => setPlanTier(e.target.value as InferenceTierKind)}
                className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <option value="free">Free (2 shards, 100 runs/day)</option>
                <option value="standard">Standard (10 shards, 5,000 runs/day)</option>
                <option value="pro">Pro (50 shards, 50,000 runs/day)</option>
              </select>
            </label>
            <div className="flex items-end">
              <Button type="submit" variant="primary" loading={submitting} className="w-full">
                Create Workspace Account
              </Button>
            </div>
          </form>
        ) : (
          <form onSubmit={(e) => void handleLogin(e)} className="grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs">
            <label className="space-y-1">
              <span className="text-muted-foreground">Account Email</span>
              <input
                required
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="jane@acme.dev"
                className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
            </label>
            <label className="space-y-1">
              <span className="text-muted-foreground">Account Password</span>
              <input
                required
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="••••••••"
                className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
            </label>
            <div className="flex items-end">
              <Button type="submit" variant="primary" loading={submitting} className="w-full">
                Sign In to Workspace
              </Button>
            </div>
          </form>
        )}
      </div>

      {/* Scoped API Token Issuance */}
      {principal && principal.permissions.includes("tokens:write") && (
        <div className="space-y-3 border-t border-border/60 pt-3">
          <div className="text-xs font-medium text-foreground">
            Issue Role-Scoped API Token
          </div>
          <form onSubmit={(e) => void handleMintToken(e)} className="flex flex-wrap items-end gap-2 text-xs">
            <label className="flex-1 min-w-40 space-y-1">
              <span className="text-muted-foreground">Token Label</span>
              <input
                required
                value={newTokLabel}
                onChange={(e) => setNewTokLabel(e.target.value)}
                placeholder="ci-runner"
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 text-xs text-foreground"
              />
            </label>
            <label className="w-48 space-y-1">
              <span className="text-muted-foreground">RBAC Role</span>
              <select
                value={newTokRole}
                onChange={(e) => setNewTokRole(e.target.value)}
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 text-xs text-foreground"
              >
                {(roles.length > 0
                  ? roles.map((r) => r.role_id)
                  : [
                      "inference_developer",
                      "platform_operator",
                      "security_admin",
                      "auditor_readonly",
                      "service_worker",
                      "tenant_owner",
                    ]
                ).map((roleId) => (
                  <option key={roleId} value={roleId}>
                    {roleId}
                  </option>
                ))}
              </select>
            </label>
            <Button type="submit" size="sm" variant="outline" loading={minting}>
              Mint Scoped Token
            </Button>
          </form>

          {mintedToken && (
            <div className="rounded-lg border border-primary/30 bg-primary/5 p-3 text-xs space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="font-medium text-foreground">
                  New token ({mintedToken.role_id}): copy now — shown once
                </span>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => {
                      navigator.clipboard?.writeText(mintedToken.bearer_token).catch(() => {});
                      setCopiedToken(true);
                      window.setTimeout(() => setCopiedToken(false), 1500);
                    }}
                    className="inline-flex items-center gap-1 rounded border border-border bg-background px-2 py-0.5 text-[11px] cursor-pointer"
                  >
                    {copiedToken ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                    <span>{copiedToken ? "Copied" : "Copy"}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      onUpdateSettings({
                        ...settings,
                        connectionMode: "live",
                        bearerToken: mintedToken.bearer_token,
                      })
                    }
                    className="rounded bg-primary px-2 py-0.5 text-[11px] font-medium text-primary-foreground cursor-pointer"
                  >
                    Use Token
                  </button>
                </div>
              </div>
              <code className="block break-all rounded bg-background px-2 py-1 font-mono text-[11px] text-foreground border border-border">
                {mintedToken.bearer_token}
              </code>
            </div>
          )}

          {tokens.length > 0 && (
            <div className="divide-y divide-border/60 rounded-lg border border-border bg-background text-xs">
              {tokens.map((t) => (
                <div key={t.token_id} className="flex flex-wrap items-center justify-between gap-2 px-3 py-2">
                  <div className="min-w-0">
                    <div className="font-medium text-foreground">
                      {t.label}{" "}
                      <span className="ml-1 rounded bg-muted px-1.5 py-0.5 font-mono text-[10px]">
                        {t.role_id}
                      </span>
                    </div>
                    <div className="text-[11px] font-mono text-muted-foreground">
                      {t.token_id} · {t.revoked_at ? "Revoked" : "Active"}
                    </div>
                  </div>
                  {!t.revoked_at && (
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => void handleRevoke(t.token_id)}
                      className="text-destructive hover:bg-destructive/10"
                    >
                      Revoke
                    </Button>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {auditLogs.length > 0 && (
        <div className="space-y-1.5 border-t border-border/60 pt-3">
          <div className="text-[11px] font-medium text-muted-foreground">
            Recent Authorization Events ({auditLogs.length})
          </div>
          <div className="space-y-1 font-mono text-[11px] text-muted-foreground">
            {auditLogs.slice(0, 4).map((ev) => (
              <div key={ev.event_id} className="flex items-center justify-between gap-2 truncate">
                <span className="truncate">
                  [{ev.outcome}] {ev.actor_role_id} → {ev.action}
                  {ev.target_id ? ` (${ev.target_id})` : ""}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}
