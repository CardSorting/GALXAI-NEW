// [LAYER: UI]
import { useMemo, useState } from "react";
import { Plus, Search, Server, Shield } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { EmptyState } from "@/components/ui/EmptyState";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/utils";
import type {
  AppSettings,
  Capability,
  PoolRegistrationRequest,
  ProviderKind,
  ShardRecord,
  ShardRegistrationRequest,
  WorkloadPool,
} from "@/types/galxai";

interface ShardsPoolsViewProps {
  shards: ShardRecord[];
  pools: WorkloadPool[];
  connectionMode?: AppSettings["connectionMode"];
  onRegisterShard: (req: ShardRegistrationRequest) => Promise<void>;
  onRegisterPool: (req: PoolRegistrationRequest) => Promise<void>;
}

const PROVIDERS: ProviderKind[] = ["OpenAI", "Anthropic", "Gemini", "Local"];
const ALL_CAPS: Capability[] = [
  "Reasoning",
  "LowLatency",
  "ToolsAndCode",
  "Streaming",
  "LongContext",
];

export function ShardsPoolsView({
  shards,
  pools,
  connectionMode = "auto",
  onRegisterShard,
  onRegisterPool,
}: ShardsPoolsViewProps) {
  const { toast } = useToast();
  const [showShardModal, setShowShardModal] = useState(false);
  const [showPoolModal, setShowPoolModal] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [providerFilter, setProviderFilter] = useState<string>("all");

  // Shard form state
  const [shardId, setShardId] = useState("shard_custom_1");
  const [provider, setProvider] = useState<ProviderKind>("OpenAI");
  const [apiKey, setApiKey] = useState("sk-tenant-key-demo");
  const [modelId, setModelId] = useState("gpt-4o");
  const [maxConcurrency, setMaxConcurrency] = useState(4);
  const [shardCaps, setShardCaps] = useState<Capability[]>([
    "Reasoning",
    "Streaming",
  ]);
  const [submittingShard, setSubmittingShard] = useState(false);
  const [shardError, setShardError] = useState<string | null>(null);

  // Pool form state
  const [poolId, setPoolId] = useState("pool_custom");
  const [poolName, setPoolName] = useState("Custom Inference Pool");
  const [poolShardIds, setPoolShardIds] = useState<string[]>([]);
  const [submittingPool, setSubmittingPool] = useState(false);
  const [poolError, setPoolError] = useState<string | null>(null);

  const filteredShards = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return shards.filter((s) => {
      if (providerFilter !== "all" && s.provider !== providerFilter) {
        return false;
      }
      if (!q) return true;
      return (
        s.shard_id.toLowerCase().includes(q) ||
        s.provider.toLowerCase().includes(q) ||
        s.model_evidence.some((ev) => ev.model_id.toLowerCase().includes(q))
      );
    });
  }, [shards, searchQuery, providerFilter]);

  const filteredPools = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return pools;
    return pools.filter(
      (p) =>
        p.name.toLowerCase().includes(q) ||
        p.pool_id.toLowerCase().includes(q) ||
        p.shard_ids.some((id) => id.toLowerCase().includes(q)),
    );
  }, [pools, searchQuery]);

  const handleCreateShard = async (e: React.FormEvent) => {
    e.preventDefault();
    setShardError(null);
    if (!shardId.trim() || !modelId.trim()) {
      setShardError("Shard ID and Model Evidence ID are required.");
      return;
    }
    setSubmittingShard(true);
    try {
      await onRegisterShard({
        shard_id: shardId.trim(),
        provider,
        api_key: apiKey.trim() || "sk-demo",
        max_concurrency: Math.max(1, maxConcurrency),
        model_evidence: [
          {
            model_id: modelId.trim(),
            capabilities: shardCaps,
            verified_at: new Date().toISOString(),
          },
        ],
      });
      toast({
        title: "Shard registered",
        description: `${shardId.trim()} (${provider}) is now active.`,
        tone: "success",
      });
      setShowShardModal(false);
    } catch (err) {
      setShardError(
        err instanceof Error ? err.message : "Failed to register shard.",
      );
    } finally {
      setSubmittingShard(false);
    }
  };

  const handleCreatePool = async (e: React.FormEvent) => {
    e.preventDefault();
    setPoolError(null);
    if (!poolId.trim() || !poolName.trim()) {
      setPoolError("Pool ID and Display Name are required.");
      return;
    }
    setSubmittingPool(true);
    try {
      await onRegisterPool({
        pool_id: poolId.trim(),
        name: poolName.trim(),
        required_capabilities: ["Reasoning"],
        supported_models: [],
        shard_ids: poolShardIds,
        policy: "LeastLoaded",
        max_pool_concurrency: 10,
      });
      toast({
        title: "Workload pool created",
        description: `${poolName.trim()} (${poolShardIds.length} shards)`,
        tone: "success",
      });
      setShowPoolModal(false);
    } catch (err) {
      setPoolError(
        err instanceof Error ? err.message : "Failed to create workload pool.",
      );
    } finally {
      setSubmittingPool(false);
    }
  };

  return (
    <div className="h-full overflow-y-auto px-4 sm:px-6 py-7">
      <div className="mx-auto max-w-4xl space-y-6">
        {/* Header */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-semibold tracking-tight text-foreground">
              Shards & Workload Pools
            </h1>
            <p className="text-sm text-muted-foreground">
              Manage provider credentials, capability evidence, and federated
              routing pools.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              onClick={() => {
                setShardError(null);
                if (shards.some((s) => s.shard_id === shardId)) {
                  setShardId(`shard_custom_${shards.length + 1}`);
                }
                setShowShardModal(true);
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              <span>Register Shard</span>
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setPoolError(null);
                if (pools.some((p) => p.pool_id === poolId)) {
                  setPoolId(`pool_custom_${pools.length + 1}`);
                }
                setPoolShardIds(shards.map((s) => s.shard_id));
                setShowPoolModal(true);
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              <span>Create Pool</span>
            </Button>
          </div>
        </div>

        {/* Search & Filter Bar */}
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="relative flex-1 min-w-[200px]">
            <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
            <input
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search shards, models, or pools…"
              aria-label="Search shards and pools"
              className="w-full rounded-lg border border-border bg-card pl-8 pr-3 py-1.5 text-xs text-foreground placeholder:text-muted-foreground/70 focus:outline-none focus:border-ring"
            />
          </div>
          <select
            aria-label="Filter by provider"
            value={providerFilter}
            onChange={(e) => setProviderFilter(e.target.value)}
            className="rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:outline-none focus:border-ring cursor-pointer"
          >
            <option value="all">All Providers</option>
            {PROVIDERS.map((p) => (
              <option key={p} value={p}>
                {p}
              </option>
            ))}
          </select>
        </div>

        {/* Shards Section */}
        <section className="space-y-3">
          <h2 className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-muted-foreground">
            <Server className="h-3.5 w-3.5" />
            <span>
              Provider Shards ({filteredShards.length}
              {filteredShards.length !== shards.length
                ? ` of ${shards.length}`
                : ""}
              )
            </span>
          </h2>
          {filteredShards.length === 0 ? (
            <EmptyState
              icon={Server}
              title="No matching shards"
              description="Register a provider shard or clear your search filter to see available capacity."
              action={
                shards.length === 0 ? (
                  <Button
                    variant="primary"
                    onClick={() => setShowShardModal(true)}
                  >
                    Register First Shard
                  </Button>
                ) : (
                  <Button
                    variant="outline"
                    onClick={() => {
                      setSearchQuery("");
                      setProviderFilter("all");
                    }}
                  >
                    Clear Filters
                  </Button>
                )
              }
            />
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {filteredShards.map((shard) => {
                const utilPct = Math.min(
                  100,
                  Math.round(
                    (shard.active_leases / Math.max(1, shard.max_concurrency)) *
                      100,
                  ),
                );
                return (
                  <div
                    key={shard.shard_id}
                    className="rounded-xl border border-border bg-card p-4 space-y-3"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div>
                        <div className="flex items-center gap-2">
                          <span
                            className={cn(
                              "h-2 w-2 rounded-full",
                              shard.healthy
                                ? "bg-emerald-500"
                                : "bg-destructive",
                            )}
                          />
                          <span className="font-mono text-sm font-medium text-foreground">
                            {shard.shard_id}
                          </span>
                        </div>
                        <span className="text-xs text-muted-foreground">
                          {shard.provider} · Tenant {shard.tenant_id}
                        </span>
                      </div>
                      <Badge variant={shard.healthy ? "success" : "destructive"}>
                        {shard.healthy ? "Healthy" : "Degraded"}
                      </Badge>
                    </div>

                    {/* Capacity Bar */}
                    <div className="space-y-1">
                      <div className="flex items-center justify-between text-[11px] text-muted-foreground">
                        <span>Concurrency leases</span>
                        <span className="font-mono">
                          {shard.active_leases}/{shard.max_concurrency}
                        </span>
                      </div>
                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted">
                        <div
                          className="h-full rounded-full bg-primary transition-all"
                          style={{ width: `${utilPct}%` }}
                        />
                      </div>
                    </div>

                    <div className="space-y-1.5">
                      {shard.model_evidence.map((ev) => (
                        <div
                          key={ev.model_id}
                          className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-background-lighter px-2.5 py-1.5 text-xs"
                        >
                          <span className="font-mono font-medium text-foreground">
                            {ev.model_id}
                          </span>
                          <div className="flex flex-wrap gap-1">
                            {ev.capabilities.map((cap) => (
                              <span
                                key={cap}
                                className="rounded bg-primary/10 px-1.5 py-0.5 text-[10px] text-primary"
                              >
                                {cap}
                              </span>
                            ))}
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* Pools Section */}
        <section className="space-y-3">
          <h2 className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-muted-foreground">
            <Shield className="h-3.5 w-3.5" />
            <span>Workload Pools ({filteredPools.length})</span>
          </h2>
          {filteredPools.length === 0 ? (
            <EmptyState
              icon={Shield}
              title="No workload pools"
              description="Group shards into a workload pool with LeastLoaded or ProviderPreference routing."
            />
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {filteredPools.map((pool) => (
                <div
                  key={pool.pool_id}
                  className="rounded-xl border border-border bg-card p-4 space-y-2.5"
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="text-sm font-medium text-foreground truncate">
                        {pool.name}
                      </div>
                      <div className="font-mono text-[11px] text-muted-foreground truncate">
                        {pool.pool_id}
                      </div>
                    </div>
                    <Badge variant="outline">
                      {typeof pool.policy === "string"
                        ? pool.policy
                        : "ProviderPreference"}
                    </Badge>
                  </div>

                  <div className="flex flex-wrap gap-1.5 pt-1">
                    {pool.shard_ids.length === 0 ? (
                      <span className="text-[11px] text-muted-foreground">
                        No shards assigned
                      </span>
                    ) : (
                      pool.shard_ids.map((id) => (
                        <span
                          key={id}
                          className="rounded-md bg-muted px-2 py-0.5 font-mono text-[11px] text-foreground"
                        >
                          {id}
                        </span>
                      ))
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>

      {/* Register Shard Dialog */}
      <Dialog
        open={showShardModal}
        onClose={() => setShowShardModal(false)}
        title="Register Provider Shard"
        description="Add a tenant-isolated provider shard with AES-256-GCM encrypted credentials."
      >
        <form onSubmit={handleCreateShard} className="space-y-4">
          {shardError && (
            <div className="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive">
              {shardError}
            </div>
          )}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <label className="space-y-1 text-xs">
              <span className="text-muted-foreground">Shard ID</span>
              <input
                value={shardId}
                onChange={(e) => setShardId(e.target.value)}
                required
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 font-mono text-xs text-foreground"
              />
            </label>
            <label className="space-y-1 text-xs">
              <span className="text-muted-foreground">Provider</span>
              <select
                value={
                  connectionMode === "live" && provider === "Local"
                    ? "OpenAI"
                    : provider
                }
                onChange={(e) => setProvider(e.target.value as ProviderKind)}
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 text-xs text-foreground"
              >
                {(connectionMode === "live"
                  ? (["OpenAI", "Anthropic", "Gemini", "Mock"] as ProviderKind[])
                  : PROVIDERS
                ).map((p) => (
                  <option key={p} value={p}>
                    {p}
                  </option>
                ))}
              </select>
            </label>
            <label className="space-y-1 text-xs">
              <span className="text-muted-foreground">Model Evidence ID</span>
              <input
                value={modelId}
                onChange={(e) => setModelId(e.target.value)}
                required
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 font-mono text-xs text-foreground"
              />
            </label>
            <label className="space-y-1 text-xs">
              <span className="text-muted-foreground">Max Concurrency</span>
              <input
                type="number"
                min={1}
                max={64}
                value={maxConcurrency}
                onChange={(e) => setMaxConcurrency(Number(e.target.value))}
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 font-mono text-xs text-foreground"
              />
            </label>
            <label className="sm:col-span-2 space-y-1 text-xs">
              <span className="text-muted-foreground">API Key</span>
              <input
                type="password"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 font-mono text-xs text-foreground"
              />
            </label>
          </div>

          <div className="space-y-1.5">
            <span className="text-xs text-muted-foreground">Capabilities</span>
            <div className="flex flex-wrap gap-1.5">
              {ALL_CAPS.map((cap) => {
                const active = shardCaps.includes(cap);
                return (
                  <button
                    key={cap}
                    type="button"
                    onClick={() =>
                      setShardCaps((prev) =>
                        prev.includes(cap)
                          ? prev.filter((c) => c !== cap)
                          : [...prev, cap],
                      )
                    }
                    className={cn(
                      "rounded-md border px-2 py-0.5 text-[11px] font-medium cursor-pointer",
                      active
                        ? "border-primary/30 bg-primary/10 text-primary"
                        : "border-border text-muted-foreground",
                    )}
                  >
                    {cap}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <Button
              variant="outline"
              onClick={() => setShowShardModal(false)}
            >
              Cancel
            </Button>
            <Button type="submit" variant="primary" loading={submittingShard}>
              Save Shard
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Create Pool Dialog */}
      <Dialog
        open={showPoolModal}
        onClose={() => setShowPoolModal(false)}
        title="Create Workload Pool"
        description="Bind healthy shards into a logical routing pool."
      >
        <form onSubmit={handleCreatePool} className="space-y-4">
          {poolError && (
            <div className="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive">
              {poolError}
            </div>
          )}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <label className="space-y-1 text-xs">
              <span className="text-muted-foreground">Pool ID</span>
              <input
                value={poolId}
                onChange={(e) => setPoolId(e.target.value)}
                required
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 font-mono text-xs text-foreground"
              />
            </label>
            <label className="space-y-1 text-xs">
              <span className="text-muted-foreground">Display Name</span>
              <input
                value={poolName}
                onChange={(e) => setPoolName(e.target.value)}
                required
                className="w-full rounded-lg border border-border bg-background px-3 py-1.5 text-xs text-foreground"
              />
            </label>
          </div>
          <div className="space-y-1.5">
            <span className="text-xs text-muted-foreground">Member Shards</span>
            <div className="flex flex-wrap gap-1.5">
              {shards.map((s) => {
                const selected = poolShardIds.includes(s.shard_id);
                return (
                  <button
                    key={s.shard_id}
                    type="button"
                    onClick={() =>
                      setPoolShardIds((prev) =>
                        prev.includes(s.shard_id)
                          ? prev.filter((id) => id !== s.shard_id)
                          : [...prev, s.shard_id],
                      )
                    }
                    className={cn(
                      "rounded-md border px-2.5 py-1 font-mono text-[11px] cursor-pointer",
                      selected
                        ? "border-primary/30 bg-primary/10 text-primary"
                        : "border-border text-muted-foreground",
                    )}
                  >
                    {s.shard_id}
                  </button>
                );
              })}
            </div>
          </div>
          <div className="flex justify-end gap-2 pt-2">
            <Button variant="outline" onClick={() => setShowPoolModal(false)}>
              Cancel
            </Button>
            <Button type="submit" variant="primary" loading={submittingPool}>
              Create Pool
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
