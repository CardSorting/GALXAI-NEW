// [LAYER: UI]
import { useState } from "react";
import { ArrowLeft, ExternalLink, KeyRound, LogOut, ShieldCheck, UserCheck } from "lucide-react";
import { Link } from "react-router-dom";
import type { AuthSessionResponse } from "@/lib/admin-ops-client";
import { APP_ROUTES, sectionToPath } from "@/lib/routes";
import type { BuilderApp } from "@/types/galxai";

interface CmsAdminAuthBarProps {
  app: BuilderApp;
  siteRef: string;
  session: AuthSessionResponse | null;
  busy: boolean;
  onOwnerSso: () => Promise<void>;
  onLogin: (email: string, password: string, portal: "admin" | "customer") => Promise<void>;
  onRegisterCustomer: (name: string, email: string, password: string) => Promise<void>;
  onLogout: () => Promise<void>;
}

export function CmsAdminAuthBar({
  app,
  siteRef,
  session,
  busy,
  onOwnerSso,
  onLogin,
  onRegisterCustomer,
  onLogout,
}: CmsAdminAuthBarProps) {
  const [authModalMode, setAuthModalMode] = useState<"closed" | "staff" | "customer_in" | "customer_up">("closed");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [err, setErr] = useState<string | null>(null);

  const isStaff = session?.user.account_kind === "staff";

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    try {
      if (authModalMode === "customer_up") {
        await onRegisterCustomer(name, email, password);
      } else {
        await onLogin(email, password, authModalMode === "staff" ? "admin" : "customer");
      }
      setAuthModalMode("closed");
      setPassword("");
    } catch (error) {
      setErr(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <div className="border-b border-border bg-card px-4 py-3 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          <Link
            to={sectionToPath("workspace", app.id)}
            className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs font-medium text-muted-foreground hover:text-foreground"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            <span>Studio</span>
          </Link>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h1 className="truncate text-sm font-semibold text-foreground">
                {app.name} — Enterprise Admin &amp; RBAC
              </h1>
              {session && (
                <span
                  className={
                    isStaff
                      ? "inline-flex items-center gap-1 rounded-full border border-primary/30 bg-primary/10 px-2 py-0.5 text-[11px] font-semibold text-primary"
                      : "inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 text-[11px] font-semibold text-emerald-700 dark:text-emerald-300"
                  }
                >
                  {isStaff ? <ShieldCheck className="h-3 w-3" /> : <UserCheck className="h-3 w-3" />}
                  <span>
                    {session.user.display_name} ({session.user.account_kind}: {session.user.role})
                  </span>
                </span>
              )}
            </div>
            <p className="text-[11px] text-muted-foreground">
              Customer Portal &amp; Staff RBAC · Unified Commerce &amp; Operations
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {app.published?.isPublished && (
            <a
              href={`/v1/cms/sites/${encodeURIComponent(app.published.slug)}/portal`}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs font-medium text-foreground hover:bg-muted/60"
            >
              <ExternalLink className="h-3.5 w-3.5" />
              <span>Site Portal URL</span>
            </a>
          )}
          <button
            type="button"
            disabled={busy}
            onClick={() => void onOwnerSso()}
            className="inline-flex items-center gap-1.5 rounded-lg bg-primary px-2.5 py-1.5 text-xs font-semibold text-primary-foreground hover:opacity-90 cursor-pointer disabled:opacity-50"
          >
            <KeyRound className="h-3.5 w-3.5" />
            <span>Owner SSO</span>
          </button>
          <button
            type="button"
            onClick={() => {
              setErr(null);
              setAuthModalMode(authModalMode === "staff" ? "closed" : "staff");
            }}
            className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs font-medium text-foreground hover:bg-muted/60 cursor-pointer"
          >
            Switch Staff Account
          </button>
          <button
            type="button"
            onClick={() => {
              setErr(null);
              setAuthModalMode(authModalMode === "customer_in" ? "closed" : "customer_in");
            }}
            className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs font-medium text-foreground hover:bg-muted/60 cursor-pointer"
          >
            Test Customer Auth
          </button>
          {session && (
            <button
              type="button"
              onClick={() => void onLogout()}
              title={`Sign out from ${siteRef}`}
              className="inline-flex items-center gap-1 rounded-lg border border-border bg-background px-2 py-1.5 text-xs text-muted-foreground hover:text-foreground cursor-pointer"
            >
              <LogOut className="h-3.5 w-3.5" />
            </button>
          )}
          <Link
            to={`${APP_ROUTES.analytics}/${encodeURIComponent(app.id)}`}
            className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs font-medium text-muted-foreground hover:text-foreground"
          >
            Analytics
          </Link>
          <Link
            to={`${APP_ROUTES.inbox}/${encodeURIComponent(app.id)}`}
            className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs font-medium text-muted-foreground hover:text-foreground"
          >
            Inbox
          </Link>
        </div>
      </div>

      {authModalMode !== "closed" && (
        <form
          onSubmit={(e) => void handleSubmit(e)}
          className="rounded-xl border border-border bg-background-lighter/60 p-3 flex flex-wrap items-end gap-2.5 text-xs"
        >
          <div className="flex items-center gap-1 w-full">
            <button
              type="button"
              onClick={() => setAuthModalMode("staff")}
              className={
                authModalMode === "staff"
                  ? "rounded-md bg-primary px-2.5 py-1 text-[11px] font-semibold text-primary-foreground cursor-pointer"
                  : "rounded-md border border-border bg-card px-2.5 py-1 text-[11px] text-muted-foreground cursor-pointer"
              }
            >
              Staff Admin Login
            </button>
            <button
              type="button"
              onClick={() => setAuthModalMode("customer_in")}
              className={
                authModalMode === "customer_in"
                  ? "rounded-md bg-emerald-600 px-2.5 py-1 text-[11px] font-semibold text-white cursor-pointer"
                  : "rounded-md border border-border bg-card px-2.5 py-1 text-[11px] text-muted-foreground cursor-pointer"
              }
            >
              Customer Sign In
            </button>
            <button
              type="button"
              onClick={() => setAuthModalMode("customer_up")}
              className={
                authModalMode === "customer_up"
                  ? "rounded-md bg-emerald-600 px-2.5 py-1 text-[11px] font-semibold text-white cursor-pointer"
                  : "rounded-md border border-border bg-card px-2.5 py-1 text-[11px] text-muted-foreground cursor-pointer"
              }
            >
              Customer Sign Up
            </button>
          </div>
          {authModalMode === "customer_up" && (
            <label className="space-y-1">
              <span className="text-[11px] text-muted-foreground block">Full Name</span>
              <input
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="Alice Customer"
                className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs"
              />
            </label>
          )}
          <label className="space-y-1">
            <span className="text-[11px] text-muted-foreground block">Email</span>
            <input
              required
              type="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="user@example.com"
              className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs"
            />
          </label>
          <label className="space-y-1">
            <span className="text-[11px] text-muted-foreground block">Password (8+ chars)</span>
            <input
              required
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="••••••••"
              className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs"
            />
          </label>
          <button
            type="submit"
            disabled={busy}
            className="rounded-lg bg-primary px-3 py-1.5 text-xs font-semibold text-primary-foreground cursor-pointer"
          >
            {authModalMode === "customer_up" ? "Create Customer" : "Authenticate"}
          </button>
          {err && <span className="text-xs font-medium text-destructive">{err}</span>}
        </form>
      )}
    </div>
  );
}
