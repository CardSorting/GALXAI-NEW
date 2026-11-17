// [LAYER: UI]
import {
  buildMicroStylesCss,
  extractMicroPagesFromFiles,
  extractMicroThemeFromFiles,
  serializeMicroPagesFile,
  type MicroThemeConfig,
} from "./micro-cms-sync.ts";
import { toPublishedState } from "./cms-publish.ts";
import type { BuilderApp, CmsAppRecord } from "@/types/galxai";

function parseTimestampMs(raw: string | undefined): number {
  if (!raw) return 0;
  const parsed = Date.parse(raw);
  return Number.isFinite(parsed) ? parsed : 0;
}

/**
 * Merges remote CMS records into `prev`, adding missing backend apps and
 * reconciling newer non-streaming updates (`rec.updated_at > existing.updated_at`)
 * without dropping local conversation history or project knowledge.
 */
export function mergeRemoteCmsApps(
  prev: BuilderApp[],
  remote: CmsAppRecord[],
): BuilderApp[] {
  const byId = new Map(remote.map((r) => [r.app_id, r]));
  const seen = new Set<string>();
  const merged = prev.map((existing) => {
    const rec = byId.get(existing.id);
    if (!rec) return existing;
    seen.add(existing.id);
    if (existing.status === "Streaming" || existing.status === "Queued") {
      return existing;
    }
    const remoteTs = parseTimestampMs(rec.updated_at);
    const localTs = parseTimestampMs(existing.updated_at);
    const isNewer =
      remoteTs > 0 && localTs > 0
        ? remoteTs > localTs
        : rec.updated_at > existing.updated_at;
    const pubDiffers =
      (rec.published?.is_published ?? false) !==
        (existing.published?.isPublished ?? false) ||
      (rec.published?.micro_revision ?? 0) !==
        (existing.published?.microRevision ?? 0);
    if (!isNewer && !pubDiffers && existing.files.length > 0) {
      return existing;
    }
    const hydrated = cmsRecordToBuilderApp(rec);
    return {
      ...existing,
      name: hydrated.name,
      description: hydrated.description,
      files: hydrated.files,
      versions: existing.versions.length > 0 ? existing.versions : hydrated.versions,
      published: toPublishedState(rec),
      updated_at: rec.updated_at,
    };
  });

  for (const rec of remote) {
    if (!seen.has(rec.app_id)) {
      merged.push(cmsRecordToBuilderApp(rec));
    }
  }
  return merged;
}

/**
 * Updates `MICRO_THEME.siteTitle` inside `src/micro/pages.ts` when an app is renamed,
 * keeping published static rendering aligned with workspace app titles.
 */
export function syncAppTitleInFiles(
  files: BuilderApp["files"],
  nextTitle: string,
): BuilderApp["files"] {
  if (!files.some((f) => f.path === "src/micro/pages.ts")) return files;
  const theme = { ...extractMicroThemeFromFiles(files), siteTitle: nextTitle };
  const pages = extractMicroPagesFromFiles(files);
  return upsertAppFile(
    files,
    "src/micro/pages.ts",
    serializeMicroPagesFile(theme, pages),
  );
}

/**
 * Converts a backend `CmsAppRecord` into a frontend `BuilderApp`, synthesizing
 * `src/micro/pages.ts` and `src/styles.css` when only server-side pages exist.
 */
export function cmsRecordToBuilderApp(rec: CmsAppRecord): BuilderApp {
  const files = [...rec.files];
  const hasPagesTs = files.some((f) => f.path === "src/micro/pages.ts");
  if (!hasPagesTs && rec.pages.length > 0) {
    const theme: MicroThemeConfig = {
      siteTitle: rec.name,
      subtitle: rec.description || "Powered by HEAV3NS-MICRO + HEAV3NS-PRESS",
      accentClass: "indigo",
      surface: "dark",
      font: "sans",
      radius: "rounded",
    };
    files.push({
      path: "src/micro/pages.ts",
      language: "tsx",
      content: serializeMicroPagesFile(theme, rec.pages),
    });
    if (
      !files.some(
        (f) => f.path === "src/styles.css" || f.path === "styles.css",
      )
    ) {
      files.push({
        path: "src/styles.css",
        language: "css",
        content: buildMicroStylesCss(theme),
      });
    }
  }
  return {
    id: rec.app_id,
    name: rec.name,
    description: rec.description,
    model: rec.model,
    pool_id: rec.pool_id ?? null,
    files,
    versions: [
      {
        version: rec.micro_revision || 1,
        prompt: rec.description || rec.name,
        files,
        run_id: rec.app_id,
        model: rec.model,
        created_at: rec.updated_at || rec.created_at,
      },
    ],
    activeVersion: rec.micro_revision || 1,
    messages: [],
    status: "Succeeded",
    published: toPublishedState(rec),
    created_at: rec.created_at,
    updated_at: rec.updated_at,
  };
}

/**
 * Replaces an existing unlocked file's content or appends a newly created file
 * with the appropriate workspace file language tag.
 */
export function upsertAppFile(
  list: BuilderApp["files"],
  path: string,
  content: string,
): BuilderApp["files"] {
  const exists = list.some((f) => f.path === path);
  if (exists) {
    return list.map((f) =>
      f.path === path && !f.readOnly ? { ...f, content } : f,
    );
  }
  const language: BuilderApp["files"][number]["language"] = path.endsWith(".css")
    ? "css"
    : path.endsWith(".json")
      ? "json"
      : path.endsWith(".html")
        ? "html"
        : "tsx";
  return [...list, { path, content, language, readOnly: false }];
}

/** Updates one app's file list and active version snapshot synchronously. */
export function applyFileUpdateToAppList(
  prev: BuilderApp[],
  appId: string,
  path: string,
  content: string,
  now: string,
  onFilesUpdated?: (files: BuilderApp["files"]) => void,
): BuilderApp[] {
  return prev.map((a) => {
    if (a.id !== appId) return a;
    const nextFiles = upsertAppFile(a.files, path, content);
    onFilesUpdated?.(nextFiles);
    return {
      ...a,
      updated_at: now,
      files: nextFiles,
      versions: a.versions.map((v) =>
        v.version === a.activeVersion ? { ...v, files: nextFiles } : v,
      ),
    };
  });
}

/** Clones an app's files, versions, and conversation history with an updated siteTitle. */
export function buildDuplicatedBuilderApp(source: BuilderApp): BuilderApp {
  const copyId = `app_${Date.now().toString(36)}`;
  const now = new Date().toISOString();
  const nextName = `${source.name} (Copy)`;
  const nextFiles = syncAppTitleInFiles(
    source.files.map((f) => ({ ...f })),
    nextName,
  );
  return {
    ...source,
    id: copyId,
    name: nextName,
    published: undefined,
    files: nextFiles,
    versions: source.versions.map((v) => ({
      ...v,
      files: v.files.map((f) => ({ ...f })),
    })),
    messages: source.messages.map((m) => ({ ...m })),
    created_at: now,
    updated_at: now,
  };
}

/** Renames one app across state and `src/micro/pages.ts`, invoking `onSyncedFiles` for persistence. */
export function renameAppInList(
  prev: BuilderApp[],
  appId: string,
  name: string,
  onSyncedFiles?: (files: BuilderApp["files"]) => void,
): BuilderApp[] {
  const now = new Date().toISOString();
  return prev.map((a) => {
    if (a.id !== appId) return a;
    const files = syncAppTitleInFiles(a.files, name);
    onSyncedFiles?.(files);
    return { ...a, name, files, updated_at: now };
  });
}

/** Switches an app's active version and restores deep-cloned files from that snapshot. */
export function selectVersionInAppList(
  prev: BuilderApp[],
  appId: string,
  version: number,
): BuilderApp[] {
  return prev.map((a) => {
    if (a.id !== appId) return a;
    const found = a.versions.find((v) => v.version === version);
    if (!found) return a;
    return {
      ...a,
      activeVersion: version,
      files: found.files.map((f) => ({ ...f })),
      updated_at: new Date().toISOString(),
    };
  });
}

export function setAppRoutingInList(
  prev: BuilderApp[],
  appId: string,
  model: string,
  poolId: string | null,
): BuilderApp[] {
  const now = new Date().toISOString();
  return prev.map((a) =>
    a.id === appId ? { ...a, model, pool_id: poolId, updated_at: now } : a,
  );
}

export function toggleVersionBookmarkInList(
  prev: BuilderApp[],
  appId: string,
  version: number,
): BuilderApp[] {
  return prev.map((a) =>
    a.id === appId
      ? {
          ...a,
          versions: a.versions.map((v) =>
            v.version === version ? { ...v, bookmarked: !v.bookmarked } : v,
          ),
        }
      : a,
  );
}

export function setAppKnowledgeInList(
  prev: BuilderApp[],
  appId: string,
  knowledge: string,
): BuilderApp[] {
  const now = new Date().toISOString();
  return prev.map((a) =>
    a.id === appId ? { ...a, knowledge, updated_at: now } : a,
  );
}
