// [LAYER: UI]
import { useMemo, useState } from "react";
import {
  Archive,
  Copy,
  Database,
  Download,
  Minimize2,
  RefreshCw,
  Search,
  Trash2,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { EmptyState } from "@/components/ui/EmptyState";
import { useToast } from "@/components/ui/Toast";
import { formatRelativeTime } from "@/lib/utils";
import type {
  CacheStatsResponse,
  CasBlob,
  CompressionResult,
  UsageAttribution,
} from "@/types/galxai";

interface LedgerCacheViewProps {
  cacheStats: CacheStatsResponse | null;
  usages: UsageAttribution[];
  casBlobs: CasBlob[];
  onInvalidateCache: () => Promise<void>;
  onCompress: (text: string) => Promise<CompressionResult>;
  onStoreCas: (content: string) => Promise<CasBlob>;
  onRefresh: () => Promise<void>;
}

export function LedgerCacheView({
  cacheStats,
  usages,
  casBlobs,
  onInvalidateCache,
  onCompress,
  onStoreCas,
  onRefresh,
}: LedgerCacheViewProps) {
  const { toast } = useToast();
  const [compressInput, setCompressInput] = useState(
    "Basically, we really want the federated inference router to actually select the least loaded healthy shard.",
  );
  const [compressResult, setCompressResult] =
    useState<CompressionResult | null>(null);
  const [compressing, setCompressing] = useState(false);

  const [casInput, setCasInput] = useState(
    '{"system_prompt":"You are a calm, capable assistant."}',
  );
  const [storingCas, setStoringCas] = useState(false);
  const [inspectedBlob, setInspectedBlob] = useState<CasBlob | null>(null);

  const [confirmInvalidate, setConfirmInvalidate] = useState(false);
  const [invalidating, setInvalidating] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [usageQuery, setUsageQuery] = useState("");

  const hits = cacheStats?.cache.hits ?? 0;
  const misses = cacheStats?.cache.misses ?? 0;
  const hitRate =
    hits + misses > 0 ? Math.round((hits / (hits + misses)) * 100) : 0;

  const filteredUsages = useMemo(() => {
    const q = usageQuery.trim().toLowerCase();
    if (!q) return usages;
    return usages.filter(
      (u) =>
        u.run_id.toLowerCase().includes(q) ||
        u.model.toLowerCase().includes(q) ||
        u.shard_id.toLowerCase().includes(q),
    );
  }, [usages, usageQuery]);

  const exportUsageCsv = () => {
    const csvCell = (val: string | number) => {
      const s = String(val);
      return /[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    const header = "run_id,tenant_id,model,shard_id,provider,total_tokens,recorded_at\n";
    const rows = filteredUsages
      .map((u) =>
        [
          u.run_id,
          u.tenant_id,
          u.model,
          u.shard_id,
          u.provider,
          u.total_tokens,
          u.recorded_at,
        ]
          .map(csvCell)
          .join(","),
      )
      .join("\n");
    const blob = new Blob([header + rows], { type: "text/csv" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "galxai-usage-ledger.csv";
    a.click();
    URL.revokeObjectURL(url);
    toast({ title: "Exported usage ledger CSV", tone: "success" });
  };

  return (
    <div className="h-full overflow-y-auto px-4 sm:px-6 py-7">
      <div className="mx-auto max-w-4xl space-y-8">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-semibold tracking-tight text-foreground">
              Ledger, JoyRide Cache & CAS
            </h1>
            <p className="text-sm text-muted-foreground">
              Inspect cache hit efficiency, compress prompt payloads, and manage
              content-addressed blobs.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              loading={refreshing}
              onClick={async () => {
                setRefreshing(true);
                try {
                  await onRefresh();
                  toast({ title: "Ledger & cache refreshed", tone: "info" });
                } finally {
                  setRefreshing(false);
                }
              }}
            >
              <RefreshCw className="h-3.5 w-3.5" />
              <span>Refresh</span>
            </Button>
            <Button
              variant="outline"
              onClick={() => setConfirmInvalidate(true)}
              className="text-destructive hover:bg-destructive/10"
            >
              <Trash2 className="h-3.5 w-3.5" />
              <span>Invalidate Cache</span>
            </Button>
          </div>
        </div>

        {/* JoyRide Cache Summary */}
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
          <StatTile
            label="Hit Rate"
            value={`${hitRate}%`}
            sub={`${hits} hits / ${misses} misses`}
          />
          <StatTile
            label="Cached Entries"
            value={String(cacheStats?.cache.entries ?? 0)}
            sub="Scoped to tenant"
          />
          <StatTile
            label="Tokens Saved"
            value={(cacheStats?.cache.tokens_saved ?? 0).toLocaleString()}
            sub="JoyRide + Single-Flight"
          />
          <StatTile
            label="CAS Dedup"
            value={`${Math.round((cacheStats?.efficiency.cas_dedup_bytes ?? 0) / 1024)} KB`}
            sub={`${cacheStats?.efficiency.single_flight_coalesced ?? 0} coalesced`}
          />
        </div>

        {/* Token Compression & CAS Playground */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="rounded-xl border border-border bg-card p-4 space-y-3">
            <div className="flex items-center gap-2 text-xs font-medium text-foreground">
              <Minimize2 className="h-3.5 w-3.5 text-primary" />
              <span>Token Compression (/v1/compress)</span>
            </div>
            <textarea
              value={compressInput}
              onChange={(e) => setCompressInput(e.target.value)}
              aria-label="Prompt text to compress"
              rows={3}
              className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus:outline-none focus:border-ring"
            />
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] text-muted-foreground">
                {compressResult
                  ? `Saved ~${compressResult.estimated_tokens_saved} tokens (${compressResult.original_chars} → ${compressResult.compressed_chars} chars)`
                  : "Test lossless/heuristic prompt compaction"}
              </span>
              <Button
                variant="primary"
                size="sm"
                loading={compressing}
                disabled={!compressInput.trim()}
                onClick={async () => {
                  setCompressing(true);
                  try {
                    const res = await onCompress(compressInput);
                    setCompressResult(res);
                  } catch (err) {
                    toast({
                      title: "Compression failed",
                      description:
                        err instanceof Error ? err.message : "Unknown error",
                      tone: "error",
                    });
                  } finally {
                    setCompressing(false);
                  }
                }}
              >
                Compress
              </Button>
            </div>
            {compressResult && (
              <div className="rounded-lg bg-background-darker p-2.5 font-mono text-[11px] text-foreground">
                {compressResult.compressed_text}
              </div>
            )}
          </div>

          <div className="rounded-xl border border-border bg-card p-4 space-y-3">
            <div className="flex items-center gap-2 text-xs font-medium text-foreground">
              <Archive className="h-3.5 w-3.5 text-primary" />
              <span>Content-Addressed Storage (/v1/cas)</span>
            </div>
            <textarea
              value={casInput}
              onChange={(e) => setCasInput(e.target.value)}
              aria-label="CAS blob payload"
              rows={3}
              className="w-full rounded-lg border border-border bg-background px-3 py-2 font-mono text-xs text-foreground focus:outline-none focus:border-ring"
            />
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] text-muted-foreground">
                {casBlobs.length} blobs stored locally
              </span>
              <Button
                variant="primary"
                size="sm"
                loading={storingCas}
                disabled={!casInput.trim()}
                onClick={async () => {
                  setStoringCas(true);
                  try {
                    const blob = await onStoreCas(casInput);
                    toast({
                      title: "CAS blob stored",
                      description: `${blob.hash.slice(0, 14)}… (${blob.size_bytes} B)`,
                      tone: "success",
                    });
                  } catch (err) {
                    toast({
                      title: "Failed to store blob",
                      description:
                        err instanceof Error ? err.message : "Unknown error",
                      tone: "error",
                    });
                  } finally {
                    setStoringCas(false);
                  }
                }}
              >
                Store Blob
              </Button>
            </div>
            {casBlobs.length > 0 && (
              <div className="space-y-1.5 max-h-28 overflow-y-auto">
                {casBlobs.map((b) => (
                  <button
                    key={b.hash}
                    type="button"
                    onClick={() => setInspectedBlob(b)}
                    className="flex w-full items-center justify-between rounded-md bg-background-darker px-2.5 py-1.5 font-mono text-[11px] hover:bg-muted transition-colors cursor-pointer"
                  >
                    <span className="truncate max-w-[70%] text-foreground">
                      {b.hash}
                    </span>
                    <span className="text-muted-foreground">
                      {b.size_bytes} B
                    </span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Usage Attributions */}
        <section className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-muted-foreground">
              <Database className="h-3.5 w-3.5" />
              <span>D1 Usage Attributions ({filteredUsages.length})</span>
            </h2>
            {usages.length > 0 && (
              <div className="flex items-center gap-2">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground" />
                  <input
                    value={usageQuery}
                    onChange={(e) => setUsageQuery(e.target.value)}
                    placeholder="Filter runs…"
                    aria-label="Filter usage attributions"
                    className="rounded-lg border border-border bg-card pl-7 pr-2.5 py-1 text-xs text-foreground focus:outline-none focus:border-ring"
                  />
                </div>
                <Button variant="outline" size="sm" onClick={exportUsageCsv}>
                  <Download className="h-3 w-3" />
                  <span>CSV</span>
                </Button>
              </div>
            )}
          </div>

          {usages.length === 0 ? (
            <EmptyState
              icon={Database}
              title="No usage attributions yet"
              description="Submit a prompt on New App or App Builder to record token attribution entries in the D1 ledger."
            />
          ) : (
            <div className="overflow-x-auto rounded-xl border border-border bg-card">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-border bg-background-lighter/60 text-muted-foreground">
                  <tr>
                    <th className="px-4 py-2.5 font-medium">Run ID</th>
                    <th className="px-4 py-2.5 font-medium">Model</th>
                    <th className="px-4 py-2.5 font-medium">Shard</th>
                    <th className="px-4 py-2.5 font-medium">Tokens</th>
                    <th className="px-4 py-2.5 font-medium">Recorded</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border/60">
                  {filteredUsages.map((u) => (
                    <tr key={u.run_id} className="hover:bg-muted/30">
                      <td className="px-4 py-2.5 font-mono text-foreground">
                        {u.run_id}
                      </td>
                      <td className="px-4 py-2.5 font-mono text-foreground">
                        {u.model}
                      </td>
                      <td className="px-4 py-2.5 font-mono text-muted-foreground">
                        {u.shard_id}
                      </td>
                      <td className="px-4 py-2.5 font-mono text-foreground">
                        {u.total_tokens.toLocaleString()}
                      </td>
                      <td className="px-4 py-2.5 text-muted-foreground">
                        {formatRelativeTime(u.recorded_at)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      </div>

      {/* Confirm Invalidate Cache Dialog */}
      <Dialog
        open={confirmInvalidate}
        onClose={() => setConfirmInvalidate(false)}
        title="Invalidate JoyRide Cache?"
        description="This clears all cached inference entries for the active tenant. Subsequent matching prompts will miss the cache until repopulated."
        maxWidthClass="max-w-md"
      >
        <div className="flex justify-end gap-2">
          <Button variant="outline" onClick={() => setConfirmInvalidate(false)}>
            Cancel
          </Button>
          <Button
            variant="destructive"
            loading={invalidating}
            onClick={async () => {
              setInvalidating(true);
              try {
                await onInvalidateCache();
                toast({ title: "JoyRide cache invalidated", tone: "success" });
                setConfirmInvalidate(false);
              } finally {
                setInvalidating(false);
              }
            }}
          >
            Invalidate Cache
          </Button>
        </div>
      </Dialog>

      {/* CAS Blob Inspector Dialog */}
      <Dialog
        open={!!inspectedBlob}
        onClose={() => setInspectedBlob(null)}
        title="Content-Addressed Blob"
        description={
          inspectedBlob
            ? `${inspectedBlob.size_bytes} bytes · ${formatRelativeTime(inspectedBlob.created_at)}`
            : undefined
        }
      >
        {inspectedBlob && (
          <div className="space-y-3">
            <div className="flex items-center justify-between gap-2 rounded-lg bg-background-darker px-3 py-2 font-mono text-[11px] text-foreground">
              <span className="truncate">{inspectedBlob.hash}</span>
              <button
                type="button"
                onClick={() => {
                  navigator.clipboard.writeText(inspectedBlob.hash);
                  toast({ title: "Copied SHA-256 hash", tone: "info" });
                }}
                className="shrink-0 text-muted-foreground hover:text-foreground"
                aria-label="Copy hash"
              >
                <Copy className="h-3.5 w-3.5" />
              </button>
            </div>
            <pre className="max-h-56 overflow-auto rounded-lg border border-border bg-background p-3 font-mono text-xs text-foreground">
              {inspectedBlob.content_preview}
            </pre>
          </div>
        )}
      </Dialog>
    </div>
  );
}

function StatTile({
  label,
  value,
  sub,
}: {
  label: string;
  value: string;
  sub: string;
}) {
  return (
    <div className="rounded-xl border border-border bg-card p-3.5">
      <div className="text-[11px] text-muted-foreground">{label}</div>
      <div className="mt-1 text-lg font-semibold tracking-tight text-foreground">
        {value}
      </div>
      <div className="mt-0.5 text-[11px] text-muted-foreground">{sub}</div>
    </div>
  );
}
