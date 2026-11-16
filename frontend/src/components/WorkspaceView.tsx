// [LAYER: UI]
import { useEffect, useMemo, useRef, useState } from "react";
import {
  ChevronLeft,
  ChevronRight,
  Code2,
  ExternalLink,
  Eye,
  GitBranch,
  LayoutTemplate,
  MessageSquare,
  MousePointerClick,
  RefreshCw,
  Sparkles,
  X,
} from "lucide-react";
import { EmptyState } from "@/components/ui/EmptyState";
import { useToast } from "@/components/ui/Toast";
import { BuilderChatPane } from "@/components/workspace/BuilderChatPane";
import {
  CmsStudioPane,
  type StudioSection,
} from "@/components/workspace/CmsStudioPane";
import { CodeEditorPane } from "@/components/workspace/CodeEditorPane";
import {
  PreviewConsole,
  type ConsoleEntry,
} from "@/components/workspace/PreviewConsole";
import {
  PreviewToolbar,
  type ViewportSize,
  type WorkbenchTab,
} from "@/components/workspace/PreviewToolbar";
import { ProjectKnowledgeDialog } from "@/components/workspace/ProjectKnowledgeDialog";
import { PublishDialog } from "@/components/workspace/PublishDialog";
import { TracePanel } from "@/components/workspace/TracePanel";
import { VersionHistoryDrawer } from "@/components/workspace/VersionHistoryDrawer";
import { WorkspaceHeader } from "@/components/workspace/WorkspaceHeader";
import { buildPreviewHtml } from "@/lib/app-builder";
import { ALL_CMS_LOCALE_CODES, normalizeCmsLocale } from "@/lib/cms-i18n";
import { buildAppUrl } from "@/lib/domain-utils";
import { extractMicroThemeFromFiles } from "@/lib/micro-cms-sync";
import { cn } from "@/lib/utils";
import type {
  BuilderApp,
  ChatMode,
  PromptAttachment,
  PublishedState,
  SelectedElementTarget,
  WorkloadPool,
} from "@/types/galxai";

interface WorkspaceViewProps {
  app: BuilderApp | null;
  apps: BuilderApp[];
  pools: WorkloadPool[];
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
  onUpdateRouting: (appId: string, model: string, poolId: string | null) => void;
  onSelectVersion: (appId: string, version: number) => void;
  onToggleBookmarkVersion: (appId: string, version: number) => void;
  onUpdateFile: (appId: string, path: string, content: string) => void;
  onUpdateKnowledge: (appId: string, knowledge: string) => void;
  onPublishApp: (appId: string, published: PublishedState) => Promise<PublishedState> | void;
  onUnpublishApp: (appId: string) => void;
  onRenameApp: (appId: string, name: string) => void;
  onDuplicateApp: (appId: string) => void;
  onDeleteApp: (appId: string) => void;
  onSelectApp: (appId: string) => void;
  onGoHome: () => void;
  microSyncStatus?: "idle" | "saving" | "saved" | "local";
}

type MobilePane = "chat" | WorkbenchTab;

export function WorkspaceView({
  app,
  apps,
  pools,
  onIterate,
  onUpdateRouting,
  onSelectVersion,
  onToggleBookmarkVersion,
  onUpdateFile,
  onUpdateKnowledge,
  onPublishApp,
  onUnpublishApp,
  onRenameApp,
  onDuplicateApp,
  onDeleteApp,
  onSelectApp,
  onGoHome,
  microSyncStatus = "idle",
}: WorkspaceViewProps) {
  const { toast } = useToast();
  const [splitPct, setSplitPct] = useState(44);
  const [isWorkbenchOpen, setIsWorkbenchOpen] = useState(true);
  const [isPreviewExpanded, setIsPreviewExpanded] = useState(false);
  const [activeTab, setActiveTab] = useState<WorkbenchTab>("preview");
  const [cmsSection, setCmsSection] = useState<StudioSection>("pages");
  const [mobilePane, setMobilePane] = useState<MobilePane>("chat");
  const [isDesktop, setIsDesktop] = useState(() =>
    typeof window === "undefined" || typeof window.matchMedia !== "function"
      ? true
      : window.matchMedia("(min-width: 768px)").matches,
  );
  const [viewport, setViewport] = useState<ViewportSize>("desktop");
  const [previewKey, setPreviewKey] = useState(0);
  const [selectedFilePath, setSelectedFilePath] = useState<string>("index.html");

  const openCmsTab = (sec: StudioSection = "pages") => {
    setCmsSection(sec);
    setActiveTab("cms");
    setMobilePane("cms");
    setIsWorkbenchOpen(true);
  };

  useEffect(() => {
    const onWorkspaceAction = (ev: Event) => {
      const action = (ev as CustomEvent<{ action?: string }>).detail?.action;
      if (action === "open-cms-pages") openCmsTab("pages");
      else if (action === "open-cms-design") openCmsTab("design");
      else if (action === "open-publish") setPublishOpen(true);
    };
    window.addEventListener("galxai:workspace-action", onWorkspaceAction);
    return () => window.removeEventListener("galxai:workspace-action", onWorkspaceAction);
  }, []);

  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(min-width: 768px)");
    const update = () => setIsDesktop(mq.matches);
    update();
    mq.addEventListener?.("change", update);
    return () => mq.removeEventListener?.("change", update);
  }, []);

  const [visualEditMode, setVisualEditMode] = useState(false);
  const [selectedTarget, setSelectedTarget] =
    useState<SelectedElementTarget | null>(null);
  const [previewLocale, setPreviewLocale] = useState<string>("en");
  const [historyOpen, setHistoryOpen] = useState(false);
  const [knowledgeOpen, setKnowledgeOpen] = useState(false);
  const [publishOpen, setPublishOpen] = useState(false);

  const [consoleEntries, setConsoleEntries] = useState<ConsoleEntry[]>([]);
  const [consoleOpen, setConsoleOpen] = useState(false);

  const containerRef = useRef<HTMLDivElement>(null);
  const isDraggingRef = useRef(false);

  const themeMeta = useMemo(
    () => (app ? extractMicroThemeFromFiles(app.files) : null),
    [app],
  );
  const availableLocales = useMemo(() => {
    if (!themeMeta) return ["en"];
    return themeMeta.enabledLocales?.length
      ? themeMeta.enabledLocales
      : [...ALL_CMS_LOCALE_CODES];
  }, [themeMeta]);

  // Debounce preview HTML so rapid code edits don't flicker the iframe
  const rawPreviewHtml = useMemo(
    () =>
      app
        ? buildPreviewHtml(app.files, app.id, visualEditMode, previewLocale)
        : "",
    [app, visualEditMode, previewLocale],
  );
  const [debouncedPreviewHtml, setDebouncedPreviewHtml] =
    useState(rawPreviewHtml);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedPreviewHtml(rawPreviewHtml);
    }, 220);
    return () => window.clearTimeout(timer);
  }, [rawPreviewHtml]);

  useEffect(() => {
    setVisualEditMode(false);
    setSelectedTarget(null);
    setIsPreviewExpanded(false);
    setSelectedFilePath("index.html");
    setPreviewLocale(
      app ? normalizeCmsLocale(extractMicroThemeFromFiles(app.files).defaultLocale) : "en",
    );
  }, [app?.id]);

  // Escape exits Visual Edit mode
  useEffect(() => {
    if (!visualEditMode) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setVisualEditMode(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [visualEditMode]);

  // Listen for iframe console/error bridge messages
  useEffect(() => {
    const onMessage = (ev: MessageEvent) => {
      const data = ev.data;
      if (
        !data ||
        typeof data !== "object" ||
        data.source !== "galxai-preview" ||
        (app && data.previewId && data.previewId !== app.id)
      ) {
        return;
      }
      if (data.type === "element-selected" && data.target) {
        setSelectedTarget(data.target as SelectedElementTarget);
        setVisualEditMode(false);
        setMobilePane("chat");
        return;
      }
      const level =
        data.level === "error" || data.level === "warn" ? data.level : "log";
      setConsoleEntries((prev) => [
        ...prev.slice(-99),
        {
          id: `c_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
          level,
          message: String(data.message ?? ""),
          timestamp: new Date().toLocaleTimeString([], {
            hour12: false,
            hour: "2-digit",
            minute: "2-digit",
            second: "2-digit",
          }),
        },
      ]);
      if (level === "error") {
        setConsoleOpen(true);
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [app]);

  useEffect(() => {
    setConsoleEntries([]);
  }, [app?.id, app?.activeVersion, previewKey]);

  useEffect(() => {
    const onMouseMove = (e: MouseEvent) => {
      if (!isDraggingRef.current || !containerRef.current) return;
      const rect = containerRef.current.getBoundingClientRect();
      const pct = ((e.clientX - rect.left) / rect.width) * 100;
      setSplitPct(Math.min(70, Math.max(28, pct)));
    };
    const onMouseUp = () => {
      isDraggingRef.current = false;
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
    };
    window.addEventListener("mousemove", onMouseMove);
    window.addEventListener("mouseup", onMouseUp);
    return () => {
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
    };
  }, []);

  if (!app) {
    return (
      <div className="flex h-full items-center justify-center p-6">
        <div className="w-full max-w-md space-y-4">
          <EmptyState
            icon={Sparkles}
            title="No app open in builder"
            description="Create a new app from a plain-language prompt or pick one of your recent apps below."
            action={
              <button
                type="button"
                onClick={onGoHome}
                className="rounded-lg bg-primary px-4 py-2 text-xs font-medium text-primary-foreground hover:opacity-90 transition-opacity cursor-pointer"
              >
                New App
              </button>
            }
          />
          {apps.length > 0 && (
            <div className="space-y-1.5">
              <div className="px-1 text-xs font-medium text-muted-foreground">
                Recent Apps
              </div>
              <div className="space-y-1">
                {apps.slice(0, 4).map((recent) => (
                  <button
                    key={recent.id}
                    type="button"
                    onClick={() => onSelectApp(recent.id)}
                    className="flex w-full items-center justify-between rounded-xl border border-border bg-card px-3.5 py-2.5 text-left text-xs hover:border-primary/40 transition-colors cursor-pointer"
                  >
                    <span className="font-medium text-foreground truncate">
                      {recent.name}
                    </span>
                    <span className="font-mono text-[11px] text-muted-foreground">
                      v{recent.versions.length || 1}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    );
  }

  const latestVersion =
    app.versions.length > 0
      ? app.versions[app.versions.length - 1].version
      : 1;
  const isViewingOldVersion =
    app.versions.length > 1 && app.activeVersion !== latestVersion;
  const canStepPrev = app.versions.some(
    (v) => v.version === app.activeVersion - 1,
  );
  const canStepNext = app.versions.some(
    (v) => v.version === app.activeVersion + 1,
  );

  const openInNewTab = () => {
    if (
      app.published?.isPublished &&
      app.published.slug &&
      typeof window !== "undefined" &&
      window.location.protocol.startsWith("http")
    ) {
      window.open(
        `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/preview`,
        "_blank",
        "noopener,noreferrer",
      );
      return;
    }
    const blob = new Blob([rawPreviewHtml], { type: "text/html" });
    const url = URL.createObjectURL(blob);
    window.open(url, "_blank", "noopener,noreferrer");
    window.setTimeout(() => URL.revokeObjectURL(url), 10000);
  };

  const downloadHtmlBundle = () => {
    const blob = new Blob([rawPreviewHtml], { type: "text/html" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${app.name.toLowerCase().replace(/[^a-z0-9]+/g, "-") || "app"}.html`;
    a.click();
    URL.revokeObjectURL(url);
    toast({
      title: "Exported app bundle",
      description: `${a.download} downloaded`,
      tone: "success",
    });
  };

  const latestAssistantMsg = [...app.messages]
    .reverse()
    .find((m) => m.role === "assistant");

  const renderWorkbenchBody = (currentTab: WorkbenchTab) => (
    <div className="flex-1 min-h-0 flex flex-col overflow-hidden">
      {currentTab === "preview" && (
        <>
          {/* Mobile Preview Controls (< md) */}
          {!isDesktop && (
            <div className="flex items-center justify-between gap-2 border-b border-border bg-background-lighter/80 px-3 py-1.5 shrink-0">
              <button
                type="button"
                onClick={() => setVisualEditMode((v) => !v)}
                aria-pressed={visualEditMode}
                className={cn(
                  "flex items-center gap-1 rounded-lg border px-2 py-1 text-[11px] font-medium transition-colors cursor-pointer",
                  visualEditMode
                    ? "border-primary bg-primary/12 text-primary"
                    : "border-border bg-background text-muted-foreground",
                )}
              >
                <MousePointerClick className="h-3.5 w-3.5" />
                <span>Select</span>
              </button>
              <div className="flex items-center gap-1.5">
                {app.versions.length > 0 && (
                  <div className="flex items-center rounded-lg border border-border bg-background">
                    <button
                      type="button"
                      disabled={!canStepPrev}
                      onClick={() => onSelectVersion(app.id, app.activeVersion - 1)}
                      aria-label="Previous version"
                      className="p-1 text-muted-foreground disabled:opacity-30 cursor-pointer disabled:cursor-not-allowed"
                    >
                      <ChevronLeft className="h-3.5 w-3.5" />
                    </button>
                    <span className="px-1 font-mono text-[11px] text-foreground">
                      v{app.activeVersion}
                    </span>
                    <button
                      type="button"
                      disabled={!canStepNext}
                      onClick={() => onSelectVersion(app.id, app.activeVersion + 1)}
                      aria-label="Next version"
                      className="p-1 text-muted-foreground disabled:opacity-30 cursor-pointer disabled:cursor-not-allowed"
                    >
                      <ChevronRight className="h-3.5 w-3.5" />
                    </button>
                  </div>
                )}
                <button
                  type="button"
                  onClick={() => setPreviewKey((k) => k + 1)}
                  aria-label="Refresh preview"
                  className="rounded-lg border border-border bg-background p-1 text-muted-foreground cursor-pointer"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={openInNewTab}
                  aria-label="Open preview in new tab"
                  className="rounded-lg border border-border bg-background p-1 text-muted-foreground cursor-pointer"
                >
                  <ExternalLink className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          )}

          <div className="relative flex-1 min-h-0 flex items-center justify-center bg-background-darker/50 p-3 overflow-auto">
            {app.files.length > 0 &&
              (app.status === "Streaming" || app.status === "Queued") && (
                <div className="pointer-events-none absolute bottom-4 right-4 z-10 flex items-center gap-2 rounded-full border border-border bg-card/95 px-3 py-1 text-[11px] font-medium text-foreground shadow-md backdrop-blur-xs">
                  <span className="h-2 w-2 rounded-full bg-primary animate-pulse" />
                  <span>Updating preview…</span>
                </div>
              )}
            {visualEditMode && app.files.length > 0 && (
              <div className="absolute bottom-4 left-1/2 -translate-x-1/2 z-10 flex items-center gap-2 whitespace-nowrap rounded-full border border-primary/40 bg-card/95 px-3 py-1 text-[11px] font-medium text-foreground shadow-md backdrop-blur-xs">
                <MousePointerClick className="h-3.5 w-3.5 text-primary shrink-0" />
                <span>Click any element in preview to target it</span>
                <button
                  type="button"
                  onClick={() => setVisualEditMode(false)}
                  aria-label="Exit visual edit mode"
                  className="ml-1 rounded-full p-0.5 text-muted-foreground hover:bg-muted hover:text-foreground cursor-pointer"
                >
                  <X className="h-3 w-3" />
                </button>
              </div>
            )}

            {selectedTarget && !visualEditMode && app.files.length > 0 && (
              <div className="absolute bottom-4 left-1/2 -translate-x-1/2 z-10 flex flex-wrap items-center gap-1.5 rounded-full border border-border bg-card/95 px-3 py-1 text-[11px] font-medium text-foreground shadow-md backdrop-blur-xs">
                <span className="font-mono text-primary">&lt;{selectedTarget.tag}&gt;</span>
                {(
                  [
                    { label: "Larger", prompt: "Make this element larger" },
                    { label: "Pill", prompt: "Make this element pill shaped" },
                    { label: "Highlight", prompt: "Highlight this element with an accent outline" },
                  ] as const
                ).map((act) => (
                  <button
                    key={act.label}
                    type="button"
                    disabled={app.status === "Streaming"}
                    onClick={() => {
                      onIterate(app.id, act.prompt, "build", {
                        targetElement: selectedTarget,
                      });
                      setSelectedTarget(null);
                    }}
                    className="rounded-full border border-border bg-background px-2 py-0.5 text-[10px] hover:border-primary/50 hover:text-primary disabled:opacity-40 cursor-pointer"
                  >
                    {act.label}
                  </button>
                ))}
                <button
                  type="button"
                  onClick={() => openCmsTab("pages")}
                  className="rounded-full border border-border bg-background px-2 py-0.5 text-[10px] hover:border-primary/50 hover:text-primary cursor-pointer"
                >
                  Edit in CMS
                </button>
                <button
                  type="button"
                  onClick={() => setSelectedTarget(null)}
                  aria-label="Dismiss canvas target"
                  className="ml-0.5 rounded-full p-0.5 text-muted-foreground hover:bg-muted hover:text-foreground cursor-pointer"
                >
                  <X className="h-3 w-3" />
                </button>
              </div>
            )}

            {app.files.length === 0 ? (
              app.status === "Streaming" || app.status === "Queued" ? (
                <div className="text-center space-y-2.5 max-w-xs">
                  <div className="mx-auto h-7 w-7 rounded-full border-2 border-primary border-t-transparent animate-spin" />
                  <p className="text-xs font-medium text-foreground">
                    Generating {app.name}…
                  </p>
                  <p className="text-[11px] text-muted-foreground">
                    Routing inference via {app.model}. Live preview will appear
                    as soon as files are ready.
                  </p>
                </div>
              ) : (
                <div className="text-center text-xs text-muted-foreground max-w-xs space-y-2">
                  <p>No previewable files yet.</p>
                  <p>
                    Switch to Build mode or click “Build this plan” in chat to
                    generate your app.
                  </p>
                </div>
              )
            ) : (
              <div
                className={cn(
                  "h-full bg-white rounded-xl border border-border shadow-sm overflow-hidden transition-[width] duration-200",
                  viewport === "desktop" && "w-full",
                  viewport === "tablet" && "w-[768px] max-w-full",
                  viewport === "mobile" && "w-[375px] max-w-full",
                )}
              >
                <iframe
                  key={`${app.id}-${app.activeVersion}-${previewLocale}-${previewKey}`}
                  title={`${app.name} Live Preview`}
                  srcDoc={debouncedPreviewHtml}
                  sandbox="allow-scripts allow-forms allow-modals"
                  className="h-full w-full border-0"
                />
              </div>
            )}
          </div>
          <PreviewConsole
            entries={consoleEntries}
            isOpen={consoleOpen}
            onToggle={() => setConsoleOpen((v) => !v)}
            onClear={() => setConsoleEntries([])}
            onFixWithAi={(errMsg) => {
              if (app.status === "Streaming") return;
              onIterate(
                app.id,
                `Fix this runtime error in the app: ${errMsg}`,
                "build",
              );
              setMobilePane("chat");
            }}
          />
        </>
      )}

      {currentTab === "cms" && (
        <CmsStudioPane
          files={app.files}
          isStreaming={app.status === "Streaming" || app.status === "Queued"}
          publishedSlug={app.published?.isPublished ? app.published.slug : undefined}
          syncStatus={microSyncStatus}
          activeSection={cmsSection}
          previewLocale={previewLocale}
          onSelectSection={setCmsSection}
          onPreviewLocaleChange={setPreviewLocale}
          onOpenPreview={() => {
            setActiveTab("preview");
            setMobilePane("preview");
          }}
          onUpdateFile={(path, content) => onUpdateFile(app.id, path, content)}
          onAskAgent={(promptText) => {
            onIterate(app.id, promptText, "build");
            setMobilePane("chat");
          }}
        />
      )}

      {currentTab === "code" && (
        <CodeEditorPane
          files={app.files}
          selectedFilePath={selectedFilePath}
          onSelectFile={setSelectedFilePath}
          onUpdateFile={(path, content) => onUpdateFile(app.id, path, content)}
        />
      )}

      {currentTab === "trace" && <TracePanel message={latestAssistantMsg} />}
    </div>
  );

  const renderChatPane = () => (
    <BuilderChatPane
      app={app}
      pools={pools}
      selectedTarget={selectedTarget}
      onClearTarget={() => setSelectedTarget(null)}
      onOpenKnowledge={() => setKnowledgeOpen(true)}
      onOpenCmsTab={openCmsTab}
      onUpdateRouting={onUpdateRouting}
      onIterate={onIterate}
      onSelectVersion={onSelectVersion}
      onOpenFileInCode={(path) => {
        setSelectedFilePath(path);
        setActiveTab("code");
        setMobilePane("code");
        setIsWorkbenchOpen(true);
      }}
    />
  );

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <WorkspaceHeader
        app={app}
        isWorkbenchOpen={isWorkbenchOpen}
        onToggleWorkbench={() => {
          setIsWorkbenchOpen((v) => !v);
          setIsPreviewExpanded(false);
        }}
        onGoHome={onGoHome}
        onOpenHistory={() => setHistoryOpen(true)}
        onOpenKnowledge={() => setKnowledgeOpen(true)}
        onOpenPublish={() => setPublishOpen(true)}
        onExportHtml={downloadHtmlBundle}
        onRenameApp={onRenameApp}
        onDuplicateApp={onDuplicateApp}
        onDeleteApp={onDeleteApp}
      />

      {/* Historical Version Banner */}
      {isViewingOldVersion && (
        <div className="flex items-center justify-between gap-2 border-b border-amber-500/25 bg-amber-500/10 px-4 py-1.5 text-xs text-amber-800 dark:text-amber-300">
          <span>
            Previewing historical checkpoint{" "}
            <strong className="font-mono">v{app.activeVersion}</strong> (latest
            is v{latestVersion}).
          </span>
          <button
            type="button"
            onClick={() => onSelectVersion(app.id, latestVersion)}
            className="font-medium underline underline-offset-2 hover:opacity-80 cursor-pointer"
          >
            Return to v{latestVersion}
          </button>
        </div>
      )}

      {/* Mobile Pane Switcher (< md) */}
      {!isDesktop && (
        <div
          role="tablist"
          aria-label="Mobile workspace panes"
          className="flex items-center gap-1 border-b border-border bg-background-lighter/60 px-3 py-1.5"
        >
          {(
            [
              { id: "chat", label: "Chat", icon: MessageSquare },
              { id: "preview", label: "Preview", icon: Eye },
              { id: "cms", label: "CMS", icon: LayoutTemplate },
              { id: "code", label: "Code", icon: Code2 },
              { id: "trace", label: "Trace", icon: GitBranch },
            ] as const
          ).map((tab) => {
            const Icon = tab.icon;
            const active = mobilePane === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => {
                  setMobilePane(tab.id);
                  if (tab.id !== "chat") setActiveTab(tab.id);
                }}
                className={cn(
                  "flex flex-1 items-center justify-center gap-1.5 rounded-lg py-1.5 text-xs font-medium transition-colors",
                  active
                    ? "bg-card text-foreground shadow-2xs border border-border"
                    : "text-muted-foreground",
                )}
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{tab.label}</span>
              </button>
            );
          })}
        </div>
      )}

      {/* Single-Tree Responsive Workbench (only one Chat + Workbench + iframe mounted) */}
      <div ref={containerRef} className="flex flex-1 min-h-0 overflow-hidden">
        {((isDesktop && !isPreviewExpanded) || (!isDesktop && mobilePane === "chat")) && (
          <div
            style={isDesktop ? { width: isWorkbenchOpen ? `${splitPct}%` : "100%" } : undefined}
            className={isDesktop ? "h-full min-w-0" : "flex flex-1 min-w-0 h-full flex-col"}
          >
            {renderChatPane()}
          </div>
        )}

        {isDesktop && isWorkbenchOpen && !isPreviewExpanded && (
          <div
            role="separator"
            tabIndex={0}
            aria-orientation="vertical"
            aria-label="Resize chat and preview panels"
            aria-valuenow={Math.round(splitPct)}
            aria-valuemin={28}
            aria-valuemax={70}
            onMouseDown={() => {
              isDraggingRef.current = true;
              document.body.style.cursor = "col-resize";
              document.body.style.userSelect = "none";
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowLeft") { e.preventDefault(); setSplitPct((p) => Math.max(28, p - 2)); }
              else if (e.key === "ArrowRight") { e.preventDefault(); setSplitPct((p) => Math.min(70, p + 2)); }
              else if (e.key === "Enter" || e.key === "Home") { e.preventDefault(); setSplitPct(44); }
            }}
            onDoubleClick={() => setSplitPct(44)}
            title="Drag or use Left/Right arrows to resize · Double-click to reset"
            className="w-1.5 shrink-0 cursor-col-resize bg-border/60 hover:bg-primary/50 focus-visible:bg-primary focus-visible:outline-none transition-colors"
          />
        )}

        {((isDesktop && isWorkbenchOpen) || (!isDesktop && mobilePane !== "chat")) && (
          <div
            style={isDesktop ? { width: isPreviewExpanded ? "100%" : `${100 - splitPct}%` } : undefined}
            className={cn("flex flex-col min-w-0 h-full bg-background-lighter/40", !isDesktop && "flex-1")}
          >
            {isDesktop && (
              <PreviewToolbar
                activeTab={activeTab}
                onSelectTab={(tab) => { setActiveTab(tab); setMobilePane(tab); }}
                visualEditMode={visualEditMode}
                onToggleVisualEdit={() => setVisualEditMode((v) => !v)}
                viewport={viewport}
                onSelectViewport={setViewport}
                versions={app.versions}
                activeVersion={app.activeVersion}
                canStepPrev={canStepPrev}
                canStepNext={canStepNext}
                onSelectVersion={(v) => onSelectVersion(app.id, v)}
                onRefreshPreview={() => setPreviewKey((k) => k + 1)}
                onOpenNewTab={openInNewTab}
                isPreviewExpanded={isPreviewExpanded}
                onToggleExpand={() => setIsPreviewExpanded((v) => !v)}
                previewLocale={previewLocale}
                availableLocales={availableLocales}
                onSelectPreviewLocale={setPreviewLocale}
              />
            )}

            {renderWorkbenchBody(isDesktop ? activeTab : mobilePane === "chat" ? activeTab : mobilePane)}
          </div>
        )}
      </div>

      <VersionHistoryDrawer
        open={historyOpen}
        onClose={() => setHistoryOpen(false)}
        app={app}
        onSelectVersion={(v) => {
          onSelectVersion(app.id, v);
          setHistoryOpen(false);
        }}
        onToggleBookmark={(v) => onToggleBookmarkVersion(app.id, v)}
      />

      <ProjectKnowledgeDialog
        open={knowledgeOpen}
        onClose={() => setKnowledgeOpen(false)}
        initialValue={app.knowledge ?? ""}
        onSave={(k) => {
          onUpdateKnowledge(app.id, k);
          toast({
            title: "Project knowledge saved",
            description: "Instructions will apply to future turns.",
            tone: "success",
          });
        }}
      />

      <PublishDialog
        open={publishOpen}
        onClose={() => setPublishOpen(false)}
        app={app}
        takenSlugs={apps
          .filter((other) => other.id !== app.id && other.published?.isPublished)
          .map((other) => other.published!.slug)}
        onPublish={async (pub) => {
          const synced = await onPublishApp(app.id, pub);
          const resolved = synced ?? pub;
          toast({
            title: "App published",
            description: `Live at ${resolved.publishedUrl || buildAppUrl(resolved.slug, resolved.customDomain)}`,
            tone: "success",
          });
        }}
        onUnpublish={() => {
          onUnpublishApp(app.id);
          toast({ title: "App unpublished", tone: "info" });
        }}
        onOpenSnapshot={openInNewTab}
      />
    </div>
  );
}
