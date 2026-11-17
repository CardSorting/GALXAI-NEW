// [LAYER: UI]
import { useMemo, useRef, useState, type KeyboardEvent } from "react";
import {
  AlertTriangle,
  AppWindow,
  ArrowUp,
  Copy,
  Cpu,
  ExternalLink,
  Globe,
  Hammer,
  Map,
  MessageCircle,
  Paperclip,
  Search,
  ShieldCheck,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import {
  INSPIRATION_PROMPTS,
  type InspirationCategory,
  type InspirationPrompt,
} from "@/data/inspiration-prompts";
import { MODELS } from "@/data/models";
import { resolveBackendPath } from "@/lib/site-urls";
import { cn, formatRelativeTime, readPromptAttachments } from "@/lib/utils";
import type {
  BuilderApp,
  CacheStatsResponse,
  Capability,
  ChatMode,
  NavSection,
  PromptAttachment,
  ShardRecord,
  WorkloadPool,
} from "@/types/galxai";

interface HomeViewProps {
  apps: BuilderApp[];
  shards: ShardRecord[];
  pools: WorkloadPool[];
  cacheStats: CacheStatsResponse | null;
  onCreateApp: (params: {
    prompt: string;
    model: string;
    poolId: string | null;
    capabilities: Capability[];
    mode: ChatMode;
    attachments?: PromptAttachment[];
  }) => void;
  onOpenApp: (appId: string) => void;
  onDuplicateApp: (appId: string) => void;
  onDeleteApp: (appId: string) => void;
  onNavigate: (section: NavSection) => void;
}

const MODES: {
  id: ChatMode;
  label: string;
  hint: string;
  placeholder: string;
  icon: typeof Hammer;
}[] = [
  {
    id: "build",
    label: "Build",
    hint: "Publishes HEAV3NS-MICRO page updates in React + TypeScript",
    placeholder:
      "Describe the CMS app to publish on HEAV3NS-PRESS — e.g. editorial journal, docs portal, or brand CMS...",
    icon: Hammer,
  },
  {
    id: "plan",
    label: "Plan",
    hint: "Designs CMS pages and HEAV3NS-MICRO overlays without touching core",
    placeholder:
      "Describe the CMS pages to plan — GALXAI will outline routes, React + TypeScript state, and HEAV3NS-MICRO overlays...",
    icon: Map,
  },
  {
    id: "ask",
    label: "Ask",
    hint: "Answers questions without modifying any files",
    placeholder:
      "Ask about HEAV3NS-PRESS publishing, HEAV3NS-MICRO customizations, or federated routing...",
    icon: MessageCircle,
  },
];

const CATEGORIES: ("All" | InspirationCategory)[] = [
  "All",
  "Editorial",
  "Docs",
  "Brand",
  "Knowledge",
];

export function HomeView({
  apps,
  shards,
  pools,
  cacheStats,
  onCreateApp,
  onOpenApp,
  onDuplicateApp,
  onDeleteApp,
  onNavigate,
}: HomeViewProps) {
  const [prompt, setPrompt] = useState("");
  const [model, setModel] = useState("claude-3-7-sonnet");
  const [poolId, setPoolId] = useState<string>("");
  const [mode, setMode] = useState<ChatMode>("build");
  const [attachments, setAttachments] = useState<PromptAttachment[]>([]);
  const [category, setCategory] = useState<"All" | InspirationCategory>("All");
  const [showAllApps, setShowAllApps] = useState(false);
  const [appQuery, setAppQuery] = useState("");

  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const activeModeMeta = MODES.find((m) => m.id === mode) ?? MODES[0];
  const healthyShards = shards.filter((s) => s.healthy).length;

  const handleSubmit = () => {
    if (!prompt.trim()) return;
    onCreateApp({
      prompt: prompt.trim(),
      model,
      poolId: poolId || null,
      capabilities: ["Reasoning", "ToolsAndCode", "Streaming"],
      mode,
      attachments: attachments.length > 0 ? attachments : undefined,
    });
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
      e.preventDefault();
      handleSubmit();
    }
  };

  const applyInspiration = (item: InspirationPrompt, autoBuild = false) => {
    if (autoBuild) {
      onCreateApp({
        prompt: item.prompt,
        model: item.model,
        poolId: item.poolId ?? null,
        capabilities: item.capabilities,
        mode: "build",
      });
      return;
    }
    setPrompt(item.prompt);
    setModel(item.model);
    setPoolId(item.poolId ?? "");
    setMode("build");
    window.setTimeout(() => textareaRef.current?.focus(), 10);
  };

  const filteredTemplates = useMemo(() => {
    if (category === "All") return INSPIRATION_PROMPTS;
    return INSPIRATION_PROMPTS.filter((p) => p.category === category);
  }, [category]);

  const filteredApps = useMemo(() => {
    const q = appQuery.trim().toLowerCase();
    const list = q
      ? apps.filter(
          (a) =>
            a.name.toLowerCase().includes(q) ||
            a.model.toLowerCase().includes(q),
        )
      : apps;
    return showAllApps || q ? list : list.slice(0, 4);
  }, [apps, appQuery, showAllApps]);

  const hitRate =
    cacheStats && cacheStats.cache.hits + cacheStats.cache.misses > 0
      ? Math.round(
          (cacheStats.cache.hits /
            (cacheStats.cache.hits + cacheStats.cache.misses)) *
            100,
        )
      : 0;

  return (
    <div className="flex h-full flex-col items-center justify-start px-4 sm:px-6 py-8 md:py-12 overflow-y-auto">
      <div className="w-full max-w-2xl flex flex-col gap-6">
        {/* Calm Heading */}
        <div className="text-center space-y-1.5">
          <h1 className="text-2xl sm:text-3xl font-semibold tracking-tight text-foreground">
            What do you want to build?
          </h1>
          <p className="text-sm text-muted-foreground max-w-xl mx-auto">
            Describe your CMS app. GALXAI locks the{" "}
            <strong className="font-medium text-foreground">HEAV3NS-PRESS</strong>{" "}
            core runtime, publishes page edits via{" "}
            <strong className="font-medium text-foreground">HEAV3NS-MICRO</strong>,
            and renders your client in modern React &amp; TypeScript.
          </p>
        </div>

        {/* Fabric Readiness Warning if no healthy shards */}
        {shards.length > 0 && healthyShards === 0 && (
          <div className="flex items-center justify-between gap-3 rounded-xl border border-amber-500/30 bg-amber-500/10 px-4 py-2.5 text-xs text-amber-800 dark:text-amber-300">
            <div className="flex items-center gap-2">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>
                All configured shards are currently unhealthy. Register or
                restore a shard to run live inference.
              </span>
            </div>
            <button
              type="button"
              onClick={() => onNavigate("shards")}
              className="shrink-0 font-medium underline underline-offset-2 hover:opacity-80 cursor-pointer"
            >
              Manage Shards
            </button>
          </div>
        )}

        {/* Centered App Builder Composer */}
        <div className="rounded-2xl border border-border bg-card shadow-sm transition-shadow focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/20">
          {attachments.length > 0 && (
            <div className="flex flex-wrap gap-1.5 px-4 pt-3">
              {attachments.map((att) => (
                <span
                  key={att.id}
                  className="inline-flex items-center gap-1 rounded-lg border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                >
                  {att.dataUrl ? (
                    <img
                      src={att.dataUrl}
                      alt={att.name}
                      className="h-4 w-4 rounded object-cover shrink-0"
                    />
                  ) : (
                    <Paperclip className="h-3 w-3 text-muted-foreground" />
                  )}
                  <span className="truncate max-w-36">{att.name}</span>
                  <button
                    type="button"
                    onClick={() =>
                      setAttachments((prev) =>
                        prev.filter((a) => a.id !== att.id),
                      )
                    }
                    aria-label={`Remove ${att.name}`}
                    className="text-muted-foreground hover:text-foreground cursor-pointer"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </span>
              ))}
            </div>
          )}

          <textarea
            ref={textareaRef}
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder={activeModeMeta.placeholder}
            aria-label="App prompt"
            rows={4}
            className="w-full resize-none bg-transparent px-4 pt-4 pb-2 text-sm text-foreground placeholder:text-muted-foreground/70 focus:outline-none"
          />

          {/* Bottom Toolbar */}
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/70 px-3 py-2.5 bg-background-lighter/60 rounded-b-2xl">
            <div className="flex flex-wrap items-center gap-1.5 sm:gap-2">
              {/* Mode Switcher: Build / Plan / Ask */}
              <div
                role="group"
                aria-label="Prompt mode"
                className="flex items-center rounded-lg border border-border bg-background p-0.5"
              >
                {MODES.map((m) => {
                  const Icon = m.icon;
                  const active = mode === m.id;
                  return (
                    <button
                      key={m.id}
                      type="button"
                      onClick={() => setMode(m.id)}
                      title={m.hint}
                      aria-pressed={active}
                      className={cn(
                        "flex items-center gap-1 rounded-md px-2 py-1 text-xs font-medium transition-colors cursor-pointer",
                        active
                          ? "bg-primary/12 text-primary"
                          : "text-muted-foreground hover:text-foreground",
                      )}
                    >
                      <Icon className="h-3 w-3" />
                      <span>{m.label}</span>
                    </button>
                  );
                })}
              </div>

              {/* Model Selector */}
              <div className="flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1 text-xs">
                <Cpu className="h-3.5 w-3.5 text-muted-foreground" />
                <select
                  aria-label="Model"
                  value={model}
                  onChange={(e) => setModel(e.target.value)}
                  className="bg-transparent font-medium text-foreground focus:outline-none cursor-pointer"
                >
                  {MODELS.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </div>

              {/* Pool Selector */}
              <div className="hidden sm:flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1 text-xs">
                <ShieldCheck className="h-3.5 w-3.5 text-muted-foreground" />
                <select
                  aria-label="Workload Pool"
                  value={poolId}
                  onChange={(e) => setPoolId(e.target.value)}
                  className="bg-transparent text-foreground focus:outline-none cursor-pointer"
                >
                  <option value="">Auto-route</option>
                  {pools.map((p) => (
                    <option key={p.pool_id} value={p.pool_id}>
                      {p.name}
                    </option>
                  ))}
                </select>
              </div>

              {/* Attach Context */}
              <input
                ref={fileInputRef}
                type="file"
                multiple
                className="hidden"
                onChange={async (e) => {
                  const files = Array.from(e.target.files ?? []);
                  e.target.value = "";
                  if (files.length === 0) return;
                  const next = await readPromptAttachments(files);
                  setAttachments((prev) => [...prev, ...next]);
                }}
              />
              <button
                type="button"
                onClick={() => fileInputRef.current?.click()}
                title="Attach file or image context"
                aria-label="Attach context"
                className="flex items-center justify-center rounded-lg border border-border bg-background p-1.5 text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
              >
                <Paperclip className="h-3.5 w-3.5" />
              </button>
            </div>

            <div className="flex items-center gap-2">
              <span className="hidden sm:inline text-[11px] text-muted-foreground">
                ⌘ Enter
              </span>
              <button
                type="button"
                onClick={handleSubmit}
                disabled={!prompt.trim()}
                aria-label="Submit prompt"
                title={activeModeMeta.hint}
                className={cn(
                  "flex h-8 w-8 items-center justify-center rounded-lg transition-all",
                  prompt.trim()
                    ? "bg-primary text-primary-foreground hover:opacity-90 shadow-xs cursor-pointer"
                    : "bg-muted text-muted-foreground cursor-not-allowed",
                )}
              >
                <ArrowUp className="h-4 w-4" />
              </button>
            </div>
          </div>
        </div>

        <p className="text-center text-[11px] text-muted-foreground -mt-3">
          {activeModeMeta.hint}
        </p>

        {/* Starter App Ideas with Category Pills */}
        <div className="space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2 px-1">
            <div className="flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
              <Sparkles className="h-3.5 w-3.5" />
              <span>Start from an example app</span>
            </div>
            <div
              role="group"
              aria-label="Filter starter templates"
              className="flex items-center gap-1"
            >
              {CATEGORIES.map((cat) => (
                <button
                  key={cat}
                  type="button"
                  onClick={() => setCategory(cat)}
                  aria-pressed={category === cat}
                  className={cn(
                    "rounded-full px-2.5 py-0.5 text-[11px] font-medium transition-colors cursor-pointer",
                    category === cat
                      ? "bg-primary/12 text-primary"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  {cat}
                </button>
              ))}
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
            {filteredTemplates.map((item) => (
              <div
                key={item.id}
                className="group flex flex-col justify-between gap-2 rounded-xl border border-border bg-card/70 p-3.5 hover:bg-card hover:border-primary/35 transition-colors"
              >
                <div className="flex items-start justify-between gap-2">
                  <button
                    type="button"
                    onClick={() => applyInspiration(item, false)}
                    className="text-left flex-1 min-w-0 cursor-pointer focus-visible:outline-none"
                  >
                    <div className="text-xs font-medium text-foreground group-hover:text-primary transition-colors truncate">
                      {item.label}
                    </div>
                    <p className="mt-0.5 text-[11px] text-muted-foreground line-clamp-1">
                      {item.summary}
                    </p>
                  </button>
                </div>
                <div className="flex items-center justify-between gap-2 pt-0.5">
                  <span className="font-mono text-[10px] text-muted-foreground">
                    {item.model}
                  </span>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => applyInspiration(item, false)}
                      className="rounded-md px-2 py-0.5 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground transition-colors cursor-pointer"
                    >
                      Edit prompt
                    </button>
                    <button
                      type="button"
                      onClick={() => applyInspiration(item, true)}
                      className="rounded-md bg-primary/10 px-2 py-0.5 text-[11px] font-medium text-primary hover:bg-primary/20 transition-colors cursor-pointer"
                    >
                      Build
                    </button>
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>

        {/* Project Gallery (Recent Apps) */}
        {apps.length > 0 && (
          <div className="space-y-2.5 pt-1">
            <div className="flex flex-wrap items-center justify-between gap-2 px-1">
              <span className="text-xs font-medium text-muted-foreground">
                Your Apps ({apps.length})
              </span>
              <div className="flex items-center gap-2">
                {apps.length > 4 && (
                  <div className="relative">
                    <Search className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground" />
                    <input
                      value={appQuery}
                      onChange={(e) => setAppQuery(e.target.value)}
                      placeholder="Filter apps…"
                      aria-label="Filter your apps"
                      className="w-36 rounded-lg border border-border bg-card pl-6 pr-2 py-1 text-[11px] text-foreground placeholder:text-muted-foreground/70 focus:outline-none focus:border-ring"
                    />
                  </div>
                )}
                {apps.length > 4 && !appQuery && (
                  <button
                    type="button"
                    onClick={() => setShowAllApps((v) => !v)}
                    className="text-[11px] font-medium text-primary hover:underline cursor-pointer"
                  >
                    {showAllApps ? "Show less" : `View all (${apps.length})`}
                  </button>
                )}
              </div>
            </div>

            {filteredApps.length === 0 ? (
              <p className="px-1 py-3 text-xs text-muted-foreground">
                No apps match “{appQuery}”.
              </p>
            ) : (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                {filteredApps.map((app) => (
                  <div
                    key={app.id}
                    className="group relative flex items-start gap-3 rounded-xl border border-border bg-card p-3 hover:border-primary/35 transition-colors"
                  >
                    <button
                      type="button"
                      onClick={() => onOpenApp(app.id)}
                      className="flex flex-1 min-w-0 items-start gap-3 text-left focus-visible:outline-none cursor-pointer"
                    >
                      <div className="relative flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
                        <AppWindow className="h-4 w-4" />
                        <span
                          className={cn(
                            "absolute -right-0.5 -top-0.5 h-2 w-2 rounded-full ring-2 ring-card",
                            app.status === "Succeeded" && "bg-emerald-500",
                            (app.status === "Streaming" ||
                              app.status === "Queued") &&
                              "bg-primary animate-pulse",
                            app.status === "Failed" && "bg-destructive",
                          )}
                        />
                      </div>
                      <div className="min-w-0 flex-1 pr-11">
                        <div className="flex items-center gap-1.5">
                          <span className="truncate text-xs font-medium text-foreground">
                            {app.name}
                          </span>
                          {app.published?.isPublished && (
                            <span
                              title="Published"
                              className="inline-flex items-center gap-0.5 rounded bg-emerald-500/12 px-1.5 py-0.2 text-[10px] font-medium text-emerald-700 dark:text-emerald-300 shrink-0"
                            >
                              <Globe className="h-2.5 w-2.5" />
                              Live
                            </span>
                          )}
                        </div>
                        <div className="mt-0.5 text-[11px] text-muted-foreground truncate">
                          {app.published?.isPublished && app.published.domain
                            ? `${app.published.domain} · `
                            : ""}
                          v{app.versions.length || 1} · {app.model} ·{" "}
                          {formatRelativeTime(app.updated_at)}
                        </div>
                      </div>
                    </button>
                    <div className="absolute right-2 top-2 flex items-center gap-0.5 opacity-100 sm:opacity-0 sm:group-hover:opacity-100 sm:focus-within:opacity-100 transition-opacity">
                      {app.published?.isPublished && app.published.slug && (
                        <a
                          href={resolveBackendPath(
                            `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/preview`,
                          )}
                          target="_blank"
                          rel="noreferrer"
                          title={`Open live preview for ${app.name}`}
                          aria-label={`Open live preview for ${app.name}`}
                          className="rounded p-1 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-500/15 transition-colors"
                        >
                          <ExternalLink className="h-3.5 w-3.5" />
                        </a>
                      )}
                      <button
                        type="button"
                        onClick={() => onDuplicateApp(app.id)}
                        title={`Duplicate ${app.name}`}
                        aria-label={`Duplicate ${app.name}`}
                        className="rounded p-1 text-muted-foreground hover:bg-muted hover:text-foreground transition-colors cursor-pointer"
                      >
                        <Copy className="h-3.5 w-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => onDeleteApp(app.id)}
                        title={`Delete ${app.name}`}
                        aria-label={`Delete ${app.name}`}
                        className="rounded p-1 text-muted-foreground hover:bg-destructive/10 hover:text-destructive transition-colors cursor-pointer"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {/* Quiet Interactive Fabric Status Strip */}
        <div className="flex flex-wrap items-center justify-center gap-x-4 gap-y-1 text-xs text-muted-foreground pt-1">
          <button
            type="button"
            onClick={() => onNavigate("shards")}
            className="hover:text-foreground transition-colors cursor-pointer"
          >
            <strong className="font-medium text-foreground">
              {healthyShards}/{shards.length}
            </strong>{" "}
            shards healthy
          </button>
          <span aria-hidden="true">·</span>
          <button
            type="button"
            onClick={() => onNavigate("shards")}
            className="hover:text-foreground transition-colors cursor-pointer"
          >
            <strong className="font-medium text-foreground">{pools.length}</strong>{" "}
            pools
          </button>
          <span aria-hidden="true">·</span>
          <button
            type="button"
            onClick={() => onNavigate("ledger")}
            className="hover:text-foreground transition-colors cursor-pointer"
          >
            JoyRide cache{" "}
            <strong className="font-medium text-foreground">{hitRate}%</strong>
          </button>
        </div>
      </div>
    </div>
  );
}
