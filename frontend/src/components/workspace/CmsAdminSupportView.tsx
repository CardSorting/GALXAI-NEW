// [LAYER: UI]
import { useState } from "react";
import { CheckSquare, FileCheck2, LifeBuoy, Lock, RotateCcw } from "lucide-react";
import { ConfirmButton } from "@/components/ui/FormControls";
import { useToast } from "@/components/ui/Toast";
import {
  formatCents,
  type AuditRecordView,
  type CmsCustomerRecord,
  type CmsOrderRecord,
  type CmsReturnRecord,
  type CmsTaskRecord,
  type CmsTicketRecord,
  type OperationalExceptionRecord,
  type PortalUserView,
} from "@/lib/admin-ops-client";

interface CmsAdminSupportViewProps {
  mode: "tickets" | "returns" | "tasks" | "audit";
  viewer: PortalUserView;
  permissions: string[];
  customers: CmsCustomerRecord[];
  orders: CmsOrderRecord[];
  tickets: CmsTicketRecord[];
  returns: CmsReturnRecord[];
  tasks: CmsTaskRecord[];
  exceptions?: OperationalExceptionRecord[];
  auditLogs: AuditRecordView[];
  onCreateTicket: (payload: {
    customer_id?: string;
    order_id?: string;
    subject: string;
    body: string;
    priority: "low" | "normal" | "high" | "urgent";
  }) => Promise<void>;
  onReplyTicket: (ticketId: string, body: string, isInternal: boolean) => Promise<void>;
  onResolveTicket: (ticketId: string, status: "in_progress" | "resolved" | "closed") => Promise<void>;
  onCreateReturn: (orderId: string, reason: string, amountCents: number) => Promise<void>;
  onProcessReturn: (returnId: string, status: "refunded" | "rejected") => Promise<void>;
  onCreateTask: (payload: { kind: string; title: string; target_type: string; target_id: string }) => Promise<void>;
  onResolveTask: (taskId: string, status: "approved" | "rejected" | "completed") => Promise<void>;
  onResolveException?: (exceptionId: string, resolutionNote: string) => Promise<void>;
  onOpenOrder?: (orderId: string) => void;
}

export function CmsAdminSupportView({
  mode,
  viewer,
  permissions,
  customers,
  orders,
  tickets,
  returns,
  tasks,
  exceptions = [],
  auditLogs,
  onCreateTicket,
  onReplyTicket,
  onResolveTicket,
  onCreateReturn,
  onProcessReturn,
  onCreateTask,
  onResolveTask,
  onResolveException,
  onOpenOrder,
}: CmsAdminSupportViewProps) {
  const isCustomer = viewer.account_kind === "customer";
  const has = (p: string) => permissions.includes(p);

  const [subject, setSubject] = useState("");
  const [body, setBody] = useState("");
  const [orderId, setOrderId] = useState(orders[0]?.order_id ?? "");
  const [customerId, setCustomerId] = useState(customers[0]?.customer_id ?? "");
  const [priority, setPriority] = useState<"low" | "normal" | "high" | "urgent">("normal");
  const [replyDrafts, setReplyDrafts] = useState<Record<string, string>>({});
  const [internalFlags, setInternalFlags] = useState<Record<string, boolean>>({});
  const [retReason, setRetReason] = useState("Damaged packaging");
  const [taskTitle, setTaskTitle] = useState("");
  const [taskTargetId, setTaskTargetId] = useState(orders[0]?.order_id ?? "");
  const { toast } = useToast();
  const [auditOutcomeFilter, setAuditOutcomeFilter] = useState<"all" | "allowed" | "denied">("all");
  const [auditQuery, setAuditQuery] = useState("");
  const [err, setErr] = useState<string | null>(null);

  const run = async (fn: () => Promise<void>, successTitle?: string) => {
    setErr(null);
    try {
      await fn();
      if (successTitle) toast({ title: successTitle, tone: "success" });
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErr(msg);
      toast({ title: "Operation failed", description: msg, tone: "error" });
    }
  };

  if (mode === "tasks") {
    return (
      <div className="space-y-4">
        {err && <div className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
          <div className="lg:col-span-2 rounded-xl border border-border bg-card p-4 space-y-3">
            <div className="flex items-center gap-2">
              <CheckSquare className="h-4 w-4 text-primary" />
              <h2 className="text-sm font-semibold">Operational Tasks &amp; Approvals ({tasks.length})</h2>
            </div>
            <table className="w-full text-xs">
              <thead>
                <tr className="border-b border-border text-left text-[11px] text-muted-foreground">
                  <th className="py-2">Task / Approval</th>
                  <th className="py-2">Target Record</th>
                  <th className="py-2">Status &amp; Actions</th>
                </tr>
              </thead>
              <tbody>
                {tasks.map((t) => (
                  <tr key={t.task_id} className="border-b border-border/60">
                    <td className="py-2">
                      <div className="font-medium">{t.title}</div>
                      <div className="font-mono text-[10px] text-muted-foreground">{t.kind}</div>
                    </td>
                    <td className="py-2 font-mono text-[11px]">
                      {t.target_type}: {t.target_id.slice(0, 14)}
                    </td>
                    <td className="py-2 space-x-1.5">
                      <span className="font-medium">{t.status}</span>
                      {has("tasks:write") && t.status === "open" && (
                        <>
                          <ConfirmButton
                            label="Approve"
                            confirmLabel="Confirm Approve?"
                            tone="primary"
                            onConfirm={() => run(() => onResolveTask(t.task_id, "approved"), "Task approved")}
                          />
                          <ConfirmButton
                            label="Reject"
                            confirmLabel="Confirm Reject?"
                            tone="danger"
                            onConfirm={() => run(() => onResolveTask(t.task_id, "rejected"), "Task rejected")}
                          />
                        </>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {has("tasks:write") && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void run(async () => {
                  await onCreateTask({
                    kind: "approval",
                    title: taskTitle,
                    target_type: "order",
                    target_id: taskTargetId || "general",
                  });
                  setTaskTitle("");
                });
              }}
              className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs h-fit"
            >
              <h3 className="text-sm font-semibold">Create Task / Approval</h3>
              <input
                required
                value={taskTitle}
                onChange={(e) => setTaskTitle(e.target.value)}
                placeholder="e.g. Approve expedited shipping"
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              />
              <input
                value={taskTargetId}
                onChange={(e) => setTaskTargetId(e.target.value)}
                placeholder="Linked order / ticket ID"
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              />
              <button
                type="submit"
                className="w-full rounded-lg bg-primary py-2 font-semibold text-primary-foreground cursor-pointer"
              >
                Create Work Item
              </button>
            </form>
          )}
        </div>

        {exceptions.length > 0 && (
          <div className="rounded-xl border border-amber-500/30 bg-card p-4 space-y-2.5 text-xs">
            <h3 className="text-sm font-semibold">Operational Exceptions Queue ({exceptions.length})</h3>
            <div className="space-y-2">
              {exceptions.map((ex) => (
                <div key={ex.exception_id} className="flex flex-wrap items-center justify-between gap-2 border-b border-border/60 pb-2">
                  <div>
                    <div className="font-medium">
                      [{ex.severity}] {ex.category ?? ex.kind ?? "exception"} — {ex.entity_type ?? ex.reference_type ?? "record"} {ex.entity_id ?? ex.reference_id ?? ex.exception_id}
                    </div>
                    <div className="text-muted-foreground">{ex.required_action ?? ex.summary ?? ex.evidence?.[0] ?? "Action required"}</div>
                  </div>
                  {ex.status !== "resolved" && has("exceptions:resolve") && onResolveException ? (
                    <button
                      type="button"
                      onClick={() => void run(() => onResolveException(ex.exception_id, "Resolved via Studio admin console"))}
                      className="rounded-md bg-primary px-2.5 py-1 text-[11px] font-semibold text-primary-foreground cursor-pointer"
                    >
                      Resolve Exception
                    </button>
                  ) : (
                    <span className="font-mono text-[11px] text-muted-foreground">{ex.status}</span>
                  )}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    );
  }

  if (mode === "audit") {
    const aq = auditQuery.trim().toLowerCase();
    const filteredAudit = auditLogs.filter((a) => {
      if (auditOutcomeFilter !== "all" && a.outcome !== auditOutcomeFilter) return false;
      if (!aq) return true;
      return (
        a.action.toLowerCase().includes(aq) ||
        (a.actor_email ?? "").toLowerCase().includes(aq) ||
        (a.reason ?? "").toLowerCase().includes(aq)
      );
    });
    return (
      <div className="rounded-xl border border-border bg-card p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <FileCheck2 className="h-4 w-4 text-primary" />
            <h2 className="text-sm font-semibold">Immutable Auth &amp; Operations Audit Log ({filteredAudit.length})</h2>
          </div>
          <div className="flex items-center gap-2">
            <input
              aria-label="Filter audit logs"
              value={auditQuery}
              onChange={(e) => setAuditQuery(e.target.value)}
              placeholder="Search action or actor…"
              className="rounded-md border border-border bg-background px-2.5 py-1 text-xs w-44"
            />
            <select
              aria-label="Filter audit outcome"
              value={auditOutcomeFilter}
              onChange={(e) => setAuditOutcomeFilter(e.target.value as "all" | "allowed" | "denied")}
              className="rounded-md border border-border bg-background px-2 py-1 text-xs"
            >
              <option value="all">All outcomes</option>
              <option value="allowed">Allowed</option>
              <option value="denied">Denied</option>
            </select>
          </div>
        </div>
        <div className="overflow-x-auto">
        <table className="w-full text-xs">
          <thead>
            <tr className="border-b border-border text-left text-[11px] text-muted-foreground">
              <th className="py-2">Actor</th>
              <th className="py-2">Action</th>
              <th className="py-2">Outcome</th>
              <th className="py-2">Reason / Target</th>
            </tr>
          </thead>
          <tbody>
            {filteredAudit.length === 0 ? (
              <tr>
                <td colSpan={4} className="py-6 text-center text-muted-foreground">
                  No audit records match the current filter.
                </td>
              </tr>
            ) : (
              filteredAudit.map((a) => (
              <tr key={a.event_id} className="border-b border-border/60">
                <td className="py-2">
                  <div>{a.actor_email || "anonymous"}</div>
                  <div className="font-mono text-[10px] text-muted-foreground">{a.actor_role || "none"}</div>
                </td>
                <td className="py-2 font-mono">{a.action}</td>
                <td className="py-2">
                  <span
                    className={
                      a.outcome === "allowed"
                        ? "rounded-full bg-emerald-500/10 px-2 py-0.5 text-[10px] font-semibold text-emerald-700 dark:text-emerald-300"
                        : "rounded-full bg-destructive/10 px-2 py-0.5 text-[10px] font-semibold text-destructive"
                    }
                  >
                    {a.outcome}
                  </span>
                </td>
                <td className="py-2 text-muted-foreground">{a.reason || a.target_id || "—"}</td>
              </tr>
            ))
            )}
          </tbody>
        </table>
        </div>
      </div>
    );
  }

  if (mode === "returns") {
    const ordForReturn = orders[0];
    return (
      <div className="space-y-4">
        {err && <div className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
          <div className="lg:col-span-2 rounded-xl border border-border bg-card p-4 space-y-3">
            <div className="flex items-center gap-2">
              <RotateCcw className="h-4 w-4 text-primary" />
              <h2 className="text-sm font-semibold">Returns &amp; Refund Requests ({returns.length})</h2>
            </div>
            <table className="w-full text-xs">
              <thead>
                <tr className="border-b border-border text-left text-[11px] text-muted-foreground">
                  <th className="py-2">Return</th>
                  <th className="py-2">Order / Reason</th>
                  <th className="py-2">Refund</th>
                  <th className="py-2">Status &amp; Action</th>
                </tr>
              </thead>
              <tbody>
                {returns.map((r) => (
                  <tr key={r.return_id} className="border-b border-border/60">
                    <td className="py-2 font-mono text-[11px]">{r.return_id.slice(0, 12)}</td>
                    <td className="py-2">
                      {onOpenOrder ? (
                        <button
                          type="button"
                          onClick={() => onOpenOrder(r.order_id)}
                          className="font-mono text-[10px] text-primary hover:underline cursor-pointer"
                        >
                          {r.order_id.slice(0, 14)}
                        </button>
                      ) : (
                        <div className="font-mono text-[10px] text-muted-foreground">{r.order_id.slice(0, 14)}</div>
                      )}
                      <div>{r.reason}</div>
                    </td>
                    <td className="py-2">{formatCents(r.refund_amount_cents)}</td>
                    <td className="py-2 space-x-1.5">
                      <span className="font-medium">{r.status}</span>
                      {has("returns:approve") && r.status === "requested" && (
                        <>
                          {has("payments:refund") && (
                            <ConfirmButton
                              label="Approve + Refund"
                              confirmLabel="Confirm Refund?"
                              tone="primary"
                              onConfirm={() => run(() => onProcessReturn(r.return_id, "refunded"), "Return approved & refunded")}
                            />
                          )}
                          <ConfirmButton
                            label="Reject"
                            confirmLabel="Confirm Reject?"
                            tone="danger"
                            onConfirm={() => run(() => onProcessReturn(r.return_id, "rejected"), "Return rejected")}
                          />
                        </>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {ordForReturn && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const selectedOrder = orders.find((o) => o.order_id === (orderId || ordForReturn.order_id)) ?? ordForReturn;
                void run(() =>
                  onCreateReturn(selectedOrder.order_id, retReason, selectedOrder.total_cents),
                );
              }}
              className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs"
            >
              <h3 className="text-sm font-semibold">Request Return</h3>
              <select
                aria-label="Order to return"
                value={orderId || ordForReturn.order_id}
                onChange={(e) => setOrderId(e.target.value)}
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              >
                {orders.map((o) => (
                  <option key={o.order_id} value={o.order_id}>
                    {o.order_id.slice(0, 12)} ({formatCents(o.total_cents)})
                  </option>
                ))}
              </select>
              <input
                required
                value={retReason}
                onChange={(e) => setRetReason(e.target.value)}
                placeholder="Return reason"
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              />
              <button
                type="submit"
                className="w-full rounded-lg bg-primary py-2 font-semibold text-primary-foreground cursor-pointer"
              >
                Submit Return Request
              </button>
            </form>
          )}
        </div>

        {exceptions.length > 0 && (
          <div className="rounded-xl border border-amber-500/30 bg-card p-4 space-y-2.5 text-xs">
            <h3 className="text-sm font-semibold">Operational Exceptions Queue ({exceptions.length})</h3>
            <div className="space-y-2">
              {exceptions.map((ex) => (
                <div key={ex.exception_id} className="flex flex-wrap items-center justify-between gap-2 border-b border-border/60 pb-2">
                  <div>
                    <div className="font-medium">
                      [{ex.severity}] {ex.category ?? ex.kind ?? "exception"} — {ex.entity_type ?? ex.reference_type ?? "record"} {ex.entity_id ?? ex.reference_id ?? ex.exception_id}
                    </div>
                    <div className="text-muted-foreground">{ex.required_action ?? ex.summary ?? ex.evidence?.[0] ?? "Action required"}</div>
                  </div>
                  {ex.status !== "resolved" && has("exceptions:resolve") && onResolveException ? (
                    <button
                      type="button"
                      onClick={() => void run(() => onResolveException(ex.exception_id, "Resolved via Studio admin console"))}
                      className="rounded-md bg-primary px-2.5 py-1 text-[11px] font-semibold text-primary-foreground cursor-pointer"
                    >
                      Resolve Exception
                    </button>
                  ) : (
                    <span className="font-mono text-[11px] text-muted-foreground">{ex.status}</span>
                  )}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {err && <div className="rounded-lg bg-destructive/10 px-3 py-2 text-xs text-destructive">{err}</div>}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="lg:col-span-2 space-y-3">
          {tickets.map((t) => (
            <div key={t.ticket_id} className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <LifeBuoy className="h-4 w-4 text-primary" />
                  <strong className="text-sm">{t.subject}</strong>
                  <span className="rounded-full border border-border px-2 py-0.5 text-[10px] font-semibold">
                    {t.priority} · {t.status}
                  </span>
                  {t.order_id && onOpenOrder && (
                    <button
                      type="button"
                      onClick={() => onOpenOrder(t.order_id!)}
                      className="rounded-full border border-border px-2 py-0.5 font-mono text-[10px] text-primary hover:bg-muted cursor-pointer"
                    >
                      {t.order_id.slice(0, 14)}
                    </button>
                  )}
                </div>
                {has("tickets:write") && (
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => void run(() => onResolveTicket(t.ticket_id, "resolved"))}
                      className="rounded-md border border-border px-2 py-1 text-[10px] hover:bg-muted cursor-pointer"
                    >
                      Mark Resolved
                    </button>
                  </div>
                )}
              </div>
              <div className="space-y-1.5">
                {t.messages.map((m) => (
                  <div
                    key={m.message_id}
                    className={
                      m.is_internal
                        ? "rounded-lg border border-amber-500/35 bg-amber-500/10 p-2"
                        : "rounded-lg border border-border bg-background-lighter/60 p-2"
                    }
                  >
                    <div className="flex items-center gap-1.5 text-[10px] text-muted-foreground">
                      <strong className="text-foreground">{m.author_name}</strong>
                      <span>({m.author_role})</span>
                      {m.is_internal && (
                        <span className="inline-flex items-center gap-0.5 text-amber-700 dark:text-amber-300 font-semibold">
                          <Lock className="h-2.5 w-2.5" /> Internal Note
                        </span>
                      )}
                    </div>
                    <p className="mt-0.5 text-xs text-foreground">{m.body}</p>
                  </div>
                ))}
              </div>
              {(isCustomer || has("tickets:write")) && (
                <div className="flex flex-wrap items-center gap-2 pt-1">
                  <input
                    value={replyDrafts[t.ticket_id] ?? ""}
                    onChange={(e) => setReplyDrafts({ ...replyDrafts, [t.ticket_id]: e.target.value })}
                    placeholder="Write ticket reply..."
                    className="flex-1 min-w-[200px] rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs"
                  />
                  {!isCustomer && (
                    <label className="inline-flex items-center gap-1 text-[11px] text-muted-foreground cursor-pointer">
                      <input
                        type="checkbox"
                        checked={Boolean(internalFlags[t.ticket_id])}
                        onChange={(e) =>
                          setInternalFlags({ ...internalFlags, [t.ticket_id]: e.target.checked })
                        }
                      />
                      <span>Internal Note</span>
                    </label>
                  )}
                  <button
                    type="button"
                    onClick={() =>
                      void run(async () => {
                        const txt = replyDrafts[t.ticket_id] ?? "";
                        await onReplyTicket(t.ticket_id, txt, !isCustomer && Boolean(internalFlags[t.ticket_id]));
                        setReplyDrafts({ ...replyDrafts, [t.ticket_id]: "" });
                      })
                    }
                    className="rounded-lg bg-primary px-3 py-1.5 text-xs font-semibold text-primary-foreground cursor-pointer"
                  >
                    Post
                  </button>
                </div>
              )}
            </div>
          ))}
        </div>

        {(isCustomer || has("tickets:write")) && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void run(async () => {
                await onCreateTicket({
                  customer_id: isCustomer ? undefined : customerId || customers[0]?.customer_id,
                  order_id: orderId || undefined,
                  subject,
                  body,
                  priority,
                });
                setSubject("");
                setBody("");
              });
            }}
            className="rounded-xl border border-border bg-card p-4 space-y-2.5 text-xs h-fit"
          >
            <h3 className="text-sm font-semibold">Open Support Ticket</h3>
            {!isCustomer && customers.length > 0 && (
              <select
                aria-label="Customer for ticket"
                value={customerId || customers[0]?.customer_id || ""}
                onChange={(e) => setCustomerId(e.target.value)}
                className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
              >
                {customers.map((c) => (
                  <option key={c.customer_id} value={c.customer_id}>
                    {c.name} ({c.email})
                  </option>
                ))}
              </select>
            )}
            <select
              aria-label="Linked order"
              value={orderId}
              onChange={(e) => setOrderId(e.target.value)}
              className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
            >
              <option value="">No linked order</option>
              {orders.map((o) => (
                <option key={o.order_id} value={o.order_id}>
                  Order {o.order_id.slice(0, 12)} ({formatCents(o.total_cents)})
                </option>
              ))}
            </select>
            <select
              aria-label="Ticket priority"
              value={priority}
              onChange={(e) => setPriority(e.target.value as "low" | "normal" | "high" | "urgent")}
              className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
            >
              <option value="low">Low Priority</option>
              <option value="normal">Normal Priority</option>
              <option value="high">High Priority</option>
              <option value="urgent">Urgent Priority</option>
            </select>
            <input
              required
              value={subject}
              onChange={(e) => setSubject(e.target.value)}
              placeholder="Ticket subject"
              className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
            />
            <textarea
              required
              rows={3}
              value={body}
              onChange={(e) => setBody(e.target.value)}
              placeholder="Describe the customer issue..."
              className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5"
            />
            <button
              type="submit"
              className="w-full rounded-lg bg-primary py-2 font-semibold text-primary-foreground cursor-pointer"
            >
              Create Ticket
            </button>
          </form>
        )}
      </div>
    </div>
  );
}
