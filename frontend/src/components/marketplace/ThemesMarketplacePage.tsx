// [LAYER: UI]
import { useEffect, useMemo, useRef, useState } from "react";
import {
  Bookmark,
  Check,
  Columns2,
  Eye,
  Layers,
  Plus,
  Search,
  Sparkles,
  X,
} from "lucide-react";
import { Link, useLocation, useNavigate } from "react-router-dom";
import { useToast } from "@/components/ui/Toast";
import { CmsThemeCompareModal } from "@/components/workspace/CmsThemeCompareModal";
import {
  BUILTIN_CMS_THEMES,
  THEME_CATEGORY_LABELS,
  buildLocalMarketplaceOverview,
  filterSortAndPaginateThemes,
  type CmsThemeManifest,
  type ThemeCatalogFilterParams,
  type ThemeCommunitySummary,
  type ThemeMarketplaceOverview,
  type ThemePaginationMeta,
  type ThemeSortKey,
  type ThemeVoteKind,
} from "@/lib/cms-theme-catalog";
import type { GalxaiClient } from "@/lib/galxai-client";
import { extractMicroThemeFromFiles } from "@/lib/micro-cms-sync";
import {
  buildThemeCollectionsUrl,
  buildThemeDetailUrl,
  buildThemeDirectoryUrl,
  buildThemePreviewUrl,
  parseThemeQueryParams,
} from "@/lib/routes";
import { cn } from "@/lib/utils";
import type { BuilderApp } from "@/types/galxai";
import {
  ThemePaginationBar,
  ThemeRatingBadge,
  ThemeSocialBar,
  ThemeWireframeMini,
  emptyCommunitySummary,
} from "./ThemeCommunityWidgets";
import { ThemeSiteContextBar } from "./ThemeSiteContextBar";

export function ThemesMarketplacePage({
  client,
  apps = [],
  selectedAppId = "",
  onSelectTargetAppId,
  onOpenInStudio,
  onApplyThemeToApp,
  onCreateAppFromTheme,
}: {
  client: GalxaiClient;
  apps?: BuilderApp[];
  selectedAppId?: string;
  onSelectTargetAppId?: (appId: string) => void;
  onOpenInStudio?: (appId: string) => void;
  onApplyThemeToApp?: (
    appId: string,
    theme: CmsThemeManifest,
    seedMissing?: boolean,
  ) => Promise<boolean>;
  onCreateAppFromTheme?: (theme: CmsThemeManifest) => Promise<BuilderApp>;
}) {
  const location = useLocation();
  const navigate = useNavigate();
  const { toast } = useToast();
  const searchInputRef = useRef<HTMLInputElement>(null);
  const targetApp = apps.find((a) => a.id === selectedAppId) ?? apps[0] ?? null;
  const activeSiteThemeId = targetApp
    ? extractMicroThemeFromFiles(targetApp.files).themeId || ""
    : "";
  const [applyingId, setApplyingId] = useState<string | null>(null);

  const urlParams = useMemo(() => parseThemeQueryParams(location.search), [location.search]);
  const [searchDraft, setSearchDraft] = useState(urlParams.q ?? "");
  useEffect(() => {
    setSearchDraft(urlParams.q ?? "");
  }, [urlParams.q]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "/" && !e.metaKey && !e.ctrlKey && !e.altKey) {
        const tag = (e.target as HTMLElement | null)?.tagName;
        if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
        e.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const [overview, setOverview] = useState<ThemeMarketplaceOverview>(() =>
    buildLocalMarketplaceOverview(BUILTIN_CMS_THEMES),
  );
  const [themes, setThemes] = useState<CmsThemeManifest[]>(() =>
    filterSortAndPaginateThemes(BUILTIN_CMS_THEMES, { ...urlParams, per_page: urlParams.per_page ?? 12 }, {}, undefined, true).themes,
  );
  const [pagination, setPagination] = useState<ThemePaginationMeta>(() =>
    filterSortAndPaginateThemes(BUILTIN_CMS_THEMES, { ...urlParams, per_page: urlParams.per_page ?? 12 }, {}, undefined, true).pagination,
  );
  const [summaries, setSummaries] = useState<Record<string, ThemeCommunitySummary>>({});
  const [favCount, setFavCount] = useState(0);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [compareIds, setCompareIds] = useState<string[]>([]);
  const [showCompare, setShowCompare] = useState(false);

  const effectiveParams = useMemo<ThemeCatalogFilterParams>(
    () => ({
      ...urlParams,
      page: urlParams.page ?? 1,
      per_page: urlParams.per_page ?? 12,
    }),
    [urlParams],
  );

  const updateUrlParams = (patch: Partial<ThemeCatalogFilterParams>, resetPage = true) => {
    const next: ThemeCatalogFilterParams = {
      ...effectiveParams,
      ...patch,
      ...(resetPage ? { page: 1 } : {}),
    };
    navigate(buildThemeDirectoryUrl(next));
  };

  useEffect(() => {
    let alive = true;
    void (async () => {
      try {
        const [ov, res, favRes] = await Promise.all([
          client.themes.getMarketplaceOverview(),
          client.themes.listThemesPaginated(effectiveParams),
          client.themes.listFavoriteThemes().catch(() => ({ favorite_theme_ids: [], themes: [] })),
        ]);
        if (!alive) return;
        setOverview(ov);
        setThemes(res.themes);
        setPagination(res.pagination);
        setSummaries(res.community_summaries);
        setFavCount(favRes.favorite_theme_ids.length);
      } catch {
        // Fallback to local computation
      }
    })();
    return () => {
      alive = false;
    };
  }, [client, effectiveParams]);

  const handleVote = async (themeId: string, vote: ThemeVoteKind) => {
    setBusyId(themeId);
    try {
      const next = await client.themes.setThemeVote(themeId, vote);
      setSummaries((prev) => ({ ...prev, [themeId]: next }));
    } catch (err) {
      toast({
        title: "Vote not saved",
        description: err instanceof Error ? err.message : "Request failed",
        tone: "error",
      });
    } finally {
      setBusyId(null);
    }
  };

  const handleFavorite = async (themeId: string, favorited: boolean) => {
    setBusyId(themeId);
    try {
      const next = await client.themes.setThemeFavorite(themeId, favorited);
      setSummaries((prev) => ({ ...prev, [themeId]: next }));
      setFavCount((prev) => Math.max(0, prev + (favorited ? 1 : -1)));
      if (effectiveParams.favorites_only && !favorited) {
        setThemes((prev) => prev.filter((t) => t.theme_id !== themeId));
      }
    } catch (err) {
      toast({
        title: "Favorite not saved",
        description: err instanceof Error ? err.message : "Request failed",
        tone: "error",
      });
    } finally {
      setBusyId(null);
    }
  };

  const handleQuickUseTheme = async (theme: CmsThemeManifest) => {
    setApplyingId(theme.theme_id);
    try {
      if (targetApp && onApplyThemeToApp) {
        await onApplyThemeToApp(targetApp.id, theme, true);
        toast({ title: `Applied "${theme.name}" to ${targetApp.name}`, tone: "success" });
      } else if (onCreateAppFromTheme) {
        const created = await onCreateAppFromTheme(theme);
        onOpenInStudio?.(created.id);
      } else {
        navigate(buildThemeDetailUrl(theme.theme_id));
      }
    } finally {
      setApplyingId(null);
    }
  };

  const comparePair = useMemo(
    () =>
      compareIds
        .map((id) => themes.find((t) => t.theme_id === id) ?? BUILTIN_CMS_THEMES.find((t) => t.theme_id === id))
        .filter((t): t is CmsThemeManifest => Boolean(t)),
    [compareIds, themes],
  );

  const hasFilters = Boolean(
    urlParams.collection ||
      urlParams.category ||
      urlParams.genre ||
      urlParams.profession ||
      urlParams.surface ||
      urlParams.layout ||
      urlParams.font ||
      urlParams.component ||
      urlParams.favorites_only ||
      urlParams.q,
  );

  return (
    <div className="mx-auto max-w-7xl px-6 py-8 space-y-6">
      {/* Marketplace Hero Header */}
      <div className="rounded-2xl border border-border bg-gradient-to-br from-card via-card to-primary/5 p-6 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="space-y-1.5 max-w-2xl">
            <div className="inline-flex items-center gap-1.5 rounded-full border border-primary/30 bg-primary/10 px-2.5 py-0.5 text-[11px] font-medium text-primary">
              <Sparkles className="h-3 w-3" /> Official Microsite Theme Marketplace
            </div>
            <h1 className="text-2xl font-bold tracking-tight">
              Discover Production Themes by Genre & Profession
            </h1>
            <p className="text-sm text-muted-foreground">
              Browse {overview.total_themes} WCAG AA+ themes across {overview.genre_facets.length} genres,{" "}
              {overview.profession_facets.length}+ professions, and {overview.collections.length} curated collections.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => updateUrlParams({ favorites_only: !urlParams.favorites_only || undefined })}
              className={cn(
                "inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors",
                urlParams.favorites_only
                  ? "border-amber-500 bg-amber-500/15 text-amber-500"
                  : "border-border bg-background hover:bg-muted",
              )}
            >
              <Bookmark className={cn("h-3.5 w-3.5", urlParams.favorites_only && "fill-amber-400")} />
              Saved Favorites ({favCount})
            </button>
            <Link
              to={buildThemeCollectionsUrl()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-background px-3 py-1.5 text-xs font-medium hover:bg-muted"
            >
              <Layers className="h-3.5 w-3.5" /> Collections Directory
            </Link>
          </div>
        </div>

        {/* Search & Top Sort */}
        <form
          className="flex flex-wrap items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            updateUrlParams({ q: searchDraft.trim() || undefined });
          }}
        >
          <div className="relative flex-1 min-w-[220px]">
            <Search className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-muted-foreground" />
            <input
              ref={searchInputRef}
              type="search"
              value={searchDraft}
              onChange={(e) => setSearchDraft(e.target.value)}
              placeholder="Search genres, professions, layouts (press / to focus)..."
              aria-label="Search marketplace themes"
              className="h-9 w-full rounded-lg border border-border bg-background pl-9 pr-9 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            />
            <kbd className="pointer-events-none absolute right-2.5 top-2 hidden sm:inline-block rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">
              /
            </kbd>
          </div>
          <button
            type="submit"
            className="h-9 rounded-lg bg-primary px-4 text-xs font-medium text-primary-foreground hover:opacity-90"
          >
            Search
          </button>
          <select
            aria-label="Sort marketplace themes"
            value={urlParams.sort ?? "featured"}
            onChange={(e) => updateUrlParams({ sort: e.target.value as ThemeSortKey })}
            className="h-9 rounded-lg border border-border bg-background px-3 text-xs font-medium"
          >
            <option value="featured">Sort: Featured Picks</option>
            <option value="top_rated">Sort: Top Rated (Stars)</option>
            <option value="most_liked">Sort: Most Liked</option>
            <option value="popular">Sort: Popularity</option>
            <option value="contrast_desc">Sort: Highest Contrast</option>
            <option value="templates_desc">Sort: Most Starter Pages</option>
            <option value="newest">Sort: Newest Release</option>
            <option value="name_asc">Sort: Name (A–Z)</option>
          </select>
        </form>
      </div>

      {/* 10 Curated Collections Ribbon */}
      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
            Curated Collections ({overview.collections.length})
          </span>
          <Link to={buildThemeCollectionsUrl()} className="text-xs text-primary hover:underline">
            Explore all collections & professions →
          </Link>
        </div>
        <div className="flex gap-2 overflow-x-auto pb-1">
          {overview.collections.map((col) => {
            const active = urlParams.collection === col.collection_id;
            return (
              <button
                key={col.collection_id}
                type="button"
                onClick={() =>
                  updateUrlParams({ collection: active ? undefined : col.collection_id })
                }
                className={cn(
                  "shrink-0 rounded-xl border px-3 py-2 text-left transition-colors min-w-[185px] max-w-[220px]",
                  active
                    ? "border-primary bg-primary/10 text-foreground"
                    : "border-border bg-card hover:border-primary/40",
                )}
              >
                <div className="flex items-center justify-between gap-2 text-[10px] font-semibold text-primary">
                  <span>{col.badge}</span>
                  <span className="text-muted-foreground">{col.theme_ids.length}</span>
                </div>
                <div className="mt-0.5 text-xs font-medium truncate">{col.title}</div>
              </button>
            );
          })}
        </div>
      </div>

      {/* Category Pills & Facet Dropdowns */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={() => updateUrlParams({ category: undefined })}
            className={cn(
              "rounded-full border px-3 py-1 text-xs font-medium transition-colors",
              !urlParams.category
                ? "border-primary bg-primary text-primary-foreground"
                : "border-border bg-card text-muted-foreground hover:text-foreground",
            )}
          >
            All Categories ({overview.total_themes})
          </button>
          {overview.category_facets.map((cat) => {
            const active = urlParams.category === cat.key;
            return (
              <button
                key={cat.key}
                type="button"
                onClick={() => updateUrlParams({ category: active ? undefined : cat.key })}
                className={cn(
                  "rounded-full border px-3 py-1 text-xs font-medium transition-colors",
                  active
                    ? "border-primary bg-primary text-primary-foreground"
                    : "border-border bg-card text-muted-foreground hover:text-foreground",
                )}
              >
                {cat.label} ({cat.count})
              </button>
            );
          })}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            aria-label="Filter by genre"
            value={urlParams.genre ?? ""}
            onChange={(e) => updateUrlParams({ genre: e.target.value || undefined })}
            className="h-8 rounded-md border border-border bg-background px-2.5 text-xs"
          >
            <option value="">All Genres ({overview.genre_facets.length})</option>
            {overview.genre_facets.map((g) => (
              <option key={g.key} value={g.key}>
                {g.label}
              </option>
            ))}
          </select>

          <select
            aria-label="Filter by profession"
            value={urlParams.profession ?? ""}
            onChange={(e) => updateUrlParams({ profession: e.target.value || undefined })}
            className="h-8 rounded-md border border-border bg-background px-2.5 text-xs"
          >
            <option value="">All Professions</option>
            {overview.profession_facets.slice(0, 48).map((p) => (
              <option key={p.key} value={p.key}>
                {p.label}
              </option>
            ))}
          </select>

          <select
            aria-label="Filter by surface mode"
            value={urlParams.surface ?? ""}
            onChange={(e) => updateUrlParams({ surface: e.target.value || undefined })}
            className="h-8 rounded-md border border-border bg-background px-2.5 text-xs"
          >
            <option value="">All Surfaces</option>
            <option value="light">Light Surface</option>
            <option value="paper">Warm Paper Surface</option>
            <option value="dark">Dark Surface</option>
          </select>

          <select
            aria-label="Filter by layout"
            value={urlParams.layout ?? ""}
            onChange={(e) => updateUrlParams({ layout: e.target.value || undefined })}
            className="h-8 rounded-md border border-border bg-background px-2.5 text-xs"
          >
            <option value="">All Layouts</option>
            {overview.layout_facets.map((l) => (
              <option key={l.key} value={l.key}>
                {l.label} ({l.count})
              </option>
            ))}
          </select>

          <select
            aria-label="Filter by component"
            value={urlParams.component ?? ""}
            onChange={(e) => updateUrlParams({ component: e.target.value || undefined })}
            className="h-8 rounded-md border border-border bg-background px-2.5 text-xs"
          >
            <option value="">Any Component</option>
            {overview.component_facets.map((c) => (
              <option key={c.key} value={c.key}>
                {c.label} ({c.count})
              </option>
            ))}
          </select>

          {hasFilters && (
            <button
              type="button"
              onClick={() => navigate(buildThemeDirectoryUrl())}
              className="inline-flex h-8 items-center gap-1 rounded-md border border-border px-2.5 text-xs text-muted-foreground hover:text-foreground"
            >
              <X className="h-3.5 w-3.5" /> Reset All
            </button>
          )}
        </div>
      </div>

      {/* Target Site Context Bar */}
      <ThemeSiteContextBar
        apps={apps}
        selectedAppId={selectedAppId}
        onSelectAppId={(id) => onSelectTargetAppId?.(id)}
        onOpenInStudio={(id) => onOpenInStudio?.(id)}
      />

      {/* Compare Bar */}
      {comparePair.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-primary/40 bg-primary/5 px-4 py-2.5 text-xs">
          <div className="flex items-center gap-2">
            <Columns2 className="h-4 w-4 text-primary" />
            <span>
              Comparing{" "}
              <strong>{comparePair.map((t) => t.name).join(" vs ")}</strong> ({comparePair.length}/3)
            </span>
          </div>
          <div className="flex items-center gap-2">
            {comparePair.length >= 2 && (
              <button
                type="button"
                onClick={() => setShowCompare(true)}
                className="rounded-md bg-primary px-3 py-1 font-medium text-primary-foreground cursor-pointer"
              >
                Open Side-by-Side Compare
              </button>
            )}
            <button
              type="button"
              onClick={() => setCompareIds([])}
              className="rounded-md border border-border px-2 py-1 text-muted-foreground hover:text-foreground cursor-pointer"
            >
              Clear
            </button>
          </div>
        </div>
      )}

      {/* Results Grid */}
      {themes.length === 0 ? (
        <div className="rounded-xl border border-dashed border-border p-12 text-center space-y-2">
          <p className="text-sm font-medium">No marketplace themes matched your active filters.</p>
          <p className="text-xs text-muted-foreground">
            Try clearing a genre, profession, or saved-favorites filter.
          </p>
          <button
            type="button"
            onClick={() => navigate(buildThemeDirectoryUrl())}
            className="mt-2 inline-flex rounded-md bg-primary px-3 py-1.5 text-xs font-medium text-primary-foreground"
          >
            Reset Marketplace Filters
          </button>
        </div>
      ) : (
        <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
          {themes.map((theme) => {
            const sum = summaries[theme.theme_id] ?? emptyCommunitySummary(theme.theme_id);
            const isCompared = compareIds.includes(theme.theme_id);
            const isActiveOnSite = activeSiteThemeId === theme.theme_id;
            return (
              <article
                key={theme.theme_id}
                className={cn(
                  "flex flex-col justify-between rounded-xl border bg-card p-4 shadow-sm hover:border-primary/40 transition-colors",
                  isActiveOnSite ? "border-emerald-500/60" : "border-border",
                )}
              >
                <div>
                  <Link to={buildThemeDetailUrl(theme.theme_id)} className="block">
                    <ThemeWireframeMini theme={theme} />
                  </Link>

                  <div className="mt-3 flex items-start justify-between gap-2">
                    <div>
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Link
                          to={buildThemeDetailUrl(theme.theme_id)}
                          className="text-base font-semibold hover:underline"
                        >
                          {theme.name}
                        </Link>
                        {isActiveOnSite && (
                          <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold text-emerald-500">
                            Active on Site
                          </span>
                        )}
                      </div>
                      <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px] text-muted-foreground">
                        <span>{THEME_CATEGORY_LABELS[theme.category]}</span>
                        <span>·</span>
                        <span>{(theme.marketplace.contrast_ratio_milli / 1000).toFixed(1)}:1 WCAG</span>
                      </div>
                    </div>
                    <ThemeRatingBadge
                      avgRatingMilli={sum.avg_rating_milli}
                      reviewCount={sum.review_count}
                      compact
                    />
                  </div>

                  <p className="mt-2 line-clamp-2 text-xs text-muted-foreground">{theme.tagline}</p>

                  <div className="mt-2.5 flex flex-wrap gap-1">
                    {theme.marketplace.professions.slice(0, 3).map((prof) => (
                      <button
                        key={prof}
                        type="button"
                        onClick={() => updateUrlParams({ profession: prof })}
                        className="rounded bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground hover:text-foreground"
                      >
                        {prof}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="mt-4 space-y-2.5 pt-3 border-t border-border/60">
                  <div className="flex items-center justify-between gap-2">
                    <ThemeSocialBar
                      summary={sum}
                      busy={busyId === theme.theme_id}
                      onVote={(v) => void handleVote(theme.theme_id, v)}
                      onToggleFavorite={(fav) => void handleFavorite(theme.theme_id, fav)}
                    />
                    <button
                      type="button"
                      onClick={() =>
                        setCompareIds((prev) =>
                          prev.includes(theme.theme_id)
                            ? prev.filter((id) => id !== theme.theme_id)
                            : [...prev.slice(-2), theme.theme_id],
                        )
                      }
                      className={cn(
                        "rounded-md border px-2 py-1 text-[11px] font-medium transition-colors cursor-pointer",
                        isCompared
                          ? "border-primary bg-primary/10 text-primary"
                          : "border-border text-muted-foreground hover:text-foreground",
                      )}
                    >
                      {isCompared ? "Selected" : "Compare"}
                    </button>
                  </div>

                  <div className="grid grid-cols-3 gap-1.5">
                    <Link
                      to={buildThemeDetailUrl(theme.theme_id)}
                      className="inline-flex items-center justify-center gap-1 rounded-lg border border-border px-2 py-1.5 text-xs font-medium hover:bg-muted"
                    >
                      Details
                    </Link>
                    <Link
                      to={buildThemePreviewUrl(theme.theme_id)}
                      className="inline-flex items-center justify-center gap-1 rounded-lg bg-primary px-2 py-1.5 text-xs font-medium text-primary-foreground hover:opacity-90"
                    >
                      <Eye className="h-3.5 w-3.5" /> Demo
                    </Link>
                    <button
                      type="button"
                      disabled={applyingId === theme.theme_id}
                      onClick={() => void handleQuickUseTheme(theme)}
                      className="inline-flex items-center justify-center gap-1 rounded-lg bg-emerald-600 px-2 py-1.5 text-xs font-medium text-white hover:bg-emerald-500 disabled:opacity-50 cursor-pointer"
                    >
                      {targetApp ? <Check className="h-3.5 w-3.5" /> : <Plus className="h-3.5 w-3.5" />}
                      <span>{applyingId === theme.theme_id ? "…" : targetApp ? "Apply" : "Start"}</span>
                    </button>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}

      <ThemePaginationBar
        pagination={pagination}
        onPageChange={(p) => updateUrlParams({ page: p }, false)}
        onPerPageChange={(pp) => updateUrlParams({ per_page: pp, page: 1 }, false)}
      />

      {showCompare && comparePair.length >= 2 && (
        <CmsThemeCompareModal
          themes={comparePair}
          activeThemeId={activeSiteThemeId}
          onClose={() => setShowCompare(false)}
          onPreview={(t) => {
            setShowCompare(false);
            navigate(buildThemePreviewUrl(t.theme_id));
          }}
          onApply={(t) => {
            setShowCompare(false);
            void handleQuickUseTheme(t);
          }}
          onRemove={(id) => {
            setCompareIds((prev) => prev.filter((item) => item !== id));
          }}
        />
      )}
    </div>
  );
}
