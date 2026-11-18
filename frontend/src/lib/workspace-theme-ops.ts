// [LAYER: UI]
import type {
  AppFile,
  BuilderApp,
  BuilderMessage,
  ChatMode,
  CmsAppRecord,
  CmsPageOverlay,
  ExecutionResult,
  PromptAttachment,
  RunEvent,
  RunManifest,
  SelectedElementTarget,
  ThemeUserOverrides,
} from "@/types/galxai";
import type { GeneratedAppBundle } from "./cms-templates.ts";
import { buildCmsAppTsxSource } from "./cms-app-source.ts";
import {
  manifestToMicroThemeConfig,
  templatePagesForManifest,
  type CmsThemeManifest,
} from "./cms-theme-catalog.ts";
import {
  upgradeStandardCmsAppTsxIfApplicable,
  type ApplyThemePayload,
} from "./cms-theme-client.ts";
import type { GalxaiClient } from "./galxai-client.ts";
import {
  buildMicroStylesCss,
  ensureStandardSitePages,
  extractMicroPagesFromFiles,
  extractMicroThemeFromFiles,
  serializeMicroPagesFile,
} from "./micro-cms-sync.ts";

/**
 * Formats prompt text, optional element target, knowledge instructions, and attachments into
 * the structured execution payload expected by `client.executeRun`.
 */
export function buildRunInputPayload(params: {
  prompt: string;
  targetElement?: SelectedElementTarget | null;
  attachments?: PromptAttachment[];
  knowledge?: string;
}): Array<{
  role: "system" | "user";
  content: string;
  parts?: Array<
    { type: "text"; text: string } | { type: "image_url"; image_url: { url: string } }
  >;
}> {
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
  return runInput;
}

/**
 * Instantiates a ready-to-edit Studio `BuilderApp` seeded cleanly from a marketplace theme manifest.
 */
export function buildBuilderAppFromTheme(
  manifest: CmsThemeManifest,
  model = "claude-3-7-sonnet",
  poolId: string | null = null,
): { app: BuilderApp; pages: CmsPageOverlay[] } {
  const now = new Date().toISOString();
  const appId = `app_${Date.now().toString(36)}`;
  const seedPages = ensureStandardSitePages(
    templatePagesForManifest(manifest, []),
    manifest.name,
  );
  const micro = manifestToMicroThemeConfig(manifest);
  const files: AppFile[] = [
    {
      path: "press.runtime.json",
      language: "json",
      readOnly: true,
      layer: "press-core",
      content: JSON.stringify(
        {
          runtime: "HEAV3NS-PRESS",
          version: "1.0.0",
          coreImmutable: true,
          siteTitle: manifest.name,
          storage: ["CAS-SHA256", "WAL-AppendOnly"],
          syndication: ["Atom", "RSS", "Sitemap", "llms.txt"],
          customizationEngine: "HEAV3NS-MICRO",
          clientStack: "React 19 + TypeScript",
        },
        null,
        2,
      ),
    },
    {
      path: "src/micro/pages.ts",
      language: "tsx",
      layer: "micro-overlay",
      content: serializeMicroPagesFile(micro, seedPages),
    },
    {
      path: "src/App.tsx",
      language: "tsx",
      layer: "react-client",
      content: buildCmsAppTsxSource(),
    },
    {
      path: "src/styles.css",
      language: "css",
      layer: "react-client",
      content: buildMicroStylesCss(micro),
    },
  ];
  const app: BuilderApp = {
    id: appId,
    name: manifest.name,
    description: manifest.tagline,
    model,
    pool_id: poolId,
    files,
    versions: [
      {
        version: 1,
        prompt: `Started from theme: ${manifest.name} (v${manifest.version})`,
        files,
        created_at: now,
        run_id: `theme_init_${Date.now().toString(36)}`,
        model,
      },
    ],
    activeVersion: 1,
    messages: [],
    status: "Succeeded",
    created_at: now,
    updated_at: now,
  };
  return { app, pages: seedPages };
}

/**
 * Applies a theme manifest non-destructively onto an existing local `BuilderApp`, preserving
 * 100% of user pages, translations, and locked `press.runtime.json`.
 */
export function applyThemeToBuilderAppLocally(
  app: BuilderApp,
  manifest: CmsThemeManifest,
  options?: {
    seedMissingTemplates?: boolean;
    overrides?: ThemeUserOverrides;
  },
): { updatedApp: BuilderApp; nextPages: CmsPageOverlay[] } {
  const existingPages = extractMicroPagesFromFiles(app.files);
  const currentMicro = extractMicroThemeFromFiles(app.files);
  const nextMicro = manifestToMicroThemeConfig(manifest, currentMicro, options?.overrides);
  const extraPages = options?.seedMissingTemplates
    ? templatePagesForManifest(manifest, existingPages)
    : [];
  const nextPages = [...existingPages, ...extraPages];
  const pagesTs = serializeMicroPagesFile(nextMicro, nextPages);
  const stylesCss = buildMicroStylesCss(nextMicro);

  let seenPages = false;
  let seenCss = false;
  const nextFiles = upgradeStandardCmsAppTsxIfApplicable(app.files).map((f) => {
    if (f.path === "src/micro/pages.ts") {
      seenPages = true;
      return { ...f, content: pagesTs };
    }
    if (f.path === "src/styles.css") {
      seenCss = true;
      return { ...f, content: stylesCss };
    }
    return f;
  });
  if (!seenPages) {
    nextFiles.push({
      path: "src/micro/pages.ts",
      language: "tsx",
      layer: "micro-overlay",
      content: pagesTs,
    });
  }
  if (!seenCss) {
    nextFiles.push({
      path: "src/styles.css",
      language: "css",
      layer: "react-client",
      content: stylesCss,
    });
  }

  const now = new Date().toISOString();
  const prevVer = app.versions.reduce((mx, v) => Math.max(mx, v.version), 0);
  const nextVerNum = Math.max(app.activeVersion, prevVer) + 1;
  const updatedApp: BuilderApp = {
    ...app,
    files: nextFiles,
    versions: [
      ...app.versions,
      {
        version: nextVerNum,
        prompt: `Applied theme: ${manifest.name} (v${manifest.version})`,
        files: nextFiles,
        created_at: now,
        run_id: `theme_apply_${Date.now().toString(36)}`,
        model: app.model,
      },
    ],
    activeVersion: nextVerNum,
    updated_at: now,
  };
  return { updatedApp, nextPages };
}

/**
 * Synchronizes a theme application with the backend API or simulator, auto-registering any
 * purely local app that returns `404` / `"not found"` before retrying theme application.
 */
export async function syncThemeApplyWithBackend(
  client: GalxaiClient,
  app: BuilderApp,
  req: ApplyThemePayload,
): Promise<CmsAppRecord | null> {
  try {
    return await client.themes.applyAppTheme(app.id, req);
  } catch (err) {
    const msg = err instanceof Error ? err.message.toLowerCase() : String(err).toLowerCase();
    if (!msg.includes("not found") && !msg.includes("404")) {
      return null;
    }
    try {
      await client.createCmsApp({
        app_id: app.id,
        name: app.name,
        description: app.description,
        model: app.model,
        pool_id: app.pool_id,
        files: app.files,
        pages: extractMicroPagesFromFiles(app.files),
      });
      return await client.themes.applyAppTheme(app.id, req);
    } catch {
      return null;
    }
  }
}

export async function runCreateAppFromThemeWorkflow(params: {
  theme: CmsThemeManifest;
  client: GalxaiClient;
  onAddApp: (app: BuilderApp) => void;
  onSelectCreated: (appId: string) => void;
}): Promise<BuilderApp> {
  const { app: newApp, pages } = buildBuilderAppFromTheme(params.theme);
  params.onAddApp(newApp);
  params.onSelectCreated(newApp.id);
  await params.client
    .createCmsApp({
      app_id: newApp.id,
      name: newApp.name,
      description: newApp.description,
      model: newApp.model,
      pool_id: newApp.pool_id,
      files: newApp.files,
      pages,
    })
    .catch(() => undefined);
  await syncThemeApplyWithBackend(params.client, newApp, {
    theme_id: params.theme.theme_id,
    version: params.theme.version,
    preserve_overrides: false,
    seed_missing_templates: false,
  });
  return newApp;
}

export async function runApplyThemeWorkflow(params: {
  existing: BuilderApp;
  theme: CmsThemeManifest;
  seedMissingTemplates: boolean;
  client: GalxaiClient;
  onUpdatedApp: (app: BuilderApp) => void;
  onSyncStatus: (st: "saving" | "saved" | "local") => void;
}): Promise<boolean> {
  const { updatedApp } = applyThemeToBuilderAppLocally(params.existing, params.theme, {
    seedMissingTemplates: params.seedMissingTemplates,
  });
  params.onUpdatedApp(updatedApp);
  params.onSyncStatus("saving");
  const synced = await syncThemeApplyWithBackend(params.client, updatedApp, {
    theme_id: params.theme.theme_id,
    version: params.theme.version,
    preserve_overrides: true,
    seed_missing_templates: params.seedMissingTemplates,
  });
  params.onSyncStatus(synced ? "saved" : "local");
  return true;
}

export async function runRollbackThemeWorkflow(params: {
  existing: BuilderApp;
  targetRevision?: number;
  client: GalxaiClient;
  onUpdatedApp: (app: BuilderApp) => void;
}): Promise<CmsThemeManifest | null> {
  const restored = await params.client.themes.rollbackAppTheme(
    params.existing.id,
    params.targetRevision,
  );
  const nextId = restored.theme_binding?.theme_id;
  const manifest = nextId
    ? await params.client.themes.getTheme(nextId).catch(() => null)
    : null;
  if (manifest) {
    const { updatedApp } = applyThemeToBuilderAppLocally(params.existing, manifest, {
      overrides: restored.theme_binding?.overrides,
    });
    params.onUpdatedApp(updatedApp);
  }
  return manifest;
}

export function applyRunEventToAppList(
  prev: BuilderApp[],
  appId: string,
  assistantMsgId: string,
  ev: RunEvent,
): BuilderApp[] {
  return prev.map((a) =>
    a.id === appId
      ? {
          ...a,
          messages: a.messages.map((m) =>
            m.id === assistantMsgId ? { ...m, events: [...(m.events ?? []), ev] } : m,
          ),
        }
      : a,
  );
}

export function applyTokenDeltaToAppList(
  prev: BuilderApp[],
  appId: string,
  assistantMsgId: string,
  accumulated: string,
): BuilderApp[] {
  return prev.map((a) =>
    a.id === appId
      ? {
          ...a,
          messages: a.messages.map((m) =>
            m.id === assistantMsgId ? { ...m, content: accumulated } : m,
          ),
        }
      : a,
  );
}

export function applyCompletedRunToAppList(
  prev: BuilderApp[],
  params: {
    appId: string;
    assistantMsgId: string;
    prompt: string;
    model: string;
    nextVersion: number;
    generated: GeneratedAppBundle | null;
    result: ExecutionResult;
    manifest: RunManifest;
  },
): BuilderApp[] {
  return prev.map((a) => {
    if (a.id !== params.appId) return a;
    const updatedFiles = params.generated ? params.generated.files : a.files;
    const newVersion = params.generated
      ? {
          version: params.nextVersion,
          prompt: params.prompt,
          files: params.generated.files,
          created_at: new Date().toISOString(),
          run_id: params.result.run_id,
          model: params.model,
          shard_id: params.result.shard_id,
        }
      : null;

    return {
      ...a,
      status: "Succeeded" as const,
      files: updatedFiles,
      versions: newVersion ? [...a.versions, newVersion] : a.versions,
      activeVersion: newVersion ? newVersion.version : a.activeVersion,
      updated_at: new Date().toISOString(),
      messages: a.messages.map((m) =>
        m.id === params.assistantMsgId
          ? {
              ...m,
              status: "Succeeded" as const,
              content: params.generated ? params.generated.summary : m.content,
              fileActions: params.generated?.fileActions,
              version: newVersion?.version,
              run_id: params.result.run_id,
              shard_id: params.result.shard_id,
              provider: params.result.provider,
              pool_id: params.result.pool_id,
              result: params.result,
              manifest: params.manifest,
            }
          : m,
      ),
    };
  });
}

export function createTurnMessages(params: {
  mode: ChatMode;
  prompt: string;
  targetElement?: SelectedElementTarget | null;
  attachments?: PromptAttachment[];
}): { userMsg: BuilderMessage; assistantMsgId: string; assistantMsg: BuilderMessage } {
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
  return { userMsg, assistantMsgId, assistantMsg };
}
