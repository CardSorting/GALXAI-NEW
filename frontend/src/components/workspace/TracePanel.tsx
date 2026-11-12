// [LAYER: UI]
import { useState } from "react";
import {
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Copy,
  Radio,
  ShieldCheck,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import type { BuilderMessage } from "@/types/galxai";

interface TracePanelProps {
  message: BuilderMessage | undefined;
}

export function TracePanel({ message }: TracePanelProps) {
  const [copiedChecksum, setCopiedChecksum] = useState(false);
  const [showRawEvents, setShowRawEvents] = useState(false);

  if (!message) {
    return (
      <div className="flex h-full items-center justify-center p-6 text-xs text-muted-foreground">
        Submit a prompt to inspect federated routing, shard selection, and R2
        manifest verification.
      </div>
    );
  }

  const events = message.events ?? [];
  const checksum = message.manifest?.result_checksum_sha256;

  const copyChecksum = () => {
    if (!checksum) return;
    navigator.clipboard.writeText(checksum);
    setCopiedChecksum(true);
    window.setTimeout(() => setCopiedChecksum(false), 1500);
  };

  return (
    <div className="h-full overflow-y-auto p-4 space-y-4">
      {/* KPI Summary */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
        <div className="rounded-xl border border-border bg-card p-3">
          <div className="text-[11px] text-muted-foreground">Shard</div>
          <div className="mt-0.5 font-mono text-xs font-semibold text-foreground truncate">
            {message.shard_id ?? "—"}
          </div>
        </div>
        <div className="rounded-xl border border-border bg-card p-3">
          <div className="text-[11px] text-muted-foreground">Provider</div>
          <div className="mt-0.5 text-xs font-semibold text-foreground truncate">
            {message.provider ?? "—"}
          </div>
        </div>
        <div className="rounded-xl border border-border bg-card p-3">
          <div className="text-[11px] text-muted-foreground">Tokens</div>
          <div className="mt-0.5 text-sm font-semibold text-foreground">
            {message.result?.usage.total_tokens ?? "—"}
          </div>
        </div>
        <div className="rounded-xl border border-border bg-card p-3">
          <div className="text-[11px] text-muted-foreground">Latency</div>
          <div className="mt-0.5 text-sm font-semibold text-foreground">
            {message.result ? `${message.result.latency_ms} ms` : "—"}
          </div>
        </div>
      </div>

      {/* Execution Timeline */}
      <div className="rounded-xl border border-border bg-card p-3.5 space-y-2.5">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-1.5 text-xs font-medium text-foreground">
            <Radio className="h-3.5 w-3.5 text-primary" />
            <span>Federated Execution Pipeline</span>
          </div>
          {message.result?.cache_hit && (
            <Badge variant="success">JoyRide Cache Hit</Badge>
          )}
        </div>

        <ol className="space-y-2 border-l border-border ml-1.5 pl-3.5">
          {events.map((ev) => (
            <li key={ev.id} className="relative text-xs">
              <span className="absolute -left-[19px] top-1 h-2 w-2 rounded-full bg-primary ring-2 ring-card" />
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono font-medium text-foreground">
                  {ev.event}
                </span>
                <span className="font-mono text-[10px] text-muted-foreground">
                  #{ev.id}
                </span>
              </div>
              {Object.keys(ev.data).length > 0 && (
                <div className="mt-0.5 text-[11px] text-muted-foreground truncate">
                  {Object.entries(ev.data)
                    .map(([k, v]) => `${k}: ${typeof v === "string" ? v : JSON.stringify(v)}`)
                    .join(" · ")}
                </div>
              )}
            </li>
          ))}
        </ol>
      </div>

      {/* R2 Manifest */}
      {checksum && (
        <div className="rounded-xl border border-border bg-card p-3.5 space-y-2">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-1.5 text-xs font-medium text-foreground">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-500" />
              <span>R2 Manifest SHA-256</span>
            </div>
            <button
              type="button"
              onClick={copyChecksum}
              className="flex items-center gap-1 text-[11px] text-muted-foreground hover:text-foreground"
            >
              {copiedChecksum ? (
                <Check className="h-3 w-3 text-emerald-500" />
              ) : (
                <Copy className="h-3 w-3" />
              )}
              <span>{copiedChecksum ? "Copied" : "Copy"}</span>
            </button>
          </div>
          <div className="rounded-lg bg-background-darker px-3 py-2 font-mono text-[11px] text-foreground break-all">
            {checksum}
          </div>
        </div>
      )}

      {/* Collapsible Raw SSE JSON */}
      <div className="rounded-xl border border-border bg-card overflow-hidden">
        <button
          type="button"
          onClick={() => setShowRawEvents((v) => !v)}
          className="flex w-full items-center justify-between px-3.5 py-2.5 text-xs font-medium text-muted-foreground hover:text-foreground transition-colors"
        >
          <span className="flex items-center gap-1.5">
            <CheckCircle2 className="h-3.5 w-3.5" />
            <span>Raw SSE Event Payloads ({events.length})</span>
          </span>
          {showRawEvents ? (
            <ChevronDown className="h-3.5 w-3.5" />
          ) : (
            <ChevronRight className="h-3.5 w-3.5" />
          )}
        </button>
        {showRawEvents && (
          <div className="border-t border-border p-3 space-y-2 bg-background-darker">
            {events.map((ev) => (
              <div
                key={ev.id}
                className="rounded-lg border border-border bg-card p-2.5 font-mono text-[11px]"
              >
                <div className="font-semibold text-primary">
                  id: {ev.id} · {ev.event}
                </div>
                <pre className="mt-1 overflow-x-auto text-muted-foreground">
                  {JSON.stringify(ev.data, null, 2)}
                </pre>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
