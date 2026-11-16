// [LAYER: UI]
import { useState } from "react";
import { Shield, UserPlus, Users } from "lucide-react";
import { ConfirmButton } from "@/components/ui/FormControls";
import { useToast } from "@/components/ui/Toast";
import {
  CUSTOMER_ROLE_OPTIONS,
  STAFF_ROLE_OPTIONS,
  type CmsRole,
  type PortalUserView,
} from "@/lib/admin-ops-client";

interface CmsAdminRbacViewProps {
  users: PortalUserView[];
  permissions: string[];
  currentUserId: string;
  onProvisionUser: (payload: {
    display_name: string;
    email: string;
    password: string;
    role: CmsRole;
    team?: string;
  }) => Promise<void>;
  onUpdateRole: (userId: string, role: CmsRole, status?: "active" | "suspended") => Promise<void>;
  onRevokeSessions: (userId: string) => Promise<{ revoked_count: number }>;
}

export function CmsAdminRbacView({
  users,
  permissions,
  currentUserId,
  onProvisionUser,
  onUpdateRole,
  onRevokeSessions,
}: CmsAdminRbacViewProps) {
  const { toast } = useToast();
  const canAssign = permissions.includes("roles:assign");
  const canWriteUsers = permissions.includes("users:write");
  const [kindFilter, setKindFilter] = useState<"all" | "staff" | "customer">("all");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState<CmsRole>("support_agent");
  const [team, setTeam] = useState("Customer Operations");
  const [err, setErr] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const staffUsers = users.filter((u) => u.account_kind === "staff");
  const customerUsers = users.filter((u) => u.account_kind === "customer");
  const visible =
    kindFilter === "staff"
      ? staffUsers
      : kindFilter === "customer"
        ? customerUsers
        : users;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    try {
      await onProvisionUser({
        display_name: name,
        email,
        password,
        role,
        team,
      });
      setName("");
      setEmail("");
      setPassword("");
    } catch (error) {
      setErr(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="lg:col-span-2 rounded-xl border border-border bg-card p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Users className="h-4 w-4 text-primary" />
              <h2 className="text-sm font-semibold">
                Identity &amp; RBAC Directory ({staffUsers.length} Staff · {customerUsers.length} Customer Users)
              </h2>
            </div>
            <div className="flex items-center gap-1 rounded-lg border border-border bg-background p-0.5 text-[11px]">
              {(["all", "staff", "customer"] as const).map((k) => (
                <button
                  key={k}
                  type="button"
                  onClick={() => setKindFilter(k)}
                  className={
                    kindFilter === k
                      ? "rounded-md bg-primary px-2.5 py-1 font-semibold text-primary-foreground cursor-pointer"
                      : "rounded-md px-2.5 py-1 text-muted-foreground hover:text-foreground cursor-pointer"
                  }
                >
                  {k === "all" ? "All" : k === "staff" ? "Admin / Staff Roles" : "Customer CMS Users"}
                </button>
              ))}
            </div>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-xs">
              <thead>
                <tr className="border-b border-border text-left text-[11px] text-muted-foreground">
                  <th className="py-2 pr-3">Account</th>
                  <th className="py-2 pr-3">Boundary</th>
                  <th className="py-2 pr-3">Assigned Role</th>
                  <th className="py-2 pr-3">Status</th>
                  <th className="py-2">Actions</th>
                </tr>
              </thead>
              <tbody>
                {visible.map((u) => (
                  <tr key={u.user_id} className="border-b border-border/60">
                    <td className="py-2 pr-3">
                      <div className="font-medium text-foreground">{u.display_name}</div>
                      <div className="text-[11px] text-muted-foreground">{u.email}</div>
                    </td>
                    <td className="py-2 pr-3">
                      <span
                        className={
                          u.account_kind === "staff"
                            ? "rounded-full bg-primary/10 px-2 py-0.5 text-[10px] font-semibold text-primary"
                            : "rounded-full bg-emerald-500/10 px-2 py-0.5 text-[10px] font-semibold text-emerald-700 dark:text-emerald-300"
                        }
                      >
                        {u.account_kind === "staff" ? "Staff Portal" : "Customer Portal"}
                      </span>
                    </td>
                    <td className="py-2 pr-3">
                      {canAssign && u.user_id !== currentUserId ? (
                        <select
                          aria-label={`Role for ${u.email}`}
                          value={u.role}
                          onChange={(e) => void onUpdateRole(u.user_id, e.target.value as CmsRole)}
                          className="rounded-md border border-border bg-background px-2 py-1 text-[11px]"
                        >
                          <optgroup label="Admin / Staff Roles">
                            {STAFF_ROLE_OPTIONS.map((r) => (
                              <option key={r.value} value={r.value}>
                                {r.label}
                              </option>
                            ))}
                          </optgroup>
                          <optgroup label="Customer CMS Roles">
                            {CUSTOMER_ROLE_OPTIONS.map((r) => (
                              <option key={r.value} value={r.value}>
                                {r.label}
                              </option>
                            ))}
                          </optgroup>
                        </select>
                      ) : (
                        <span className="font-mono text-[11px]">{u.role}</span>
                      )}
                    </td>
                    <td className="py-2 pr-3">{u.status}</td>
                    <td className="py-2 flex flex-wrap gap-1.5">
                      {canAssign && u.user_id !== currentUserId && (
                        u.status === "active" ? (
                          <ConfirmButton
                            label="Suspend"
                            confirmLabel="Confirm Suspend?"
                            tone="danger"
                            onConfirm={async () => {
                              try {
                                await onUpdateRole(u.user_id, u.role, "suspended");
                                toast({ title: `Suspended ${u.email}`, tone: "info" });
                              } catch (e) {
                                const msg = e instanceof Error ? e.message : String(e);
                                setErr(msg);
                                toast({ title: "Role update blocked", description: msg, tone: "error" });
                              }
                            }}
                          />
                        ) : (
                          <button
                            type="button"
                            onClick={() =>
                              void onUpdateRole(u.user_id, u.role, "active")
                                .then(() => toast({ title: `Reactivated ${u.email}`, tone: "success" }))
                                .catch((e) => setErr(e instanceof Error ? e.message : String(e)))
                            }
                            className="rounded-md border border-border px-2 py-1 text-[10px] hover:bg-muted cursor-pointer"
                          >
                            Activate
                          </button>
                        )
                      )}
                      {canWriteUsers && (
                        <ConfirmButton
                          label="Revoke Sessions"
                          confirmLabel="Confirm Revoke?"
                          tone="warning"
                          onConfirm={async () => {
                            setErr(null);
                            setNotice(null);
                            try {
                              const res = await onRevokeSessions(u.user_id);
                              const msg = `Revoked ${res.revoked_count} active session(s) for ${u.email}.`;
                              setNotice(msg);
                              toast({ title: msg, tone: "success" });
                            } catch (e) {
                              const msg = e instanceof Error ? e.message : String(e);
                              setErr(msg);
                              toast({ title: "Session revoke failed", description: msg, tone: "error" });
                            }
                          }}
                        />
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {notice && <p className="text-xs text-emerald-600 dark:text-emerald-400">{notice}</p>}
        </div>

        <div className="rounded-xl border border-border bg-card p-4 space-y-4">
          <div className="flex items-center gap-2">
            <UserPlus className="h-4 w-4 text-primary" />
            <h3 className="text-sm font-semibold">Provision RBAC Account</h3>
          </div>
          {canWriteUsers ? (
            <form onSubmit={(e) => void submit(e)} className="space-y-2.5 text-xs">
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">Display Name</span>
                <input
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="Sam Support"
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
                />
              </label>
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">Email</span>
                <input
                  required
                  type="email"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  placeholder="sam@company.io"
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
                />
              </label>
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">Initial Password (8+ chars)</span>
                <input
                  required
                  type="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="••••••••"
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
                />
              </label>
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">RBAC Role</span>
                <select
                  aria-label="New account RBAC role"
                  value={role}
                  onChange={(e) => setRole(e.target.value as CmsRole)}
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
                >
                  <optgroup label="Admin / Staff Roles">
                    {STAFF_ROLE_OPTIONS.map((r) => (
                      <option key={r.value} value={r.value}>
                        {r.label}
                      </option>
                    ))}
                  </optgroup>
                  <optgroup label="Customer CMS Roles">
                    {CUSTOMER_ROLE_OPTIONS.map((r) => (
                      <option key={r.value} value={r.value}>
                        {r.label}
                      </option>
                    ))}
                  </optgroup>
                </select>
              </label>
              <label className="block space-y-1">
                <span className="text-[11px] text-muted-foreground">Team / Department</span>
                <input
                  value={team}
                  onChange={(e) => setTeam(e.target.value)}
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
                />
              </label>
              <button
                type="submit"
                className="w-full rounded-lg bg-primary py-2 text-xs font-semibold text-primary-foreground hover:opacity-90 cursor-pointer"
              >
                Create Scoped User
              </button>
              {err && <p className="text-xs text-destructive">{err}</p>}
            </form>
          ) : (
            <p className="text-xs text-muted-foreground">
              Your current role does not hold <code>users:write</code> permission.
            </p>
          )}

          <div className="border-t border-border pt-3 space-y-1.5">
            <div className="flex items-center gap-1.5 text-[11px] font-semibold text-foreground">
              <Shield className="h-3.5 w-3.5 text-primary" />
              <span>Separation of Duties Matrix</span>
            </div>
            {[...STAFF_ROLE_OPTIONS, ...CUSTOMER_ROLE_OPTIONS].map((r) => (
              <div key={r.value} className="text-[11px] text-muted-foreground">
                <strong className="text-foreground">{r.label}:</strong> {r.scope}
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
