// [LAYER: UI]
import type {
  AppFile,
  CmsAppRecord,
  CmsPageOverlay,
  SiteThemeBinding,
  ThemeUserOverrides,
} from "@/types/galxai";
import type { CmsTransportAdapter } from "./cms-client.ts";
import {
  BUILTIN_CMS_THEMES,
  buildLocalMarketplaceOverview,
  filterSortAndPaginateThemes,
  manifestToMicroThemeConfig,
  recommendBuiltinThemesLocal,
  templatePagesForManifest,
  type CmsThemeManifest,
  type SiteThemeStateResponse,
  type ThemeCatalogFilterParams,
  type ThemeCommunityDetail,
  type ThemeCommunitySummary,
  type ThemeFavoriteListResponse,
  type ThemeMarketplaceOverview,
  type ThemePaginationMeta,
  type ThemeRecommendation,
  type ThemeReviewRecord,
  type ThemeVoteKind,
} from "./cms-theme-catalog.ts";
import {
  addThemeReviewSim,
  deleteThemeCommentSim,
  getCommunitySummariesSim,
  getThemeCommunityDetailSim,
  listFavoriteThemesSim,
  setThemeFavoriteSim,
  setThemeVoteSim,
  toggleCommentHelpfulSim,
} from "./cms-theme-community-sim.ts";
import { buildCmsAppTsxSource } from "./cms-app-source.ts";
import { buildMicroStylesCss } from "./micro-cms-presets.ts";
import {
  extractMicroThemeFromFiles,
  serializeMicroPagesFile,
} from "./micro-cms-sync.ts";

export interface ApplyThemePayload {
  theme_id: string;
  version?: string;
  overrides?: ThemeUserOverrides;
  preserve_overrides?: boolean;
  seed_missing_templates?: boolean;
}

export class CmsThemeClientOps {
  private readonly transport: CmsTransportAdapter;

  constructor(transport: CmsTransportAdapter) {
    this.transport = transport;
  }

  async listThemesPaginated(params?: ThemeCatalogFilterParams): Promise<{
    themes: CmsThemeManifest[];
    pagination: ThemePaginationMeta;
    community_summaries: Record<string, ThemeCommunitySummary>;
  }> {
    const qs = new URLSearchParams();
    if (params?.category && params.category !== "all") qs.set("category", params.category);
    if (params?.surface && params.surface !== "all") qs.set("surface", params.surface);
    if (params?.layout && params.layout !== "all") qs.set("layout", params.layout);
    if (params?.font && params.font !== "all") qs.set("font", params.font);
    if (params?.genre && params.genre !== "all") qs.set("genre", params.genre);
    if (params?.profession && params.profession !== "all") qs.set("profession", params.profession);
    if (params?.collection && params.collection !== "all") qs.set("collection", params.collection);
    if (params?.component && params.component !== "all") qs.set("component", params.component);
    if (params?.sort) qs.set("sort", params.sort);
    if (params?.q?.trim()) qs.set("q", params.q.trim());
    if (params?.favorites_only) qs.set("favorites_only", "true");
    if (params?.page) qs.set("page", String(params.page));
    if (params?.per_page) qs.set("per_page", String(params.per_page));
    const path = qs.toString() ? `/v1/cms/themes?${qs.toString()}` : "/v1/cms/themes";

    return this.transport.fetchCmsOrFallback<{
      themes: CmsThemeManifest[];
      pagination: ThemePaginationMeta;
      community_summaries: Record<string, ThemeCommunitySummary>;
    }>(path, { method: "GET" }, () => {
      const tenantId = this.transport.settings().tenantId;
      const community_summaries = getCommunitySummariesSim(tenantId);
      const favIds = new Set(listFavoriteThemesSim(BUILTIN_CMS_THEMES, tenantId).favorite_theme_ids);
      const { themes, pagination } = filterSortAndPaginateThemes(
        BUILTIN_CMS_THEMES,
        params ?? {},
        community_summaries,
        favIds,
        false,
      );
      return { themes, pagination, community_summaries };
    });
  }

  async listThemes(params?: ThemeCatalogFilterParams): Promise<CmsThemeManifest[]> {
    const res = await this.listThemesPaginated(params);
    return res.themes;
  }

  async listFavoriteThemes(): Promise<ThemeFavoriteListResponse> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback<ThemeFavoriteListResponse>(
      "/v1/cms/themes/favorites",
      { method: "GET" },
      () => listFavoriteThemesSim(BUILTIN_CMS_THEMES, tenantId),
    );
  }

  async getThemeCommunity(themeId: string): Promise<ThemeCommunityDetail> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback<ThemeCommunityDetail>(
      `/v1/cms/themes/${encodeURIComponent(themeId)}/community`,
      { method: "GET" },
      () => {
        const similar = recommendBuiltinThemesLocal([], themeId)
          .filter((r) => r.theme_id !== themeId)
          .slice(0, 4)
          .map((r) => r.theme_id);
        return getThemeCommunityDetailSim(themeId, tenantId, similar);
      },
    );
  }

  async setThemeVote(themeId: string, vote: ThemeVoteKind): Promise<ThemeCommunitySummary> {
    const tenantId = this.transport.settings().tenantId;
    const res = await this.transport.fetchCmsOrFallback<{ summary: ThemeCommunitySummary }>(
      `/v1/cms/themes/${encodeURIComponent(themeId)}/reaction`,
      { method: "POST", body: JSON.stringify({ vote }) },
      () => ({ summary: setThemeVoteSim(themeId, tenantId, vote) }),
    );
    return res.summary;
  }

  async setThemeFavorite(themeId: string, favorited: boolean): Promise<ThemeCommunitySummary> {
    const tenantId = this.transport.settings().tenantId;
    const res = await this.transport.fetchCmsOrFallback<{ summary: ThemeCommunitySummary }>(
      `/v1/cms/themes/${encodeURIComponent(themeId)}/favorite`,
      { method: "POST", body: JSON.stringify({ favorited }) },
      () => ({ summary: setThemeFavoriteSim(themeId, tenantId, favorited) }),
    );
    return res.summary;
  }

  async addThemeReview(
    themeId: string,
    req: {
      rating?: number;
      headline?: string;
      body: string;
      author_label?: string;
      parent_comment_id?: string;
    },
  ): Promise<ThemeReviewRecord> {
    const tenantId = this.transport.settings().tenantId;
    const res = await this.transport.fetchCmsOrFallback<{ review: ThemeReviewRecord }>(
      `/v1/cms/themes/${encodeURIComponent(themeId)}/comments`,
      { method: "POST", body: JSON.stringify(req) },
      () => ({ review: addThemeReviewSim(themeId, tenantId, req) }),
    );
    return res.review;
  }

  async markCommentHelpful(themeId: string, commentId: string): Promise<ThemeReviewRecord> {
    const tenantId = this.transport.settings().tenantId;
    const res = await this.transport.fetchCmsOrFallback<{ review: ThemeReviewRecord }>(
      `/v1/cms/themes/${encodeURIComponent(themeId)}/comments/${encodeURIComponent(commentId)}/helpful`,
      { method: "POST", body: JSON.stringify({}) },
      () => ({ review: toggleCommentHelpfulSim(themeId, tenantId, commentId) }),
    );
    return res.review;
  }

  async deleteThemeComment(themeId: string, commentId: string): Promise<void> {
    const tenantId = this.transport.settings().tenantId;
    await this.transport.fetchCmsOrFallback<{ deleted: boolean }>(
      `/v1/cms/themes/${encodeURIComponent(themeId)}/comments/${encodeURIComponent(commentId)}`,
      { method: "DELETE" },
      () => {
        deleteThemeCommentSim(themeId, tenantId, commentId);
        return { deleted: true };
      },
    );
  }

  async getMarketplaceOverview(): Promise<ThemeMarketplaceOverview> {
    return this.transport.fetchCmsOrFallback<ThemeMarketplaceOverview>(
      "/v1/cms/themes/marketplace",
      { method: "GET" },
      () => buildLocalMarketplaceOverview(BUILTIN_CMS_THEMES),
    );
  }

  async getTheme(themeId: string, version?: string): Promise<CmsThemeManifest> {
    const qs = version ? `?version=${encodeURIComponent(version)}` : "";
    const res = await this.transport.fetchCmsOrFallback<{ theme: CmsThemeManifest }>(
      `/v1/cms/themes/${encodeURIComponent(themeId)}${qs}`,
      { method: "GET" },
      () => {
        const found = BUILTIN_CMS_THEMES.find((t) => t.theme_id === themeId);
        if (!found) throw new Error(`Theme '${themeId}' not found`);
        return { theme: found };
      },
    );
    return res.theme;
  }

  async recommendThemes(req: {
    app_id?: string;
    preferred_category?: string;
    preferred_genre?: string;
    preferred_profession?: string;
    similar_to_theme_id?: string;
    pages?: CmsPageOverlay[];
    limit?: number;
  }): Promise<ThemeRecommendation[]> {
    const res = await this.transport.fetchCmsOrFallback<{
      recommendations: ThemeRecommendation[];
    }>(
      "/v1/cms/themes/recommend",
      {
        method: "POST",
        body: JSON.stringify({
          app_id: req.app_id,
          preferred_category: req.preferred_category,
          preferred_genre: req.preferred_genre,
          preferred_profession: req.preferred_profession,
          similar_to_theme_id: req.similar_to_theme_id,
          limit: req.limit ?? 4,
        }),
      },
      () => {
        const tenantId = this.transport.settings().tenantId;
        const app = req.app_id
          ? this.transport.simulator().cmsApps.get(`${tenantId}:${req.app_id}`)
          : undefined;
        const recs = recommendBuiltinThemesLocal(
          req.pages ?? app?.pages ?? [],
          req.similar_to_theme_id,
          req.preferred_category,
          req.preferred_profession,
          req.preferred_genre,
        );
        return { recommendations: recs.slice(0, req.limit ?? 4) };
      },
    );
    return res.recommendations;
  }

  async getAppThemeState(appId: string): Promise<SiteThemeStateResponse> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/theme`,
      { method: "GET" },
      () => {
        const app = this.transport.simulator().cmsApps.get(`${tenantId}:${appId}`);
        const fallbackManifest = BUILTIN_CMS_THEMES[4]; // velocity-launch
        const binding: SiteThemeBinding = app?.theme_binding ?? {
          theme_id: fallbackManifest.theme_id,
          theme_version: fallbackManifest.version,
          schema_version: 1,
          overrides: {},
          applied_at: new Date().toISOString(),
          rollback_history: [],
        };
        const resolved =
          BUILTIN_CMS_THEMES.find((t) => t.theme_id === binding.theme_id) ?? fallbackManifest;
        return {
          app_id: appId,
          active_binding: binding,
          resolved_manifest: resolved,
          compatibility: "compatible",
        };
      },
    );
  }

  async previewAppTheme(
    appId: string,
    req: { theme_id: string; version?: string; overrides?: ThemeUserOverrides; page_slug?: string; lang?: string },
  ): Promise<{ html: string; theme_id: string; theme_version: string }> {
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/theme/preview`,
      { method: "POST", body: JSON.stringify(req) },
      () => ({
        html: "",
        theme_id: req.theme_id,
        theme_version: req.version ?? "1.0.0",
      }),
    );
  }

  async applyAppTheme(appId: string, req: ApplyThemePayload): Promise<CmsAppRecord> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/theme/apply`,
      { method: "POST", body: JSON.stringify(req) },
      () => {
        const key = `${tenantId}:${appId}`;
        const existing = this.transport.simulator().cmsApps.get(key);
        if (!existing) throw new Error(`CMS app '${appId}' not found`);
        const manifest = BUILTIN_CMS_THEMES.find((t) => t.theme_id === req.theme_id);
        if (!manifest) throw new Error(`Theme '${req.theme_id}' not found`);

        const prevBinding = existing.theme_binding;
        const history = [...(prevBinding?.rollback_history ?? [])];
        history.push({
          revision: existing.micro_revision,
          theme_id: prevBinding?.theme_id ?? "velocity-launch",
          theme_version: prevBinding?.theme_version ?? "1.0.0",
          schema_version: 1,
          overrides: prevBinding?.overrides ?? {},
          captured_at: new Date().toISOString(),
        });

        const baseOv = req.preserve_overrides !== false ? (prevBinding?.overrides ?? {}) : {};
        const mergedOv: ThemeUserOverrides = { ...baseOv, ...(req.overrides ?? {}) };
        const extraPages = req.seed_missing_templates
          ? templatePagesForManifest(manifest, existing.pages)
          : [];
        const nextPages = [...existing.pages, ...extraPages];
        const nextMicro = manifestToMicroThemeConfig(
          manifest,
          extractMicroThemeFromFiles(existing.files),
          mergedOv,
        );
        const updatedFiles = replaceOverlayFiles(
          existing.files,
          serializeMicroPagesFile(nextMicro, nextPages),
          buildMicroStylesCss(nextMicro),
        );
        const nextRecord: CmsAppRecord = {
          ...existing,
          files: updatedFiles,
          pages: nextPages,
          micro_revision: existing.micro_revision + 1,
          theme_binding: {
            theme_id: manifest.theme_id,
            theme_version: manifest.version,
            schema_version: manifest.schema_version,
            overrides: mergedOv,
            applied_at: new Date().toISOString(),
            rollback_history: history.slice(-10),
          },
          updated_at: new Date().toISOString(),
        };
        this.transport.simulator().cmsApps.set(key, nextRecord);
        return nextRecord;
      },
    );
  }

  async patchAppThemeOverrides(
    appId: string,
    patch: ThemeUserOverrides,
  ): Promise<CmsAppRecord> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/theme/overrides`,
      { method: "PATCH", body: JSON.stringify(patch) },
      () => {
        const key = `${tenantId}:${appId}`;
        const existing = this.transport.simulator().cmsApps.get(key);
        if (!existing) throw new Error(`CMS app '${appId}' not found`);
        const curId = existing.theme_binding?.theme_id ?? "velocity-launch";
        return this.applyAppTheme(appId, {
          theme_id: curId,
          overrides: patch,
          preserve_overrides: true,
        });
      },
    );
  }

  async rollbackAppTheme(appId: string, targetRevision?: number): Promise<CmsAppRecord> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/theme/rollback`,
      {
        method: "POST",
        body: JSON.stringify(
          targetRevision !== undefined ? { target_revision: targetRevision } : {},
        ),
      },
      () => {
        const key = `${tenantId}:${appId}`;
        const existing = this.transport.simulator().cmsApps.get(key);
        if (!existing || !existing.theme_binding?.rollback_history?.length) {
          throw new Error("No theme rollback checkpoint available");
        }
        const history = [...existing.theme_binding.rollback_history];
        const snap = history.pop()!;
        const manifest =
          BUILTIN_CMS_THEMES.find((t) => t.theme_id === snap.theme_id) ?? BUILTIN_CMS_THEMES[0];
        const nextMicro = manifestToMicroThemeConfig(
          manifest,
          extractMicroThemeFromFiles(existing.files),
          snap.overrides,
        );
        const updatedFiles = replaceOverlayFiles(
          existing.files,
          serializeMicroPagesFile(nextMicro, existing.pages),
          buildMicroStylesCss(nextMicro),
        );
        const restored: CmsAppRecord = {
          ...existing,
          files: updatedFiles,
          micro_revision: existing.micro_revision + 1,
          theme_binding: {
            theme_id: manifest.theme_id,
            theme_version: manifest.version,
            schema_version: manifest.schema_version,
            overrides: snap.overrides,
            applied_at: new Date().toISOString(),
            rollback_history: history,
          },
          updated_at: new Date().toISOString(),
        };
        this.transport.simulator().cmsApps.set(key, restored);
        return restored;
      },
    );
  }
}

/**
 * Refreshes standard generated `src/App.tsx` (importing `./micro/pages`) on theme mutations
 * while leaving custom user components untouched.
 */
export function upgradeStandardCmsAppTsxIfApplicable(files: AppFile[]): AppFile[] {
  const updatedAppSource = buildCmsAppTsxSource();
  return files.map((f) => {
    if (
      f.path === "src/App.tsx" &&
      !f.readOnly &&
      f.content.includes("./micro/pages")
    ) {
      return { ...f, content: updatedAppSource };
    }
    return f;
  });
}

function replaceOverlayFiles(files: AppFile[], pagesTs: string, stylesCss: string): AppFile[] {
  let seenPages = false;
  let seenCss = false;
  const next = upgradeStandardCmsAppTsxIfApplicable(files).map((f) => {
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
    next.push({ path: "src/micro/pages.ts", content: pagesTs, language: "tsx", layer: "micro-overlay" });
  }
  if (!seenCss) {
    next.push({ path: "src/styles.css", content: stylesCss, language: "css", layer: "react-client" });
  }
  return next;
}
