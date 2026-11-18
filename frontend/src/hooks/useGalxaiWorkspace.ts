// [LAYER: UI]
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router-dom";
import { useToast } from "@/components/ui/Toast";
import {
  deriveAppName,
  extractMicroPagesFromFiles,
  generateAppFromPrompt,
} from "@/lib/app-builder";
import { GalxaiClient } from "@/lib/galxai-client";
import {
  applyFileUpdateToAppList,
  buildDuplicatedBuilderApp,
  mergeRemoteCmsApps,
  renameAppInList,
  selectVersionInAppList,
  setAppKnowledgeInList,
  setAppRoutingInList,
  toggleVersionBookmarkInList,
  upsertAppFile,
} from "@/lib/cms-hydration";
import { publishAppWithFallback, toPublishedState } from "@/lib/cms-publish";
import { buildAppDomain, buildAppUrl } from "@/lib/domain-utils";
import {
  parseLegacyHashToPath,
  pathToSection,
  sectionToPath,
} from "@/lib/routes";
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

import {
  activeAppStorageKey,
  appsStorageKey,
  DEFAULT_SETTINGS,
  loadInitialActiveAppId,
  loadInitialApps,
  loadInitialSettings,
  SETTINGS_KEY,
  SIDEBAR_KEY,
} from "@/lib/workspace-storage";

export { DEFAULT_SETTINGS };

export function useGalxaiWorkspace() {
  const { toast } = useToast();
  const location = useLocation();
  const navigate = useNavigate();

  const [settings, setSettings] = useState<AppSettings>(loadInitialSettings);
  const activeSection = useMemo(
    () => pathToSection(location.pathname),
    [location.pathname],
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
  const [apps, setApps] = useState<BuilderApp[]>(() =>
    loadInitialApps(settings.tenantId),
  );
  const [activeAppId, setActiveAppId] = useState<string | null>(() =>
    loadInitialActiveAppId(settings.tenantId),
  );
  const appsTenantRef = useRef<string>(settings.tenantId);

  const setActiveSection = useCallback(
    (section: NavSection) => {
      navigate(sectionToPath(section, activeAppId));
    },
    [navigate, activeAppId],
  );

  const client = useMemo(() => new GalxaiClient(settings), [settings]);

  useEffect(() => {
    if (appsTenantRef.current !== settings.tenantId) return;
    try {
      localStorage.setItem(appsStorageKey(settings.tenantId), JSON.stringify(apps));
    } catch {
      // ignore quota errors
    }
  }, [apps, settings.tenantId]);

  useEffect(() => {
    if (appsTenantRef.current !== settings.tenantId) return;
    try {
      const key = activeAppStorageKey(settings.tenantId);
      if (activeAppId) {
        localStorage.setItem(key, activeAppId);
      } else {
        localStorage.removeItem(key);
      }
    } catch {
      // ignore
    }
  }, [activeAppId, settings.tenantId]);

  useEffect(() => {
    try {
      localStorage.setItem(SIDEBAR_KEY, String(sidebarCollapsed));
    } catch {
      // ignore
    }
  }, [sidebarCollapsed]);

  useEffect(() => {
    const legacy = parseLegacyHashToPath(location.hash);
    if (legacy) {
      navigate(legacy, { replace: true });
    }
  }, [location.hash, navigate]);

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
    settings.theme === "dark" || (settings.theme === "system" && systemPrefersDark) ? "dark" : "light";

  useEffect(() => {
    document.documentElement.classList.toggle("dark", resolvedTheme === "dark");
  }, [resolvedTheme]);

  const updateSettings = (next: AppSettings) => {
    if (next.tenantId !== settings.tenantId) {
      deletedAppIdsRef.current.clear();
      latestFilesRef.current = {};
      appsTenantRef.current = next.tenantId;
      setShards([]);
      setPools([]);
      setCacheStats(null);
      setUsages([]);
      setCasBlobs([]);
      setApps(loadInitialApps(next.tenantId));
      setActiveAppId(loadInitialActiveAppId(next.tenantId));
    }
    setSettings(next);
    client.updateSettings(next);
    try { localStorage.setItem(SETTINGS_KEY, JSON.stringify(next)); } catch {}
  };

  const refreshAll = useCallback(async () => {
    try {
      const [conn, nextShards, nextPools, nextCache, nextUsages, nextCmsApps] =
        await Promise.all([
          client.checkConnection(),
          client.listShards(),
          client.listPools(),
          client.getCacheStats(),
          client.listUsage(),
          client.listCmsApps(),
        ]);
      setConnectionStatus(conn.mode);
      setShards(nextShards);
      setPools(nextPools);
      setCacheStats(nextCache);
      setUsages(nextUsages);
      setCasBlobs(client.listLocalCasBlobs());
      if (conn.mode === "live" && nextCmsApps.length > 0) {
        const filtered = nextCmsApps.filter((a) => !deletedAppIdsRef.current.has(a.app_id));
        if (filtered.length > 0) {
          setApps((prev) => mergeRemoteCmsApps(prev, filtered));
        }
      }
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

            if (generated) {
              const pages = extractMicroPagesFromFiles(generated.files);
              if (params.nextVersion === 1) {
                void client
                  .createCmsApp({
                    app_id: params.appId,
                    name: generated.appName,
                    description: params.prompt,
                    model: params.model,
                    pool_id: params.poolId,
                    files: generated.files,
                    pages,
                  })
                  .catch(() => undefined);
              } else {
                void client
                  .applyMicroUpdate(params.appId, {
                    summary: params.prompt,
                    files: generated.files,
                    pages,
                  })
                  .catch(() => undefined);
              }
            }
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
    navigate(sectionToPath("workspace", appId));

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
    const copy = buildDuplicatedBuilderApp(source);
    setApps((prev) => [copy, ...prev]);
    setActiveAppId(copy.id);
    setActiveSection("workspace");
    void client
      .createCmsApp({
        app_id: copy.id,
        name: copy.name,
        description: copy.description,
        model: copy.model,
        pool_id: copy.pool_id,
        files: copy.files,
        pages: extractMicroPagesFromFiles(copy.files),
      })
      .catch(() => undefined);
    toast({
      title: "App duplicated",
      description: `Opened "${copy.name}" in studio`,
      tone: "success",
    });
  };

  const handleUpdateRouting = (appId: string, model: string, poolId: string | null) =>
    setApps((prev) => setAppRoutingInList(prev, appId, model, poolId));

  const handleSelectVersion = (appId: string, version: number) => {
    const target = apps.find((a) => a.id === appId);
    const found = target?.versions.find((v) => v.version === version);
    if (!found) return;
    const restoredFiles = found.files.map((f) => ({ ...f }));
    const pendingTimer = microSyncTimersRef.current[appId];
    if (pendingTimer) {
      window.clearTimeout(pendingTimer);
      delete microSyncTimersRef.current[appId];
    }
    latestFilesRef.current[appId] = restoredFiles;
    setApps((prev) => selectVersionInAppList(prev, appId, version));
    setMicroSyncStatus("saving");
    void client
      .applyMicroUpdate(appId, {
        summary: `Restored version v${version}`,
        files: restoredFiles,
        pages: extractMicroPagesFromFiles(restoredFiles),
      })
      .then((res) => setMicroSyncStatus(res ? "saved" : "local"))
      .catch(() => setMicroSyncStatus("local"));
  };

  const microSyncTimersRef = useRef<Record<string, number>>({});
  const deletedAppIdsRef = useRef<Set<string>>(new Set());
  const latestFilesRef = useRef<Record<string, BuilderApp["files"]>>({});
  useEffect(() => () => {
    Object.values(microSyncTimersRef.current).forEach((id) => window.clearTimeout(id));
    microSyncTimersRef.current = {};
  }, []);
  const [microSyncStatus, setMicroSyncStatus] = useState<
    "idle" | "saving" | "saved" | "local"
  >("idle");

  const handleUpdateFile = (appId: string, path: string, content: string) => {
    const now = new Date().toISOString();
    const baseFiles =
      latestFilesRef.current[appId] ??
      apps.find((a) => a.id === appId)?.files ??
      [];
    const nextFilesSnapshot = upsertAppFile(baseFiles, path, content);
    latestFilesRef.current[appId] = nextFilesSnapshot;

    setApps((prev) =>
      applyFileUpdateToAppList(prev, appId, path, content, now, (files) => {
        latestFilesRef.current[appId] = files;
      }),
    );

    if (
      path === "src/micro/pages.ts" ||
      path === "src/styles.css" ||
      path === "src/App.tsx"
    ) {
      setMicroSyncStatus("saving");
      const existingTimer = microSyncTimersRef.current[appId];
      if (existingTimer) window.clearTimeout(existingTimer);
      microSyncTimersRef.current[appId] = window.setTimeout(() => {
        const snapshot = latestFilesRef.current[appId] ?? nextFilesSnapshot;
        void client
          .applyMicroUpdate(appId, {
            summary: `HEAV3NS-MICRO Studio edit (${path})`,
            files: snapshot,
            pages: extractMicroPagesFromFiles(snapshot),
          })
          .then((res) => {
            setMicroSyncStatus(res ? "saved" : "local");
          })
          .catch(() => {
            setMicroSyncStatus("local");
          });
      }, 450);
    }
  };

  const handleToggleBookmarkVersion = (appId: string, version: number) =>
    setApps((prev) => toggleVersionBookmarkInList(prev, appId, version));

  const handleUpdateKnowledge = (appId: string, knowledge: string) =>
    setApps((prev) => setAppKnowledgeInList(prev, appId, knowledge));

  const handlePublishApp = async (
    appId: string,
    published: PublishedState,
  ): Promise<PublishedState> => {
    const targetApp = apps.find((a) => a.id === appId);
    const normalizedPublished: PublishedState = {
      ...published,
      domain: published.domain || buildAppDomain(published.slug),
      publishedUrl:
        published.publishedUrl ||
        buildAppUrl(published.slug, published.customDomain),
    };
    try {
      const record = await publishAppWithFallback(
        client,
        appId,
        targetApp,
        normalizedPublished,
      );
      const synced = toPublishedState(record) ?? normalizedPublished;
      setApps((prev) =>
        prev.map((a) =>
          a.id === appId
            ? { ...a, published: synced, updated_at: record.updated_at }
            : a,
        ),
      );
      return synced;
    } catch (err) {
      toast({
        title: "Publish rejected",
        description: err instanceof Error ? err.message : String(err),
        tone: "error",
      });
      throw err;
    }
  };

  const handleUnpublishApp = (appId: string) => {
    setApps((prev) =>
      prev.map((a) =>
        a.id === appId
          ? { ...a, published: undefined, updated_at: new Date().toISOString() }
          : a,
      ),
    );
    void client.unpublishCmsApp(appId).catch(() => undefined);
  };

  const handleRenameApp = (appId: string, name: string) => {
    const target = apps.find((a) => a.id === appId);
    const nextFiles = target ? (renameAppInList([target], appId, name)[0]?.files ?? []) : [];
    setApps((prev) => renameAppInList(prev, appId, name));
    if (nextFiles.length > 0) {
      latestFilesRef.current[appId] = nextFiles;
      void client
        .applyMicroUpdate(appId, { summary: `Renamed app to ${name}`, files: nextFiles, pages: extractMicroPagesFromFiles(nextFiles) })
        .catch(() => undefined);
    }
  };

  const handleDeleteApp = (appId: string) => {
    deletedAppIdsRef.current.add(appId);
    const pendingTimer = microSyncTimersRef.current[appId];
    if (pendingTimer) {
      window.clearTimeout(pendingTimer);
      delete microSyncTimersRef.current[appId];
    }
    const target = apps.find((a) => a.id === appId);
    setApps((prev) => prev.filter((a) => a.id !== appId));
    if (activeAppId === appId) {
      setActiveAppId(null);
      if (activeSection === "workspace") {
        setActiveSection("home");
      }
    }
    if (target) {
      void client.deleteCmsApp(appId).catch(() => undefined);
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
    microSyncStatus,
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

