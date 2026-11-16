// [LAYER: UI]
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import {
  AlertCircle,
  ArrowUp,
  BookOpen,
  Check,
  CheckCircle2,
  Copy,
  Cpu,
  Hammer,
  History,
  LayoutTemplate,
  Map,
  MessageCircle,
  Mic,
  MousePointerClick,
  Palette,
  Paperclip,
  RotateCcw,
  ShieldCheck,
  X,
} from "lucide-react";
import { MarkdownText } from "@/components/MarkdownText";
import { useToast } from "@/components/ui/Toast";
import { MODELS } from "@/data/models";
import {
  extractMicroPagesFromFiles,
  extractMicroThemeFromFiles,
} from "@/lib/micro-cms-sync";
import { cn, readPromptAttachments } from "@/lib/utils";
import type {
  BuilderApp,
  ChatMode,
  PromptAttachment,
  SelectedElementTarget,
  WorkloadPool,
} from "@/types/galxai";

interface BuilderChatPaneProps {
  app: BuilderApp;
  pools: WorkloadPool[];
  selectedTarget?: SelectedElementTarget | null;
  onClearTarget?: () => void;
  onOpenKnowledge?: () => void;
  onOpenCmsTab?: (section?: "pages" | "design") => void;
  onUpdateRouting?: (appId: string, model: string, poolId: string | null) => void;
  onIterate: (
    appId: string,
    prompt: string,
    mode: ChatMode,
    options?: {
      targetElement?: SelectedElementTarget | null;
      attachments?: PromptAttachment[];
      model?: string;
      poolId?: string | null;
    },
  ) => void;
  onSelectVersion: (appId: string, version: number) => void;
  onOpenFileInCode: (path: string) => void;
}

const MODES: { id: ChatMode; label: string; icon: typeof Hammer }[] = [
  { id: "build", label: "Build", icon: Hammer },
  { id: "plan", label: "Plan", icon: Map },
  { id: "ask", label: "Ask", icon: MessageCircle },
];

export function BuilderChatPane({
  app,
  pools,
  selectedTarget,
  onClearTarget,
  onOpenKnowledge,
  onOpenCmsTab,
  onUpdateRouting,
  onIterate,
  onSelectVersion,
  onOpenFileInCode,
}: BuilderChatPaneProps) {
  const { toast } = useToast();
  const [followUp, setFollowUp] = useState("");
  const [mode, setMode] = useState<ChatMode>("build");
  const [attachments, setAttachments] = useState<PromptAttachment[]>([]);
  const [isListening, setIsListening] = useState(false);
  const [copiedMsgId, setCopiedMsgId] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const chatEndRef = useRef<HTMLDivElement>(null);

  const lastMsg = app.messages[app.messages.length - 1];
  const cmsPages = useMemo(() => extractMicroPagesFromFiles(app.files), [app.files]);
  const cmsTheme = useMemo(() => extractMicroThemeFromFiles(app.files), [app.files]);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [app.messages.length, lastMsg?.content, lastMsg?.status]);

  const followUpChips = useMemo(() => {
    const chips: string[] = [];
    if (cmsTheme.surface !== "dark") chips.push("Switch to dark mode");
    else chips.push("Switch to warm paper");
    chips.push(
      "Add a Pricing page",
      cmsTheme.layout === "docs" ? "Switch to editorial layout" : "Switch to docs layout",
      "Add a FAQ section",
    );
    return chips.slice(0, 4);
  }, [cmsTheme.surface, cmsTheme.layout]);

  const handleFollowUpSubmit = () => {
    if (!followUp.trim() || app.status === "Streaming") return;
    onIterate(app.id, followUp.trim(), mode, {
      targetElement: selectedTarget,
      attachments: attachments.length > 0 ? attachments : undefined,
      model: app.model,
      poolId: app.pool_id,
    });
    setFollowUp("");
    setAttachments([]);
    onClearTarget?.();
  };

  const handleCopyMessage = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedMsgId(id);
      window.setTimeout(() => setCopiedMsgId(null), 1500);
    } catch {
      // ignore clipboard errors
    }
  };

  const handleVoiceDictation = () => {
    const win = window as unknown as {
      SpeechRecognition?: new () => {
        lang: string;
        interimResults: boolean;
        onresult: (ev: {
          results: ArrayLike<ArrayLike<{ transcript: string }>>;
        }) => void;
        onerror: () => void;
        onend: () => void;
        start: () => void;
      };
      webkitSpeechRecognition?: new () => {
        lang: string;
        interimResults: boolean;
        onresult: (ev: {
          results: ArrayLike<ArrayLike<{ transcript: string }>>;
        }) => void;
        onerror: () => void;
        onend: () => void;
        start: () => void;
      };
    };
    const Rec = win.SpeechRecognition || win.webkitSpeechRecognition;
    if (!Rec) {
      toast({
        title: "Voice dictation unavailable",
        description: "Your browser does not support the Web Speech API.",
        tone: "info",
      });
      return;
    }
    const recognition = new Rec();
    recognition.lang = "en-US";
    recognition.interimResults = false;
    setIsListening(true);
    recognition.onresult = (ev) => {
      const transcript = ev.results?.[0]?.[0]?.transcript ?? "";
      if (transcript) {
        setFollowUp((prev) => (prev ? `${prev} ${transcript}` : transcript));
      }
    };
    recognition.onerror = () => setIsListening(false);
    recognition.onend = () => setIsListening(false);
    recognition.start();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
      e.preventDefault();
      handleFollowUpSubmit();
    }
  };

  return (
    <div className="flex flex-col min-w-0 h-full bg-background">
      <div className="flex-1 overflow-y-auto px-4 py-5 space-y-5">
        {app.messages.length === 0 && (
          <div className="rounded-2xl border border-border bg-card p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0">
                <div className="text-xs font-semibold text-foreground truncate">
                  {app.name}
                </div>
                <div className="text-[11px] text-muted-foreground">
                  {cmsPages.length} page{cmsPages.length === 1 ? "" : "s"} ·{" "}
                  {cmsTheme.layout ?? "showcase"} layout · {cmsTheme.surface} ·{" "}
                  {cmsTheme.font}
                </div>
              </div>
              <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
                HEAV3NS-PRESS
              </span>
            </div>
            {cmsPages.length > 0 && (
              <div className="flex flex-wrap gap-1">
                {cmsPages.slice(0, 6).map((p, i) => (
                  <span
                    key={`${p.slug}-${i}`}
                    className="rounded-md border border-border bg-background px-2 py-0.5 font-mono text-[10px] text-muted-foreground"
                  >
                    /{p.slug}
                  </span>
                ))}
              </div>
            )}
            {onOpenCmsTab && (
              <div className="flex flex-wrap items-center gap-2 pt-0.5">
                <button
                  type="button"
                  onClick={() => onOpenCmsTab("pages")}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs font-medium text-foreground hover:border-primary/40 transition-colors cursor-pointer"
                >
                  <LayoutTemplate className="h-3.5 w-3.5 text-primary" />
                  <span>Open CMS Pages</span>
                </button>
                <button
                  type="button"
                  onClick={() => onOpenCmsTab("design")}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-primary/30 bg-primary/10 px-2.5 py-1.5 text-xs font-medium text-primary hover:bg-primary/15 transition-colors cursor-pointer"
                >
                  <Palette className="h-3.5 w-3.5" />
                  <span>Customize Design</span>
                </button>
              </div>
            )}
            <p className="text-[11px] text-muted-foreground leading-relaxed">
              Ask GALXAI below to add pages, rewrite editorial copy, switch presets,
              or target any element visually while keeping{" "}
              <code>press.runtime.json</code> immutable.
            </p>
          </div>
        )}
        {app.messages.map((msg, idx) => {
          if (msg.role === "user") {
            return (
              <div key={msg.id} className="group flex justify-end">
                <div className="max-w-[88%] rounded-2xl rounded-tr-sm bg-primary/10 border border-primary/20 px-4 py-2.5 text-sm text-foreground space-y-1.5">
                  <div className="flex items-center justify-between gap-3 text-[10px] font-medium uppercase tracking-wider text-primary/80">
                    <div className="flex items-center gap-2">
                      <span>{msg.mode}</span>
                      {msg.targetElement && (
                        <span className="rounded bg-primary/15 px-1.5 py-0.5 font-mono normal-case text-primary">
                          &lt;{msg.targetElement.tag}&gt;
                        </span>
                      )}
                    </div>
                    <button
                      type="button"
                      onClick={() => handleCopyMessage(msg.id, msg.content)}
                      title="Copy prompt"
                      aria-label="Copy prompt"
                      className="opacity-0 group-hover:opacity-100 focus:opacity-100 text-muted-foreground hover:text-foreground transition-opacity cursor-pointer"
                    >
                      {copiedMsgId === msg.id ? (
                        <Check className="h-3 w-3 text-emerald-500" />
                      ) : (
                        <Copy className="h-3 w-3" />
                      )}
                    </button>
                  </div>
                  <div className="whitespace-pre-wrap">{msg.content}</div>
                  {msg.attachments && msg.attachments.length > 0 && (
                    <div className="flex flex-wrap gap-1 pt-0.5">
                      {msg.attachments.map((att) => (
                        <span
                          key={att.id}
                          className="inline-flex items-center gap-1 rounded-md bg-background/80 px-2 py-0.5 font-mono text-[10px] text-muted-foreground"
                        >
                          {att.kind === "image" && att.dataUrl && (
                            <img
                              src={att.dataUrl}
                              alt={att.name}
                              className="h-3.5 w-3.5 rounded-xs object-cover shrink-0"
                            />
                          )}
                          <span>{att.name}</span>
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            );
          }

          const prevUserMsg =
            idx > 0 && app.messages[idx - 1]?.role === "user"
              ? app.messages[idx - 1]
              : null;
          const evNames = new Set((msg.events ?? []).map((e) => e.event));
          const stageIndex =
            evNames.has("run.completed") || evNames.has("run.settled")
              ? 3
              : evNames.has("token.delta")
              ? 2
              : evNames.has("shard.selected")
                ? 1
                : 0;

          return (
            <div key={msg.id} className="group space-y-3">
              {/* Dyad-style File Action Cards */}
              {msg.fileActions && msg.fileActions.length > 0 && (
                <div className="space-y-1.5">
                  {msg.fileActions.map((fa, i) => (
                    <button
                      key={`${fa.path}-${i}`}
                      type="button"
                      onClick={() => onOpenFileInCode(fa.path)}
                      className="flex w-full items-center justify-between gap-2 rounded-xl border border-border bg-card/80 px-3 py-2 text-left hover:border-primary/40 transition-colors cursor-pointer"
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-500" />
                        <span className="text-xs font-medium text-foreground capitalize">
                          {fa.action}
                        </span>
                        <code className="truncate font-mono text-xs text-primary">
                          {fa.path}
                        </code>
                      </div>
                      <span className="hidden sm:inline truncate max-w-[45%] text-[11px] text-muted-foreground">
                        {fa.summary}
                      </span>
                    </button>
                  ))}
                </div>
              )}

              {/* Assistant Content / Streaming / Error */}
              {msg.status === "Failed" ? (
                <div className="rounded-xl border border-destructive/30 bg-destructive/10 p-3.5 space-y-2">
                  <div className="flex items-center gap-2 text-xs font-medium text-destructive">
                    <AlertCircle className="h-4 w-4 shrink-0" />
                    <span>Execution failed</span>
                  </div>
                  <p className="text-xs text-foreground/90">
                    {msg.content || "The federated run could not complete."}
                  </p>
                  {prevUserMsg && (
                    <button
                      type="button"
                      disabled={app.status === "Streaming"}
                      onClick={() =>
                        onIterate(app.id, prevUserMsg.content, prevUserMsg.mode, {
                          targetElement: prevUserMsg.targetElement,
                          attachments: prevUserMsg.attachments,
                        })
                      }
                      className="inline-flex items-center gap-1.5 rounded-lg bg-card border border-border px-2.5 py-1 text-xs font-medium text-foreground hover:bg-muted transition-colors disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer"
                    >
                      <RotateCcw className="h-3 w-3" />
                      <span>Retry</span>
                    </button>
                  )}
                </div>
              ) : msg.content ? (
                <div className="relative">
                  <MarkdownText content={msg.content} />
                  <div className="mt-1.5 flex items-center gap-2 opacity-0 group-hover:opacity-100 focus-within:opacity-100 transition-opacity">
                    <button
                      type="button"
                      onClick={() => handleCopyMessage(msg.id, msg.content)}
                      className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground cursor-pointer"
                    >
                      {copiedMsgId === msg.id ? (
                        <Check className="h-3 w-3 text-emerald-500" />
                      ) : (
                        <Copy className="h-3 w-3" />
                      )}
                      <span>{copiedMsgId === msg.id ? "Copied" : "Copy"}</span>
                    </button>
                  </div>
                </div>
              ) : (
                <div className="rounded-xl border border-border bg-card/60 p-3.5 space-y-2.5">
                  <div className="flex items-center justify-between gap-2 text-xs font-medium text-foreground">
                    <div className="flex items-center gap-2">
                      <span className="h-2 w-2 rounded-full bg-primary animate-pulse" />
                      <span>Running via {app.model}…</span>
                    </div>
                    <span className="font-mono text-[10px] text-muted-foreground">
                      {stageIndex === 0
                        ? "Selecting shard"
                        : stageIndex === 1
                          ? "Streaming output"
                          : "Verifying manifest"}
                    </span>
                  </div>
                  <div className="grid grid-cols-3 gap-1.5">
                    {[
                      "Route shard",
                      "Generate",
                      "Verify R2",
                    ].map((step, i) => (
                      <div
                        key={step}
                        className={cn(
                          "rounded-md px-2 py-1 text-center text-[10px] font-medium transition-colors",
                          i <= stageIndex
                            ? "bg-primary/15 text-primary"
                            : "bg-muted/60 text-muted-foreground",
                        )}
                      >
                        {step}
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {/* Plan -> Build One-Click Handoff */}
              {msg.mode === "plan" &&
                msg.status === "Succeeded" &&
                prevUserMsg && (
                  <button
                    type="button"
                    disabled={app.status === "Streaming"}
                    onClick={() =>
                      onIterate(app.id, prevUserMsg.content, "build", {
                        targetElement: prevUserMsg.targetElement,
                        attachments: prevUserMsg.attachments,
                      })
                    }
                    className="inline-flex items-center gap-1.5 rounded-lg bg-primary px-3 py-1.5 text-xs font-medium text-primary-foreground hover:opacity-90 transition-opacity disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer"
                  >
                    <Hammer className="h-3.5 w-3.5" />
                    <span>Build this plan</span>
                  </button>
                )}

              {/* Version Checkpoint Pill */}
              {msg.version && (
                <div className="flex items-center justify-between rounded-lg border border-border/70 bg-background-lighter/60 px-3 py-1.5 text-[11px] text-muted-foreground">
                  <span className="flex items-center gap-1.5">
                    <History className="h-3 w-3" />
                    <span>
                      Checkpoint{" "}
                      <strong className="text-foreground">v{msg.version}</strong>
                      {msg.shard_id ? ` · ${msg.shard_id}` : ""}
                    </span>
                  </span>
                  {app.activeVersion !== msg.version && (
                    <button
                      type="button"
                      onClick={() => onSelectVersion(app.id, msg.version!)}
                      className="font-medium text-primary hover:underline cursor-pointer"
                    >
                      Preview v{msg.version}
                    </button>
                  )}
                </div>
              )}
            </div>
          );
        })}

        {/* Contextual Follow-up Chips */}
        {app.status === "Succeeded" && app.files.length > 0 && (
          <div className="pt-1 flex flex-wrap gap-1.5">
            {followUpChips.map((chip) => (
              <button
                key={chip}
                type="button"
                disabled={app.status !== "Succeeded"}
                onClick={() => onIterate(app.id, chip, "build")}
                className="rounded-full border border-border bg-card px-2.5 py-1 text-[11px] text-muted-foreground hover:border-primary/40 hover:text-foreground transition-colors disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer"
              >
                + {chip}
              </button>
            ))}
          </div>
        )}
        <div ref={chatEndRef} />
      </div>

      {/* Bottom Iterative Composer */}
      <div className="border-t border-border bg-background-lighter/50 p-3 space-y-2">
        {/* Selected Visual Edit Target / Attachments / Knowledge Chips */}
        {(selectedTarget || attachments.length > 0 || app.knowledge) && (
          <div className="flex flex-wrap items-center gap-1.5">
            {selectedTarget && (
              <span className="inline-flex items-center gap-1.5 rounded-lg border border-primary/30 bg-primary/10 px-2 py-1 text-[11px] font-medium text-primary">
                <MousePointerClick className="h-3 w-3" />
                <span className="font-mono">
                  &lt;{selectedTarget.tag}&gt;
                  {selectedTarget.text
                    ? ` "${selectedTarget.text.slice(0, 20)}"`
                    : ""}
                </span>
                {onClearTarget && (
                  <button
                    type="button"
                    onClick={onClearTarget}
                    aria-label="Clear selected element"
                    className="rounded hover:bg-primary/20 p-0.5 cursor-pointer"
                  >
                    <X className="h-3 w-3" />
                  </button>
                )}
              </span>
            )}
            {attachments.map((att) => (
              <span
                key={att.id}
                className="inline-flex items-center gap-1 rounded-lg border border-border bg-card px-2 py-1 text-[11px] text-foreground"
              >
                {att.kind === "image" && att.dataUrl ? (
                  <img
                    src={att.dataUrl}
                    alt={att.name}
                    className="h-4 w-4 rounded-xs object-cover shrink-0"
                  />
                ) : (
                  <Paperclip className="h-3 w-3 text-muted-foreground" />
                )}
                <span className="truncate max-w-28">{att.name}</span>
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
            {app.knowledge && onOpenKnowledge && (
              <button
                type="button"
                onClick={onOpenKnowledge}
                className="inline-flex items-center gap-1 rounded-lg border border-border bg-card px-2 py-1 text-[11px] text-muted-foreground hover:text-foreground cursor-pointer"
              >
                <BookOpen className="h-3 w-3 text-primary" />
                <span>Knowledge active</span>
              </button>
            )}
          </div>
        )}

        <div className="rounded-xl border border-border bg-card px-3 py-2 focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/15">
          <textarea
            value={followUp}
            onChange={(e) => setFollowUp(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder={
              selectedTarget
                ? `Describe changes to <${selectedTarget.tag}>…`
                : "Ask for changes, add dark mode, or refine a component…"
            }
            aria-label="Follow-up prompt"
            rows={2}
            className="w-full resize-none bg-transparent text-sm text-foreground placeholder:text-muted-foreground/70 focus:outline-none"
          />
          <div className="flex flex-wrap items-center justify-between gap-1.5 pt-1.5">
            <div className="flex flex-wrap items-center gap-1.5">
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
                      aria-pressed={active}
                      className={cn(
                        "flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium transition-colors cursor-pointer",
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

              {onUpdateRouting && (
                <div className="flex items-center gap-1 rounded-lg border border-border bg-background px-2 py-0.5 text-[11px] focus-within:ring-2 focus-within:ring-ring">
                  <Cpu className="h-3 w-3 text-muted-foreground shrink-0" aria-hidden="true" />
                  <select
                    aria-label="Active model"
                    value={app.model}
                    onChange={(e) =>
                      onUpdateRouting(app.id, e.target.value, app.pool_id)
                    }
                    className="bg-transparent font-medium text-foreground focus:outline-none cursor-pointer max-w-[115px] truncate"
                  >
                    {MODELS.map((m) => (
                      <option key={m.id} value={m.id}>
                        {m.label}
                      </option>
                    ))}
                  </select>
                </div>
              )}

              {onUpdateRouting && pools.length > 0 && (
                <div className="hidden sm:flex items-center gap-1 rounded-lg border border-border bg-background px-2 py-0.5 text-[11px] focus-within:ring-2 focus-within:ring-ring">
                  <ShieldCheck className="h-3 w-3 text-muted-foreground shrink-0" aria-hidden="true" />
                  <select
                    aria-label="Active workload pool"
                    value={app.pool_id ?? ""}
                    onChange={(e) =>
                      onUpdateRouting(
                        app.id,
                        app.model,
                        e.target.value || null,
                      )
                    }
                    className="bg-transparent text-foreground focus:outline-none cursor-pointer max-w-[100px] truncate"
                  >
                    <option value="">Auto-route</option>
                    {pools.map((p) => (
                      <option key={p.pool_id} value={p.pool_id}>
                        {p.name}
                      </option>
                    ))}
                  </select>
                </div>
              )}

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
                className="rounded-lg border border-border bg-background p-1.5 text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors cursor-pointer"
              >
                <Paperclip className="h-3.5 w-3.5" aria-hidden="true" />
              </button>
              <button
                type="button"
                onClick={handleVoiceDictation}
                title="Voice dictation"
                aria-label="Voice dictation"
                aria-pressed={isListening}
                className={cn(
                  "rounded-lg border border-border bg-background p-1.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors cursor-pointer",
                  isListening
                    ? "border-primary text-primary animate-pulse"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                <Mic className="h-3.5 w-3.5" aria-hidden="true" />
              </button>
            </div>
            <div className="flex items-center gap-1.5">
              <span className="hidden sm:inline text-[10px] text-muted-foreground">
                ⌘↵
              </span>
              <button
                type="button"
                onClick={handleFollowUpSubmit}
                disabled={!followUp.trim() || app.status === "Streaming"}
                aria-label="Send message"
                className={cn(
                  "flex h-7 w-7 items-center justify-center rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors",
                  followUp.trim() && app.status !== "Streaming"
                    ? "bg-primary text-primary-foreground hover:opacity-90 cursor-pointer"
                    : "bg-muted text-muted-foreground cursor-not-allowed",
                )}
              >
                <ArrowUp className="h-3.5 w-3.5" aria-hidden="true" />
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
