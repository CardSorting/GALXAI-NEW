// [LAYER: UI]
import { useEffect, useMemo, useState } from "react";
import {
  Bookmark,
  Columns2,
  ExternalLink,
  RotateCcw,
  RotateCw,
  Search,
  Sliders,
  Sparkles,
} from "lucide-react";
import { Link } from "react-router-dom";
import { ThemePaginationBar } from "@/components/marketplace/ThemeCommunityWidgets";
import { CmsThemeCompareModal } from "@/components/workspace/CmsThemeCompareModal";
import { CmsThemeGalleryCard } from "@/components/workspace/CmsThemeGalleryCard";
import { CmsThemePreviewModal } from "@/components/workspace/CmsThemePreviewModal";
import {
  BUILTIN_CMS_THEMES,
  THEME_CATEGORY_LABELS,
  buildLocalMarketplaceOverview,
  filterSortAndPaginateThemes,
  recommendBuiltinThemesLocal,
  type CmsThemeManifest,
  type ThemeCatalogFilterParams,
  type ThemeCategory,
  type ThemeCommunitySummary,
  type ThemeMarketplaceOverview,
  type ThemeRecommendation,
  type ThemeVoteKind,
} from "@/lib/cms-theme-catalog";
import { GalxaiClient } from "@/lib/galxai-client";
import type { MicroThemeConfig } from "@/lib/micro-cms-sync";
import { APP_ROUTES } from "@/lib/routes";
import { cn } from "@/lib/utils";
import { loadInitialSettings } from "@/lib/workspace-storage";
import type { AppFile, CmsPageOverlay } from "@/types/galxai";

interface CmsThemeGalleryProps {
  appId: string;
  files: AppFile[];
  pages: CmsPageOverlay[];
  currentTheme: MicroThemeConfig;
  onApplyTheme: (theme: CmsThemeManifest, seedMissingTemplates: boolean) => void;
  onRollbackTheme: (restoredManifest: CmsThemeManifest) => void;
  onOpenCustomize: () => void;
}

const SURFACE_FILTERS = ["all", "light", "paper", "dark"] as const;
const SORT_OPTIONS: Array<{ value: NonNullable<ThemeCatalogFilterParams["sort"]>; label: string }> = [
  { value: "featured", label: "Featured" },
  { value: "top_rated", label: "Top Rated (Stars)" },
  { value: "most_liked", label: "Most Liked" },
  { value: "popular", label: "Most Popular" },
  { value: "contrast_desc", label: "Highest WCAG Contrast" },
  { value: "templates_desc", label: "Most Page Templates" },
  { value: "newest", label: "Newest Release" },
  { value: "name_asc", label: "Alphabetical (A–Z)" },
];

export function CmsThemeGallery({
  appId,
  files,
  pages,
  currentTheme,
  onApplyTheme,
  onRollbackTheme,
  onOpenCustomize,
}: CmsThemeGalleryProps) {
  const [themes, setThemes] = useState<CmsThemeManifest[]>(BUILTIN_CMS_THEMES);
  const [overview, setOverview] = useState<ThemeMarketplaceOverview>(() =>
    buildLocalMarketplaceOverview(BUILTIN_CMS_THEMES),
  );
  const [category, setCategory] = useState<"all" | ThemeCategory>("all");
  const [collection, setCollection] = useState<string>("all");
  const [profession, setProfession] = useState<string>("all");
  const [layout, setLayout] = useState<string>("all");
  const [surface, setSurface] = useState<(typeof SURFACE_FILTERS)[number]>("all");
  const [sortBy, setSortBy] = useState<NonNullable<ThemeCatalogFilterParams["sort"]>>("featured");
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [page, setPage] = useState(1);
  const [query, setQuery] = useState("");
  const [summaries, setSummaries] = useState<Record<string, ThemeCommunitySummary>>({});
  const [previewTheme, setPreviewTheme] = useState<CmsThemeManifest | null>(null);
  const [compareIds, setCompareIds] = useState<string[]>([]);
  const [compareOpen, setCompareOpen] = useState(false);
  const [recommendations, setRecommendations] = useState<ThemeRecommendation[]>(() =>
    recommendBuiltinThemesLocal(pages).slice(0, 3),
  );
  const [rollbackHistory, setRollbackHistory] = useState<
    Array<{ revision: number; theme_id: string }>
  >([]);
  const [selectedRollbackRev, setSelectedRollbackRev] = useState<string>("latest");
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const canRollback = rollbackHistory.length > 0;

  const activeThemeId = currentTheme.themeId || "velocity-launch";
  const activeManifest = useMemo(
    () =>
      themes.find((t) => t.theme_id === activeThemeId) ??
      BUILTIN_CMS_THEMES.find((t) => t.theme_id === "velocity-launch") ??
      BUILTIN_CMS_THEMES[0],
    [themes, activeThemeId],
  );

  useEffect(() => {
    let cancelled = false;
    const client = new GalxaiClient(loadInitialSettings());
    void client.themes
      .listThemesPaginated()
      .then((res) => {
        if (!cancelled && res.themes.length > 0) {
          setThemes(res.themes);
          setOverview(buildLocalMarketplaceOverview(res.themes));
          setSummaries(res.community_summaries);
        }
      })
      .catch(() => {});
    void client.themes
      .getMarketplaceOverview()
      .then((ov) => {
        if (!cancelled && ov.collections.length > 0) setOverview(ov);
      })
      .catch(() => {});
    void client.themes
      .recommendThemes({
        app_id: appId || undefined,
        preferred_category: category === "all" ? undefined : category,
        preferred_profession: profession === "all" ? undefined : profession,
        similar_to_theme_id: activeThemeId,
        pages,
        limit: 3,
      })
      .then((recs) => {
        if (!cancelled && recs.length > 0) setRecommendations(recs);
      })
      .catch(() => {
        if (!cancelled) {
          setRecommendations(
            recommendBuiltinThemesLocal(pages, activeThemeId, category, profession).slice(0, 3),
          );
        }
      });
    if (appId) {
      void client.themes
        .getAppThemeState(appId)
        .then((st) => {
          if (!cancelled) {
            setRollbackHistory(
              (st.active_binding.rollback_history ?? []).map((h) => ({
                revision: h.revision,
                theme_id: h.theme_id,
              })),
            );
          }
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
    };
  }, [appId, activeThemeId, category, profession, pages]);

  const { themes: paginatedThemes, pagination } = useMemo(
    () =>
      filterSortAndPaginateThemes(
        themes,
        {
          category,
          collection,
          profession,
          layout,
          surface,
          sort: sortBy,
          q: query,
          favorites_only: favoritesOnly,
          page,
          per_page: 8,
        },
        summaries,
        undefined,
        true,
      ),
    [themes, category, collection, profession, layout, surface, sortBy, query, favoritesOnly, page, summaries],
  );
  const filtered = paginatedThemes;

  useEffect(() => {
    setPage(1);
  }, [category, collection, profession, layout, surface, sortBy, query, favoritesOnly]);

  const hasActiveFilters =
    category !== "all" ||
    collection !== "all" ||
    profession !== "all" ||
    layout !== "all" ||
    surface !== "all" ||
    favoritesOnly ||
    sortBy !== "featured" ||
    query.trim().length > 0;

  const resetFilters = () => {
    setCategory("all");
    setCollection("all");
    setProfession("all");
    setLayout("all");
    setSurface("all");
    setFavoritesOnly(false);
    setPage(1);
    setSortBy("featured");
    setQuery("");
  };

  const handleVote = async (themeId: string, vote: ThemeVoteKind) => {
    const client = new GalxaiClient(loadInitialSettings());
    const next = await client.themes.setThemeVote(themeId, vote);
    setSummaries((prev) => ({ ...prev, [themeId]: next }));
  };

  const handleFavorite = async (themeId: string, favorited: boolean) => {
    const client = new GalxaiClient(loadInitialSettings());
    const next = await client.themes.setThemeFavorite(themeId, favorited);
    setSummaries((prev) => ({ ...prev, [themeId]: next }));
  };

  const toggleCompare = (themeId: string) => {
    setCompareIds((prev) => {
      if (prev.includes(themeId)) return prev.filter((id) => id !== themeId);
      if (prev.length >= 3) return [...prev.slice(1), themeId];
      return [...prev, themeId];
    });
  };

  const compareThemes = useMemo(
    () =>
      compareIds
        .map((id) => themes.find((t) => t.theme_id === id))
        .filter((t): t is CmsThemeManifest => Boolean(t)),
    [compareIds, themes],
  );

  const handleApply = async (theme: CmsThemeManifest, seedMissing: boolean) => {
    onApplyTheme(theme, seedMissing);
    setPreviewTheme(null);
    setStatusMessage(`Applied "${theme.name}" while preserving all ${pages.length} existing page(s).`);
    if (appId) {
      try {
        const client = new GalxaiClient(loadInitialSettings());
        const updated = await client.themes.applyAppTheme(appId, {
          theme_id: theme.theme_id,
          version: theme.version,
          preserve_overrides: true,
          seed_missing_templates: seedMissing,
        });
        setRollbackHistory(
          (updated.theme_binding?.rollback_history ?? []).map((h) => ({
            revision: h.revision,
            theme_id: h.theme_id,
          })),
        );
        setSelectedRollbackRev("latest");
      } catch {
        setRollbackHistory((prev) => [...prev, { revision: prev.length + 1, theme_id: activeThemeId }]);
      }
    }
  };

  const handleRollback = async () => {
    if (!appId) return;
    try {
      const targetRevision =
        selectedRollbackRev !== "latest" ? Number(selectedRollbackRev) : undefined;
      const client = new GalxaiClient(loadInitialSettings());
      const restored = await client.themes.rollbackAppTheme(appId, targetRevision);
      const nextId = restored.theme_binding?.theme_id ?? activeThemeId;
      const found = themes.find((t) => t.theme_id === nextId) ?? BUILTIN_CMS_THEMES[0];
      onRollbackTheme(found);
      setRollbackHistory(
        (restored.theme_binding?.rollback_history ?? []).map((h) => ({
          revision: h.revision,
          theme_id: h.theme_id,
        })),
      );
      setSelectedRollbackRev("latest");
      setStatusMessage(`Rolled back visual theme to "${found.name}" with content preserved.`);
    } catch {
      setStatusMessage("No prior saved theme checkpoint found on server yet.");
    }
  };

  return (
    <div className="flex-1 min-h-0 overflow-y-auto p-4 space-y-5">
      {/* Active Theme Banner */}
      <div className="rounded-xl border border-primary/30 bg-primary/5 p-3.5 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          <div
            className="h-10 w-10 rounded-lg border border-black/15 shrink-0 flex items-center justify-center text-xs font-bold"
            style={{
              backgroundColor: activeManifest.palette.bg,
              color: activeManifest.palette.text,
              borderColor: activeManifest.palette.accent_solid,
            }}
          >
            Aa
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2 flex-wrap">
              <span className="text-[10px] font-semibold uppercase tracking-wider text-primary">
                Active Theme
              </span>
              <span className="text-xs font-semibold text-foreground">{activeManifest.name}</span>
              <span className="font-mono text-[10px] text-muted-foreground">
                v{currentTheme.themeVersion || activeManifest.version}
              </span>
            </div>
            <p className="text-[11px] text-muted-foreground truncate">
              {THEME_CATEGORY_LABELS[activeManifest.category]} · {activeManifest.visual.layout_mode} layout · Content remains separated from presentation
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {canRollback && (
            <div className="inline-flex items-center rounded-lg border border-border bg-card overflow-hidden">
              {rollbackHistory.length > 1 && (
                <select
                  aria-label="Rollback checkpoint"
                  value={selectedRollbackRev}
                  onChange={(e) => setSelectedRollbackRev(e.target.value)}
                  className="bg-transparent px-2 py-1.5 text-[11px] text-muted-foreground border-r border-border focus:outline-none cursor-pointer"
                >
                  <option value="latest">Previous ({rollbackHistory[rollbackHistory.length - 1]?.theme_id})</option>
                  {[...rollbackHistory].reverse().map((cp) => (
                    <option key={cp.revision} value={String(cp.revision)}>
                      rev {cp.revision}: {cp.theme_id}
                    </option>
                  ))}
                </select>
              )}
              <button
                type="button"
                onClick={() => void handleRollback()}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 text-[11px] font-medium text-foreground hover:bg-muted/60 cursor-pointer"
              >
                <RotateCcw className="h-3 w-3" />
                <span>Rollback</span>
              </button>
            </div>
          )}
          <button
            type="button"
            onClick={() => setFavoritesOnly((prev) => !prev)}
            className={cn(
              "inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-[11px] font-medium cursor-pointer",
              favoritesOnly
                ? "border-amber-500 bg-amber-500/15 text-amber-500"
                : "border-border bg-card text-foreground hover:border-primary/40",
            )}
          >
            <Bookmark className={cn("h-3 w-3", favoritesOnly && "fill-amber-400")} />
            <span>Saved</span>
          </button>
          <Link
            to={APP_ROUTES.themes}
            className="inline-flex items-center gap-1 rounded-lg border border-border bg-card px-2.5 py-1.5 text-[11px] font-medium text-foreground hover:border-primary/40"
          >
            <ExternalLink className="h-3 w-3" />
            <span>Full Marketplace</span>
          </Link>
          <button
            type="button"
            onClick={onOpenCustomize}
            className="inline-flex items-center gap-1 rounded-lg border border-border bg-card px-2.5 py-1.5 text-[11px] font-medium text-foreground hover:border-primary/40 cursor-pointer"
          >
            <Sliders className="h-3 w-3" />
            <span>Customize Tokens</span>
          </button>
        </div>
      </div>

      {statusMessage && (
        <div role="status" className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-800 dark:text-emerald-200">
          {statusMessage}
        </div>
      )}

      {/* Curated Marketplace Collections Shelf */}
      <div className="space-y-2">
        <div className="flex items-center justify-between gap-2">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
            Curated Marketplace Collections
          </div>
          <span className="text-[11px] text-muted-foreground">
            Showing {filtered.length} of {themes.length} themes
          </span>
        </div>
        <div className="flex gap-2 overflow-x-auto pb-1">
          <button
            type="button"
            aria-pressed={collection === "all"}
            onClick={() => setCollection("all")}
            className={cn(
              "shrink-0 rounded-xl border px-3 py-2 text-left transition-colors cursor-pointer min-w-[140px]",
              collection === "all"
                ? "border-primary bg-primary/10 text-primary"
                : "border-border bg-card text-foreground hover:border-primary/40",
            )}
          >
            <div className="text-xs font-semibold">All Collections</div>
            <div className="text-[10px] text-muted-foreground">{themes.length} marketplace themes</div>
          </button>
          {overview.collections.map((col) => {
            const active = collection === col.collection_id;
            return (
              <button
                key={col.collection_id}
                type="button"
                aria-pressed={active}
                onClick={() => setCollection(active ? "all" : col.collection_id)}
                className={cn(
                  "shrink-0 rounded-xl border px-3 py-2 text-left transition-colors cursor-pointer max-w-[230px]",
                  active
                    ? "border-primary bg-primary/10"
                    : "border-border bg-card hover:border-primary/40",
                )}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-semibold text-foreground truncate">{col.title}</span>
                  <span className="rounded bg-muted px-1.5 py-0.5 font-mono text-[9px] text-muted-foreground">
                    {col.theme_ids.length}
                  </span>
                </div>
                <div className="mt-0.5 text-[10px] text-muted-foreground truncate">{col.subtitle}</div>
              </button>
            );
          })}
        </div>
      </div>

      {/* Multi-Faceted Marketplace Search, Facets & Sort Toolbar */}
      <div className="space-y-2.5 rounded-xl border border-border bg-card/60 p-3">
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative flex-1 min-w-[200px]">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-muted-foreground" />
            <input
              type="search"
              aria-label="Search themes by style, industry, profession, or layout"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search themes, genres, or professions (e.g. Bistro, Law Firm, Docs, Dark)…"
              className="w-full rounded-lg border border-border bg-background pl-8 pr-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
            />
          </div>

          <select
            aria-label="Filter by profession or vertical"
            value={profession}
            onChange={(e) => setProfession(e.target.value)}
            className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none cursor-pointer"
          >
            <option value="all">All Professions</option>
            {overview.profession_facets.map((pf) => (
              <option key={pf.key} value={pf.key}>
                {pf.label} ({pf.count})
              </option>
            ))}
          </select>

          <select
            aria-label="Filter by layout structure"
            value={layout}
            onChange={(e) => setLayout(e.target.value)}
            className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none cursor-pointer"
          >
            <option value="all">All Layouts</option>
            {overview.layout_facets.map((lf) => (
              <option key={lf.key} value={lf.key}>
                {lf.label} ({lf.count})
              </option>
            ))}
          </select>

          <select
            aria-label="Sort marketplace themes"
            value={sortBy}
            onChange={(e) => setSortBy(e.target.value as NonNullable<ThemeCatalogFilterParams["sort"]>)}
            className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none cursor-pointer"
          >
            {SORT_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                Sort: {opt.label}
              </option>
            ))}
          </select>

          <div className="flex items-center gap-1 rounded-lg border border-border bg-background p-0.5">
            {SURFACE_FILTERS.map((sf) => (
              <button
                key={sf}
                type="button"
                aria-pressed={surface === sf}
                onClick={() => setSurface(sf)}
                className={cn(
                  "rounded-md px-2 py-1 text-[11px] font-medium capitalize cursor-pointer",
                  surface === sf
                    ? "bg-primary/15 text-primary"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {sf}
              </button>
            ))}
          </div>

          {hasActiveFilters && (
            <button
              type="button"
              onClick={resetFilters}
              className="inline-flex items-center gap-1 rounded-lg border border-border bg-background px-2.5 py-1.5 text-[11px] font-medium text-muted-foreground hover:text-foreground cursor-pointer"
            >
              <RotateCw className="h-3 w-3" />
              <span>Reset</span>
            </button>
          )}
        </div>

        <div className="flex flex-wrap gap-1.5">
          <button
            type="button"
            aria-pressed={category === "all"}
            onClick={() => setCategory("all")}
            className={cn(
              "rounded-full border px-2.5 py-1 text-[11px] font-medium cursor-pointer",
              category === "all"
                ? "border-primary bg-primary/10 text-primary"
                : "border-border bg-background text-muted-foreground hover:text-foreground",
            )}
          >
            All Categories ({themes.length})
          </button>
          {(Object.keys(THEME_CATEGORY_LABELS) as ThemeCategory[]).map((cat) => {
            const count = themes.filter((t) => t.category === cat).length;
            return (
              <button
                key={cat}
                type="button"
                aria-pressed={category === cat}
                onClick={() => setCategory(cat)}
                className={cn(
                  "rounded-full border px-2.5 py-1 text-[11px] font-medium cursor-pointer",
                  category === cat
                    ? "border-primary bg-primary/10 text-primary"
                    : "border-border bg-background text-muted-foreground hover:text-foreground",
                )}
              >
                {THEME_CATEGORY_LABELS[cat]} ({count})
              </button>
            );
          })}
        </div>
      </div>

      {/* ML Recommendations Strip */}
      {recommendations.length > 0 && !query.trim() && collection === "all" && (
        <div className="space-y-2">
          <div className="flex items-center gap-1.5 text-[11px] font-semibold text-foreground">
            <Sparkles className="h-3.5 w-3.5 text-primary" />
            <span>Recommended for Your Microsite</span>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5">
            {recommendations.map((rec) => {
              const target = themes.find((t) => t.theme_id === rec.theme_id);
              if (!target) return null;
              return (
                <button
                  key={rec.theme_id}
                  type="button"
                  onClick={() => setPreviewTheme(target)}
                  className="rounded-xl border border-border bg-card p-2.5 text-left hover:border-primary/50 transition-colors cursor-pointer space-y-1"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-foreground truncate">{rec.name}</span>
                    <span className="rounded bg-primary/10 px-1.5 py-0.5 font-mono text-[10px] text-primary">
                      {Math.round(rec.score_milli / 10)}% fit
                    </span>
                  </div>
                  <div className="text-[10px] text-muted-foreground truncate">
                    {rec.reasons[0] || rec.style_cluster}
                  </div>
                </button>
              );
            })}
          </div>
        </div>
      )}

      {/* Compare Tray Banner */}
      {compareThemes.length > 0 && (
        <div className="sticky top-0 z-10 rounded-xl border border-primary/40 bg-card/95 backdrop-blur-xs px-3.5 py-2.5 flex flex-wrap items-center justify-between gap-2 shadow-sm">
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <Columns2 className="h-3.5 w-3.5 text-primary" />
            <span className="font-semibold text-foreground">
              Compare ({compareThemes.length}/3):
            </span>
            {compareThemes.map((ct) => (
              <span
                key={ct.theme_id}
                className="rounded-full border border-border bg-background px-2 py-0.5 text-[11px]"
              >
                {ct.name}
              </span>
            ))}
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setCompareIds([])}
              className="rounded-lg border border-border px-2.5 py-1 text-[11px] text-muted-foreground hover:text-foreground cursor-pointer"
            >
              Clear
            </button>
            <button
              type="button"
              onClick={() => setCompareOpen(true)}
              className="rounded-lg bg-primary px-3 py-1 text-[11px] font-semibold text-primary-foreground hover:opacity-90 cursor-pointer"
            >
              Compare Side by Side
            </button>
          </div>
        </div>
      )}

      {/* Marketplace Theme Cards */}
      {filtered.length === 0 ? (
        <div className="rounded-xl border border-dashed border-border p-8 text-center space-y-2">
          <div className="text-sm font-medium text-foreground">
            No marketplace themes match the current filters
          </div>
          <p className="text-xs text-muted-foreground">
            Try clearing the profession, layout, or surface constraint to browse all {themes.length} curated themes.
          </p>
          <button
            type="button"
            onClick={resetFilters}
            className="inline-flex items-center gap-1 rounded-lg bg-primary px-3 py-1.5 text-xs font-semibold text-primary-foreground cursor-pointer"
          >
            <RotateCw className="h-3 w-3" />
            <span>Reset Filters</span>
          </button>
        </div>
      ) : (
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
            {filtered.map((theme) => (
              <CmsThemeGalleryCard
                key={theme.theme_id}
                theme={theme}
                isCurrent={theme.theme_id === activeThemeId}
                inCompare={compareIds.includes(theme.theme_id)}
                summary={summaries[theme.theme_id]}
                onSelectProfession={setProfession}
                onPreview={setPreviewTheme}
                onToggleCompare={toggleCompare}
                onApply={(t) => void handleApply(t, false)}
                onVote={(id, v) => void handleVote(id, v)}
                onToggleFavorite={(id, fav) => void handleFavorite(id, fav)}
              />
            ))}
          </div>
          <ThemePaginationBar
            pagination={pagination}
            onPageChange={setPage}
          />
        </div>
      )}

      <CmsThemePreviewModal
        theme={previewTheme}
        allThemes={themes}
        isActiveTheme={previewTheme?.theme_id === activeThemeId}
        files={files}
        sitePages={pages}
        currentMicroTheme={currentTheme}
        onClose={() => setPreviewTheme(null)}
        onSelectTheme={(nextTheme) => setPreviewTheme(nextTheme)}
        onApply={(t, seed) => void handleApply(t, seed)}
      />

      <CmsThemeCompareModal
        themes={compareOpen ? compareThemes : []}
        activeThemeId={activeThemeId}
        onClose={() => setCompareOpen(false)}
        onPreview={(t) => {
          setCompareOpen(false);
          setPreviewTheme(t);
        }}
        onApply={(t) => {
          setCompareOpen(false);
          void handleApply(t, false);
        }}
        onRemove={(id) => {
          setCompareIds((prev) => prev.filter((item) => item !== id));
        }}
      />
    </div>
  );
}
