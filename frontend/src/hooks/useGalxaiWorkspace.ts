// [LAYER: UI]
import { useCallback, useEffect, useMemo, useState } from "react";
import { useToast } from "@/components/ui/Toast";
import { deriveAppName, generateAppFromPrompt } from "@/lib/app-builder";
import { GalxaiClient } from "@/lib/galxai-client";
import type {
  AppSettings,
  BuilderApp,
  BuilderMessage,
  CacheStatsResponse,
  Capability,
  CasBlob,
  ChatMode,
  NavSection,
  PromptAttachment,
  PublishedState,
  SelectedElementTarget,
  ShardRecord,
  UsageAttribution,
  WorkloadPool,
} from "@/types/galxai";

const SETTINGS_KEY = "galxai_frontend_settings";
const APPS_KEY = "galxai_frontend_apps";
const ACTIVE_APP_KEY = "galxai_frontend_active_app";
const SIDEBAR_KEY = "galxai_frontend_sidebar_collapsed";

export const DEFAULT_SETTINGS: AppSettings = {
  apiBaseUrl: "",
  bearerToken: "tok_tenant_a_secret",
  tenantId: "tenant_A",
  connectionMode: "auto",
  theme: "light",
};

function loadInitialSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (raw) return { ...DEFAULT_SETTINGS, ...JSON.parse(raw) };
  } catch {
    // ignore storage errors
  }
  return DEFAULT_SETTINGS;
}

function loadInitialApps(): BuilderApp[] {
  try {
    const raw = localStorage.getItem(APPS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) {
        return (parsed as BuilderApp[]).map((app) => {
          if (app.status !== "Streaming" && app.status !== "Queued") return app;
          return {
            ...app,
            status: "Failed",
            messages: app.messages.map((m) =>
              m.status === "Streaming" || m.status === "Queued"
                ? {
                    ...m,
                    status: "Failed",
                    content:
                      m.content ||
                      "Run interrupted by page reload. Click Retry to run again.",
                  }
                : m,
            ),
          };
        });
      }
    }
  } catch {
    // ignore storage errors
  }
  return [];
}

function loadInitialActiveAppId(): string | null {
  try {
    return localStorage.getItem(ACTIVE_APP_KEY);
  } catch {
    return null;
  }
}

export function parseHashRoute(): { section: NavSection; appId: string | null } {
  const hash = window.location.hash.replace(/^#\/?/, "");
  if (!hash || hash === "home") return { section: "home", appId: null };
  if (hash === "shards") return { section: "shards", appId: null };
  if (hash === "ledger") return { section: "ledger", appId: null };
  if (hash === "settings") return { section: "settings", appId: null };
  if (hash.startsWith("workspace")) {
    const parts = hash.split("/");
    return { section: "workspace", appId: parts[1] || null };
  }
  return { section: "home", appId: null };
}

export function useGalxaiWorkspace() {
  const { toast } = useToast();
  const initialRoute = useMemo(() => parseHashRoute(), []);

  const [settings, setSettings] = useState<AppSettings>(loadInitialSettings);
  const [activeSection, setActiveSection] = useState<NavSection>(
    initialRoute.section,
  );
  const [sidebarCollapsed, setSidebarCollapsed] = useState<boolean>(() => {
    try {
      return localStorage.getItem(SIDEBAR_KEY) === "true";
    } catch {
      return false;
    }
  });
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const [commandOpen, setCommandOpen] = useState(false);
  const [pendingDeleteAppId, setPendingDeleteAppId] = useState<string | null>(
    null,
  );
  const [systemPrefersDark, setSystemPrefersDark] = useState<boolean>(() =>
    window.matchMedia("(prefers-color-scheme: dark)").matches,
  );

  const [connectionStatus, setConnectionStatus] = useState<"live" | "simulation">(
    "simulation",
  );

  const [shards, setShards] = useState<ShardRecord[]>([]);
  const [pools, setPools] = useState<WorkloadPool[]>([]);
  const [cacheStats, setCacheStats] = useState<CacheStatsResponse | null>(null);
  const [usages, setUsages] = useState<UsageAttribution[]>([]);
  const [casBlobs, setCasBlobs] = useState<CasBlob[]>([]);
  const [apps, setApps] = useState<BuilderApp[]>(loadInitialApps);
  const [activeAppId, setActiveAppId] = useState<string | null>(
    () => initialRoute.appId ?? loadInitialActiveAppId(),
  );

  const client = useMemo(() => new GalxaiClient(settings), [settings]);

  useEffect(() => {
    try {
      localStorage.setItem(APPS_KEY, JSON.stringify(apps));
    } catch {
      // ignore quota errors
    }
  }, [apps]);

  useEffect(() => {
    try {
      if (activeAppId) {
        localStorage.setItem(ACTIVE_APP_KEY, activeAppId);
      } else {
        localStorage.removeItem(ACTIVE_APP_KEY);
      }
    } catch {
      // ignore
    }
  }, [activeAppId]);

  useEffect(() => {
    try {
      localStorage.setItem(SIDEBAR_KEY, String(sidebarCollapsed));
    } catch {
      // ignore
    }
  }, [sidebarCollapsed]);

  useEffect(() => {
    const targetHash =
      activeSection === "workspace" && activeAppId
        ? `#workspace/${activeAppId}`
        : `#${activeSection}`;
    if (!window.location.hash) {
      window.history.replaceState(null, "", targetHash);
    } else if (window.location.hash !== targetHash) {
      window.history.pushState(null, "", targetHash);
    }
  }, [activeSection, activeAppId]);

  useEffect(() => {
    const onHashChange = () => {
      const next = parseHashRoute();
      setActiveSection(next.section);
      if (next.appId) setActiveAppId(next.appId);
    };
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCommandOpen((v) => !v);
      } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setSidebarCollapsed((c) => !c);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (e: MediaQueryListEvent) => setSystemPrefersDark(e.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  const resolvedTheme: "light" | "dark" =
    settings.theme === "dark" ||
    (settings.theme === "system" && systemPrefersDark)
      ? "dark"
      : "light";

  useEffect(() => {
    document.documentElement.classList.toggle("dark", resolvedTheme === "dark");
  }, [resolvedTheme]);

  const updateSettings = (next: AppSettings) => {
    setSettings(next);
    client.updateSettings(next);
    try {
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const refreshAll = useCallback(async () => {
    try {
      const [conn, nextShards, nextPools, nextCache, nextUsages] =
        await Promise.all([
          client.checkConnection(),
          client.listShards(),
          client.listPools(),
          client.getCacheStats(),
          client.listUsage(),
        ]);
      setConnectionStatus(conn.mode);
      setShards(nextShards);
      setPools(nextPools);
      setCacheStats(nextCache);
      setUsages(nextUsages);
      setCasBlobs(client.listLocalCasBlobs());
    } catch {
      // Background refresh can fail transiently while editing live API settings.
      setConnectionStatus("simulation");
    }
  }, [client]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  const runBuilderTurn = async (params: {
    appId: string;
    prompt: string;
    model: string;
    poolId: string | null;
    capabilities: Capability[];
    mode: ChatMode;
    existingFiles?: BuilderApp["files"];
    nextVersion: number;
    targetElement?: SelectedElementTarget | null;
    attachments?: PromptAttachment[];
    knowledge?: string;
  }) => {
    const userMsg: BuilderMessage = {
      id: `msg_u_${Date.now()}`,
      role: "user",
      mode: params.mode,
      content: params.prompt,
      targetElement: params.targetElement,
      attachments: params.attachments,
      created_at: new Date().toISOString(),
    };
    const assistantMsgId = `msg_a_${Date.now()}`;
    const assistantMsg: BuilderMessage = {
      id: assistantMsgId,
      role: "assistant",
      mode: params.mode,
      content: "",
      status: "Streaming",
      events: [],
      created_at: new Date().toISOString(),
    };

    setApps((prev) =>
      prev.map((a) =>
        a.id === params.appId
          ? {
              ...a,
              model: params.model,
              pool_id: params.poolId,
              status: "Streaming",
              messages: [...a.messages, userMsg, assistantMsg],
              updated_at: new Date().toISOString(),
            }
          : a,
      ),
    );

    const generated =
      params.mode === "build"
        ? generateAppFromPrompt(
            params.prompt,
            params.mode,
            params.existingFiles,
            params.targetElement,
            {
              knowledge: params.knowledge,
              attachments: params.attachments,
            },
          )
        : null;

    const attachmentContext =
      params.attachments && params.attachments.length > 0
        ? `\n\n[Attachments]\n${params.attachments
            .map((att) =>
              att.textPreview
                ? `- ${att.name} (${att.sizeLabel}):\n\`\`\`\n${att.textPreview}\n\`\`\``
                : att.dataUrl
                  ? `- ${att.name} (${att.mimeType ?? "image"}, ${att.sizeLabel}, base64=${att.dataUrl.slice(0, 64)}…)`
                  : `- ${att.name} (${att.kind}, ${att.sizeLabel})`,
            )
            .join("\n")}`
        : "";
    const targetContext = params.targetElement
      ? `\n\n[Target Element] <${params.targetElement.tag}> selector="${params.targetElement.selector}" text="${params.targetElement.text}"`
      : "";
    const imageParts = (params.attachments ?? [])
      .filter((att) => att.kind === "image" && Boolean(att.dataUrl))
      .map((att) => ({
        type: "image_url" as const,
        image_url: { url: att.dataUrl! },
      }));
    const runInput: Array<{
      role: "system" | "user";
      content: string;
      parts?: Array<
        { type: "text"; text: string } | { type: "image_url"; image_url: { url: string } }
      >;
    }> = [];
    if (params.knowledge?.trim()) {
      runInput.push({
        role: "system",
        content: `Project Knowledge Instructions:\n${params.knowledge.trim()}`,
      });
    }
    const userContent = `${params.prompt}${targetContext}${attachmentContext}`;
    runInput.push({
      role: "user",
      content: userContent,
      parts:
        imageParts.length > 0
          ? [{ type: "text", text: userContent }, ...imageParts]
          : undefined,
    });

    const failTurn = (message: string) => {
      setApps((prev) =>
        prev.map((a) =>
          a.id === params.appId
            ? {
                ...a,
                status: "Failed",
                messages: a.messages.map((m) =>
                  m.id === assistantMsgId
                    ? { ...m, status: "Failed", content: message }
                    : m,
                ),
              }
            : a,
        ),
      );
      toast({
        title: "Run failed",
        description: message,
        tone: "error",
      });
    };

    try {
      await client.executeRun(
        {
          model: params.model,
          pool_id: params.poolId,
          required_capabilities: params.capabilities,
          input: runInput,
          stream: true,
        },
        {
          onEvent: (ev) => {
            setApps((prev) =>
              prev.map((a) =>
                a.id === params.appId
                  ? {
                      ...a,
                      messages: a.messages.map((m) =>
                        m.id === assistantMsgId
                          ? { ...m, events: [...(m.events ?? []), ev] }
                          : m,
                      ),
                    }
                  : a,
              ),
            );
          },
          onToken: (_delta, accumulated) => {
            if (params.mode !== "build") {
              setApps((prev) =>
                prev.map((a) =>
                  a.id === params.appId
                    ? {
                        ...a,
                        messages: a.messages.map((m) =>
                          m.id === assistantMsgId
                            ? { ...m, content: accumulated }
                            : m,
                        ),
                      }
                    : a,
                ),
              );
            }
          },
          onComplete: (result, manifest) => {
            setApps((prev) =>
              prev.map((a) => {
                if (a.id !== params.appId) return a;
                const updatedFiles = generated ? generated.files : a.files;
                const newVersion = generated
                  ? {
                      version: params.nextVersion,
                      prompt: params.prompt,
                      files: generated.files,
                      created_at: new Date().toISOString(),
                      run_id: result.run_id,
                      model: params.model,
                      shard_id: result.shard_id,
                    }
                  : null;

                return {
                  ...a,
                  status: "Succeeded",
                  files: updatedFiles,
                  versions: newVersion ? [...a.versions, newVersion] : a.versions,
                  activeVersion: newVersion
                    ? newVersion.version
                    : a.activeVersion,
                  updated_at: new Date().toISOString(),
                  messages: a.messages.map((m) =>
                    m.id === assistantMsgId
                      ? {
                          ...m,
                          status: "Succeeded",
                          content: generated ? generated.summary : m.content,
                          fileActions: generated?.fileActions,
                          version: newVersion?.version,
                          run_id: result.run_id,
                          shard_id: result.shard_id,
                          provider: result.provider,
                          pool_id: result.pool_id,
                          result,
                          manifest,
                        }
                      : m,
                  ),
                };
              }),
            );
          },
          onError: failTurn,
        },
      );
    } catch (err) {
      failTurn(err instanceof Error ? err.message : "Execution failed.");
    }

    void refreshAll();
  };

  const handleCreateApp = async (params: {
    prompt: string;
    model: string;
    poolId: string | null;
    capabilities: Capability[];
    mode: ChatMode;
    attachments?: PromptAttachment[];
  }) => {
    const appId = `app_${Date.now().toString(36)}`;
    const now = new Date().toISOString();
    const newApp: BuilderApp = {
      id: appId,
      name: deriveAppName(params.prompt),
      description: params.prompt,
      model: params.model,
      pool_id: params.poolId,
      files: [],
      versions: [],
      activeVersion: 1,
      messages: [],
      status: "Queued",
      created_at: now,
      updated_at: now,
    };

    setApps((prev) => [newApp, ...prev]);
    setActiveAppId(appId);
    setActiveSection("workspace");

    await runBuilderTurn({
      appId,
      prompt: params.prompt,
      model: params.model,
      poolId: params.poolId,
      capabilities: params.capabilities,
      mode: params.mode,
      nextVersion: 1,
      attachments: params.attachments,
    });
  };

  const handleIterateApp = async (
    appId: string,
    prompt: string,
    mode: ChatMode,
    options?: {
      targetElement?: SelectedElementTarget | null;
      attachments?: PromptAttachment[];
      model?: string;
      poolId?: string | null;
    },
  ) => {
    const target = apps.find((a) => a.id === appId);
    if (!target || target.status === "Streaming") return;
    await runBuilderTurn({
      appId,
      prompt,
      model: options?.model ?? target.model,
      poolId: options?.poolId !== undefined ? options.poolId : target.pool_id,
      capabilities: ["Reasoning", "ToolsAndCode", "Streaming"],
      mode,
      existingFiles: target.files,
      nextVersion: target.versions.length + 1,
      targetElement: options?.targetElement,
      attachments: options?.attachments,
      knowledge: target.knowledge,
    });
  };

  const handleDuplicateApp = (appId: string) => {
    const source = apps.find((a) => a.id === appId);
    if (!source) return;
    const copyId = `app_${Date.now().toString(36)}`;
    const now = new Date().toISOString();
    const copy: BuilderApp = {
      ...source,
      id: copyId,
      name: `${source.name} (Copy)`,
      published: undefined,
      files: source.files.map((f) => ({ ...f })),
      versions: source.versions.map((v) => ({
        ...v,
        files: v.files.map((f) => ({ ...f })),
      })),
      messages: source.messages.map((m) => ({ ...m })),
      created_at: now,
      updated_at: now,
    };
    setApps((prev) => [copy, ...prev]);
    setActiveAppId(copyId);
    setActiveSection("workspace");
    toast({
      title: "App duplicated",
      description: `Opened "${copy.name}" in builder`,
      tone: "success",
    });
  };

  const handleUpdateRouting = (
    appId: string,
    model: string,
    poolId: string | null,
  ) => {
    setApps((prev) =>
      prev.map((a) =>
        a.id === appId
          ? { ...a, model, pool_id: poolId, updated_at: new Date().toISOString() }
          : a,
      ),
    );
  };

  const handleSelectVersion = (appId: string, version: number) => {
    setApps((prev) =>
      prev.map((a) => {
        if (a.id !== appId) return a;
        const found = a.versions.find((v) => v.version === version);
        if (!found) return a;
        return {
          ...a,
          activeVersion: version,
          files: found.files.map((f) => ({ ...f })),
        };
      }),
    );
  };

  const handleUpdateFile = (appId: string, path: string, content: string) => {
    setApps((prev) =>
      prev.map((a) =>
        a.id === appId
          ? {
              ...a,
              files: a.files.map((f) =>
                f.path === path ? { ...f, content } : f,
              ),
            }
          : a,
      ),
    );
  };

  const handleToggleBookmarkVersion = (appId: string, version: number) => {
    setApps((prev) =>
      prev.map((a) =>
        a.id === appId
          ? {
              ...a,
              versions: a.versions.map((v) =>
                v.version === version ? { ...v, bookmarked: !v.bookmarked } : v,
              ),
            }
          : a,
      ),
    );
  };

  const handleUpdateKnowledge = (appId: string, knowledge: string) => {
    setApps((prev) =>
      prev.map((a) =>
        a.id === appId
          ? { ...a, knowledge, updated_at: new Date().toISOString() }
          : a,
      ),
    );
  };

  const handlePublishApp = (appId: string, published: PublishedState) => {
    setApps((prev) =>
      prev.map((a) =>
        a.id === appId
          ? { ...a, published, updated_at: new Date().toISOString() }
          : a,
      ),
    );
  };

  const handleUnpublishApp = (appId: string) => {
    setApps((prev) =>
      prev.map((a) =>
        a.id === appId
          ? { ...a, published: undefined, updated_at: new Date().toISOString() }
          : a,
      ),
    );
  };

  const handleRenameApp = (appId: string, name: string) => {
    setApps((prev) =>
      prev.map((a) =>
        a.id === appId
          ? { ...a, name, updated_at: new Date().toISOString() }
          : a,
      ),
    );
  };

  const handleDeleteApp = (appId: string) => {
    const target = apps.find((a) => a.id === appId);
    setApps((prev) => prev.filter((a) => a.id !== appId));
    if (activeAppId === appId) {
      setActiveAppId(null);
      if (activeSection === "workspace") {
        setActiveSection("home");
      }
    }
    if (target) {
      toast({ title: `Deleted "${target.name}"`, tone: "info" });
    }
  };

  const toggleResolvedTheme = () =>
    updateSettings({
      ...settings,
      theme: resolvedTheme === "dark" ? "light" : "dark",
    });

  return {
    settings,
    updateSettings,
    resolvedTheme,
    toggleResolvedTheme,
    activeSection,
    setActiveSection,
    sidebarCollapsed,
    setSidebarCollapsed,
    mobileMenuOpen,
    setMobileMenuOpen,
    commandOpen,
    setCommandOpen,
    pendingDeleteAppId,
    setPendingDeleteAppId,
    connectionStatus,
    setConnectionStatus,
    shards,
    pools,
    cacheStats,
    usages,
    casBlobs,
    apps,
    activeAppId,
    setActiveAppId,
    client,
    refreshAll,
    handleCreateApp,
    handleIterateApp,
    handleDuplicateApp,
    handleUpdateRouting,
    handleSelectVersion,
    handleUpdateFile,
    handleToggleBookmarkVersion,
    handleUpdateKnowledge,
    handlePublishApp,
    handleUnpublishApp,
    handleRenameApp,
    handleDeleteApp,
  };
}

