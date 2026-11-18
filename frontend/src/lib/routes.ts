// [LAYER: UI]
import type { NavSection } from "@/types/galxai";
import type { ThemeCatalogFilterParams, ThemeSortKey } from "./cms-theme-catalog-types.ts";

export const APP_ROUTES = {
  landing: "/",
  studio: "/studio",
  themes: "/themes",
  themeCollections: "/themes/collections",
  workspace: "/workspace",
  admin: "/admin",
  analytics: "/analytics",
  inbox: "/inbox",
  shards: "/shards",
  ledger: "/ledger",
  settings: "/settings",
} as const;

export type ThemeDetailTab = "overview" | "pages" | "reviews" | "versions";
export type ThemePreviewViewport = "desktop" | "tablet" | "mobile";
export type ThemePreviewMode = "demo" | "site";

export type ThemeMarketplaceRouteMatch =
  | { kind: "directory"; query: ThemeCatalogFilterParams }
  | { kind: "collections"; collectionId?: string }
  | { kind: "detail"; themeId: string; tab: ThemeDetailTab }
  | {
      kind: "preview";
      themeId: string;
      page?: string;
      viewport: ThemePreviewViewport;
      mode: ThemePreviewMode;
      appId?: string;
      lang?: string;
    };

export function parseThemeQueryParams(search = ""): ThemeCatalogFilterParams {
  const qs = new URLSearchParams(search.startsWith("?") ? search.slice(1) : search);
  const pageRaw = qs.get("page");
  const perPageRaw = qs.get("per_page");
  const favRaw = qs.get("favorites") ?? qs.get("favorites_only");
  const sortRaw = qs.get("sort");
  const validSorts = new Set<ThemeSortKey>([
    "featured",
    "popular",
    "top_rated",
    "most_liked",
    "newest",
    "contrast_desc",
    "templates_desc",
    "name_asc",
  ]);
  const out: ThemeCatalogFilterParams = {};
  const setStr = (k: keyof ThemeCatalogFilterParams, val: string | null) => {
    const t = val?.trim();
    if (t) (out as Record<string, unknown>)[k] = t;
  };
  setStr("collection", qs.get("collection"));
  setStr("category", qs.get("category"));
  setStr("genre", qs.get("genre"));
  setStr("profession", qs.get("profession"));
  setStr("surface", qs.get("surface"));
  setStr("layout", qs.get("layout"));
  setStr("font", qs.get("font"));
  setStr("component", qs.get("component"));
  setStr("q", qs.get("q"));
  if (sortRaw && validSorts.has(sortRaw as ThemeSortKey)) {
    out.sort = sortRaw as ThemeSortKey;
  }
  if (favRaw === "1" || favRaw === "true") out.favorites_only = true;
  const pageNum = pageRaw ? Number.parseInt(pageRaw, 10) : NaN;
  if (Number.isFinite(pageNum) && pageNum > 0) out.page = pageNum;
  const perPageNum = perPageRaw ? Number.parseInt(perPageRaw, 10) : NaN;
  if (Number.isFinite(perPageNum) && perPageNum > 0) out.per_page = perPageNum;
  return out;
}

export function buildThemeDirectoryUrl(params?: ThemeCatalogFilterParams): string {
  if (!params) return APP_ROUTES.themes;
  const qs = new URLSearchParams();
  if (params.collection && params.collection !== "all") qs.set("collection", params.collection);
  if (params.category && params.category !== "all") qs.set("category", params.category);
  if (params.genre && params.genre !== "all") qs.set("genre", params.genre);
  if (params.profession && params.profession !== "all") qs.set("profession", params.profession);
  if (params.surface && params.surface !== "all") qs.set("surface", params.surface);
  if (params.layout && params.layout !== "all") qs.set("layout", params.layout);
  if (params.font && params.font !== "all") qs.set("font", params.font);
  if (params.component && params.component !== "all") qs.set("component", params.component);
  if (params.sort && params.sort !== "featured") qs.set("sort", params.sort);
  if (params.q?.trim()) qs.set("q", params.q.trim());
  if (params.favorites_only) qs.set("favorites", "1");
  if (params.page && params.page > 1) qs.set("page", String(params.page));
  if (params.per_page && params.per_page !== 12) qs.set("per_page", String(params.per_page));
  const encoded = qs.toString();
  return encoded ? `${APP_ROUTES.themes}?${encoded}` : APP_ROUTES.themes;
}

export function buildThemeCollectionsUrl(collectionId?: string): string {
  return collectionId
    ? `${APP_ROUTES.themeCollections}/${encodeURIComponent(collectionId)}`
    : APP_ROUTES.themeCollections;
}

export function buildThemeDetailUrl(themeId: string, tab: ThemeDetailTab = "overview"): string {
  const base = `${APP_ROUTES.themes}/${encodeURIComponent(themeId)}`;
  return tab === "overview" ? base : `${base}/${tab}`;
}

export function buildThemePreviewUrl(
  themeId: string,
  opts?: {
    page?: string;
    viewport?: ThemePreviewViewport;
    mode?: ThemePreviewMode;
    appId?: string;
    lang?: string;
  },
): string {
  const base = `${APP_ROUTES.themes}/${encodeURIComponent(themeId)}/preview`;
  const qs = new URLSearchParams();
  if (opts?.page) qs.set("page", opts.page);
  if (opts?.viewport && opts.viewport !== "desktop") qs.set("viewport", opts.viewport);
  if (opts?.mode && opts.mode !== "demo") qs.set("mode", opts.mode);
  if (opts?.appId) qs.set("app", opts.appId);
  if (opts?.lang) qs.set("lang", opts.lang);
  const s = qs.toString();
  return s ? `${base}?${s}` : base;
}

export function parseThemeRoute(
  pathname: string,
  search = "",
): ThemeMarketplaceRouteMatch | null {
  const clean = pathname.replace(/\/+$/, "") || "/";
  if (clean === APP_ROUTES.themes) {
    return { kind: "directory", query: parseThemeQueryParams(search) };
  }
  if (clean === APP_ROUTES.themeCollections) {
    return { kind: "collections" };
  }
  if (clean.startsWith(`${APP_ROUTES.themeCollections}/`)) {
    const collectionId = decodeURIComponent(
      clean.slice(`${APP_ROUTES.themeCollections}/`.length),
    );
    return { kind: "collections", collectionId: collectionId || undefined };
  }
  const previewMatch = clean.match(/^\/themes\/([^/]+)\/preview$/);
  if (previewMatch) {
    const qs = new URLSearchParams(search.startsWith("?") ? search.slice(1) : search);
    const vp = qs.get("viewport");
    const viewport: ThemePreviewViewport =
      vp === "mobile" || vp === "tablet" ? vp : "desktop";
    const mode: ThemePreviewMode = qs.get("mode") === "site" ? "site" : "demo";
    return {
      kind: "preview",
      themeId: decodeURIComponent(previewMatch[1]),
      page: qs.get("page") || undefined,
      viewport,
      mode,
      appId: qs.get("app") || undefined,
      lang: qs.get("lang") || undefined,
    };
  }
  const detailMatch = clean.match(/^\/themes\/([^/]+)(?:\/(overview|pages|reviews|versions))?$/);
  if (detailMatch) {
    const qs = new URLSearchParams(search.startsWith("?") ? search.slice(1) : search);
    const qTab = qs.get("tab");
    const rawTab = detailMatch[2] || (qTab === "overview" || qTab === "pages" || qTab === "reviews" || qTab === "versions" ? qTab : "overview");
    return {
      kind: "detail",
      themeId: decodeURIComponent(detailMatch[1]),
      tab: rawTab as ThemeDetailTab,
    };
  }
  return null;
}

export function sectionToPath(
  section: NavSection,
  appId?: string | null,
): string {
  switch (section) {
    case "landing":
      return APP_ROUTES.landing;
    case "home":
      return APP_ROUTES.studio;
    case "marketplace":
      return APP_ROUTES.themes;
    case "workspace":
      return appId ? `${APP_ROUTES.workspace}/${appId}` : APP_ROUTES.workspace;
    case "shards":
      return APP_ROUTES.shards;
    case "ledger":
      return APP_ROUTES.ledger;
    case "settings":
      return APP_ROUTES.settings;
  }
}

export function pathToSection(pathname: string): NavSection {
  if (pathname === "/" || pathname === "") return "landing";
  if (pathname === APP_ROUTES.themes || pathname.startsWith(`${APP_ROUTES.themes}/`)) {
    return "marketplace";
  }
  if (pathname.startsWith(APP_ROUTES.studio)) return "home";
  if (pathname.startsWith(APP_ROUTES.workspace)) return "workspace";
  if (pathname.startsWith(APP_ROUTES.shards)) return "shards";
  if (pathname.startsWith(APP_ROUTES.ledger)) return "ledger";
  if (pathname.startsWith(APP_ROUTES.settings)) return "settings";
  return "landing";
}

export function parseLegacyHashToPath(hash: string): string | null {
  const clean = hash.replace(/^#\/?/, "");
  if (!clean) return null;
  if (clean === "home") return APP_ROUTES.studio;
  if (clean === "themes" || clean === "marketplace") return APP_ROUTES.themes;
  if (clean === "shards") return APP_ROUTES.shards;
  if (clean === "ledger") return APP_ROUTES.ledger;
  if (clean === "settings") return APP_ROUTES.settings;
  if (clean.startsWith("workspace")) {
    const [, appId] = clean.split("/");
    return appId ? `${APP_ROUTES.workspace}/${appId}` : APP_ROUTES.workspace;
  }
  return null;
}
