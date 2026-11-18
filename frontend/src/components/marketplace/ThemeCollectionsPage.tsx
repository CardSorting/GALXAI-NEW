// [LAYER: UI]
import { useEffect, useMemo, useState } from "react";
import { ArrowLeft, ArrowRight, Check, Eye, Layers, Plus, Sparkles } from "lucide-react";
import { Link } from "react-router-dom";
import { useToast } from "@/components/ui/Toast";
import {
  BUILTIN_CMS_THEMES,
  THEME_CATEGORY_LABELS,
  buildLocalMarketplaceOverview,
  themeBelongsToCollection,
  type CmsThemeManifest,
  type ThemeCommunitySummary,
  type ThemeMarketplaceOverview,
  type ThemeVoteKind,
} from "@/lib/cms-theme-catalog";
import type { GalxaiClient } from "@/lib/galxai-client";
import { extractMicroThemeFromFiles } from "@/lib/micro-cms-sync";
import {
  buildThemeCollectionsUrl,
  buildThemeDetailUrl,
  buildThemeDirectoryUrl,
  buildThemePreviewUrl,
} from "@/lib/routes";
import type { BuilderApp } from "@/types/galxai";
import {
  ThemeRatingBadge,
  ThemeSocialBar,
  ThemeWireframeMini,
  emptyCommunitySummary,
} from "./ThemeCommunityWidgets";
import { ThemeSiteContextBar } from "./ThemeSiteContextBar";

export function ThemeCollectionsPage({
  collectionId,
  client,
  apps = [],
  selectedAppId = "",
  onSelectTargetAppId,
  onOpenInStudio,
  onApplyThemeToApp,
  onCreateAppFromTheme,
}: {
  collectionId?: string;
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
  const { toast } = useToast();
  const [themes, setThemes] = useState<CmsThemeManifest[]>(BUILTIN_CMS_THEMES);
  const [overview, setOverview] = useState<ThemeMarketplaceOverview>(() =>
    buildLocalMarketplaceOverview(BUILTIN_CMS_THEMES),
  );
  const [summaries, setSummaries] = useState<Record<string, ThemeCommunitySummary>>({});
  const [busyId, setBusyId] = useState<string | null>(null);
  const [applyingId, setApplyingId] = useState<string | null>(null);
  const targetApp = apps.find((a) => a.id === selectedAppId) ?? apps[0] ?? null;
  const activeSiteThemeId = targetApp
    ? extractMicroThemeFromFiles(targetApp.files).themeId || ""
    : "";

  const handleQuickUseTheme = async (theme: CmsThemeManifest) => {
    setApplyingId(theme.theme_id);
    try {
      if (targetApp && onApplyThemeToApp) {
        await onApplyThemeToApp(targetApp.id, theme, true);
        toast({ title: `Applied "${theme.name}" to ${targetApp.name}`, tone: "success" });
      } else if (onCreateAppFromTheme) {
        const created = await onCreateAppFromTheme(theme);
        onOpenInStudio?.(created.id);
      }
    } finally {
      setApplyingId(null);
    }
  };

  useEffect(() => {
    let alive = true;
    void (async () => {
      try {
        const [ov, listRes] = await Promise.all([
          client.themes.getMarketplaceOverview(),
          client.themes.listThemesPaginated({}),
        ]);
        if (!alive) return;
        setOverview(ov);
        setThemes(listRes.themes);
        setSummaries(listRes.community_summaries);
      } catch {
        // Keep local catalog fallback
      }
    })();
    return () => {
      alive = false;
    };
  }, [client]);

  const activeCollection = useMemo(
    () => overview.collections.find((c) => c.collection_id === collectionId) ?? null,
    [overview.collections, collectionId],
  );

  const collectionThemes = useMemo(() => {
    if (!activeCollection) return [];
    const idSet = new Set(activeCollection.theme_ids);
    return themes.filter(
      (t) =>
        idSet.has(t.theme_id) ||
        themeBelongsToCollection(t, activeCollection.collection_id, activeCollection.badge),
    );
  }, [themes, activeCollection]);

  const handleVote = async (themeId: string, vote: ThemeVoteKind) => {
    setBusyId(themeId);
    try {
      const next = await client.themes.setThemeVote(themeId, vote);
      setSummaries((prev) => ({ ...prev, [themeId]: next }));
    } finally {
      setBusyId(null);
    }
  };

  const handleFavorite = async (themeId: string, favorited: boolean) => {
    setBusyId(themeId);
    try {
      const next = await client.themes.setThemeFavorite(themeId, favorited);
      setSummaries((prev) => ({ ...prev, [themeId]: next }));
    } finally {
      setBusyId(null);
    }
  };

  if (collectionId && activeCollection) {
    return (
      <div className="mx-auto max-w-7xl px-6 py-8 space-y-6">
        <ThemeSiteContextBar
          apps={apps}
          selectedAppId={selectedAppId}
          onSelectAppId={(id) => onSelectTargetAppId?.(id)}
          onOpenInStudio={(id) => onOpenInStudio?.(id)}
        />
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-1">
            <div className="flex items-center gap-2 text-xs text-muted-foreground">
              <Link to={buildThemeDirectoryUrl()} className="hover:text-foreground">
                Marketplace
              </Link>
              <span>/</span>
              <Link to={buildThemeCollectionsUrl()} className="hover:text-foreground">
                Collections
              </Link>
              <span>/</span>
              <span className="text-foreground font-medium">{activeCollection.badge}</span>
            </div>
            <h1 className="text-2xl font-bold tracking-tight">{activeCollection.title}</h1>
            <p className="text-sm text-muted-foreground">{activeCollection.description}</p>
          </div>
          <div className="flex items-center gap-2">
            <Link
              to={buildThemeCollectionsUrl()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-border px-3 py-1.5 text-xs font-medium hover:bg-muted"
            >
              <ArrowLeft className="h-3.5 w-3.5" /> All Collections
            </Link>
            <Link
              to={buildThemeDirectoryUrl({ collection: activeCollection.collection_id })}
              className="inline-flex items-center gap-1.5 rounded-lg bg-primary px-3 py-1.5 text-xs font-medium text-primary-foreground hover:opacity-90"
            >
              Filter in Directory <ArrowRight className="h-3.5 w-3.5" />
            </Link>
          </div>
        </div>

        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {collectionThemes.map((theme) => {
            const sum = summaries[theme.theme_id] ?? emptyCommunitySummary(theme.theme_id);
            const isActiveOnSite = activeSiteThemeId === theme.theme_id;
            return (
              <div
                key={theme.theme_id}
                className="flex flex-col rounded-xl border border-border bg-card p-3.5 shadow-sm"
              >
                <Link to={buildThemeDetailUrl(theme.theme_id)}>
                  <ThemeWireframeMini theme={theme} />
                </Link>
                <div className="mt-3 flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-1.5 flex-wrap">
                      <Link
                        to={buildThemeDetailUrl(theme.theme_id)}
                        className="text-sm font-semibold hover:underline"
                      >
                        {theme.name}
                      </Link>
                      {isActiveOnSite && (
                        <span className="rounded-full bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-500">
                          Active on Site
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] text-muted-foreground">
                      {THEME_CATEGORY_LABELS[theme.category]} · {theme.marketplace.genre.replaceAll("_", " ")}
                    </div>
                  </div>
                  <ThemeRatingBadge
                    avgRatingMilli={sum.avg_rating_milli}
                    reviewCount={sum.review_count}
                    compact
                  />
                </div>
                <p className="mt-2 line-clamp-2 text-xs text-muted-foreground">{theme.tagline}</p>
                <div className="mt-3 flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-border/60">
                  <ThemeSocialBar
                    summary={sum}
                    busy={busyId === theme.theme_id}
                    compact
                    onVote={(v) => void handleVote(theme.theme_id, v)}
                    onToggleFavorite={(fav) => void handleFavorite(theme.theme_id, fav)}
                  />
                  <div className="flex items-center gap-1.5">
                    <Link
                      to={buildThemePreviewUrl(theme.theme_id)}
                      className="inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-[11px] font-medium hover:bg-muted"
                    >
                      <Eye className="h-3 w-3" /> Demo
                    </Link>
                    {(onApplyThemeToApp || onCreateAppFromTheme) && (
                      <button
                        type="button"
                        disabled={applyingId === theme.theme_id}
                        onClick={() => void handleQuickUseTheme(theme)}
                        className="inline-flex items-center gap-1 rounded-md bg-emerald-600 px-2 py-1 text-[11px] font-medium text-white hover:bg-emerald-500 disabled:opacity-50 cursor-pointer"
                      >
                        {targetApp ? <Check className="h-3 w-3" /> : <Plus className="h-3 w-3" />}
                        <span>{applyingId === theme.theme_id ? "…" : targetApp ? "Apply" : "Start Site"}</span>
                      </button>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-7xl px-6 py-8 space-y-8">
      <ThemeSiteContextBar
        apps={apps}
        selectedAppId={selectedAppId}
        onSelectAppId={(id) => onSelectTargetAppId?.(id)}
        onOpenInStudio={(id) => onOpenInStudio?.(id)}
      />
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="inline-flex items-center gap-1.5 rounded-full border border-border px-2.5 py-0.5 text-[11px] text-muted-foreground">
            <Layers className="h-3 w-3" /> Curated Collections, Genres & Professions
          </div>
          <h1 className="mt-2 text-2xl font-bold tracking-tight">Theme Marketplace Directory Index</h1>
          <p className="text-sm text-muted-foreground">
            Explore {overview.collections.length} curated collections, {overview.genre_facets.length}{" "}
            microsite genres, and {overview.profession_facets.length}+ professions across{" "}
            {overview.total_themes} WCAG-verified themes.
          </p>
        </div>
        <Link
          to={buildThemeDirectoryUrl()}
          className="inline-flex items-center gap-1.5 rounded-lg border border-border px-3 py-1.5 text-xs font-medium hover:bg-muted"
        >
          <ArrowLeft className="h-3.5 w-3.5" /> Back to Marketplace Grid
        </Link>
      </div>

      {/* 10 Curated Collections */}
      <section className="space-y-3">
        <h2 className="text-sm font-semibold uppercase tracking-wider text-muted-foreground">
          Curated Collections ({overview.collections.length})
        </h2>
        <div className="grid gap-4 md:grid-cols-2">
          {overview.collections.map((col) => {
            const sample = themes.filter((t) => col.theme_ids.includes(t.theme_id)).slice(0, 4);
            return (
              <div
                key={col.collection_id}
                className="flex flex-col justify-between rounded-xl border border-border bg-card p-5 space-y-4"
              >
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="inline-flex items-center gap-1 rounded-full bg-primary/10 px-2.5 py-0.5 text-[11px] font-medium text-primary">
                      <Sparkles className="h-3 w-3" /> {col.badge}
                    </span>
                    <span className="text-xs text-muted-foreground">{col.theme_ids.length} themes</span>
                  </div>
                  <h3 className="text-base font-semibold">{col.title}</h3>
                  <p className="text-xs text-muted-foreground">{col.description}</p>
                </div>

                <div className="grid grid-cols-4 gap-2">
                  {sample.map((t) => (
                    <Link
                      key={t.theme_id}
                      to={buildThemeDetailUrl(t.theme_id)}
                      className="rounded-lg border border-border/70 p-2 text-[10px] hover:border-primary/60 transition-colors"
                      style={{ backgroundColor: t.palette.bg, color: t.palette.text }}
                    >
                      <div
                        className="h-1.5 w-8 rounded-full mb-1.5"
                        style={{ backgroundColor: t.palette.accent }}
                      />
                      <div className="font-semibold truncate">{t.name}</div>
                    </Link>
                  ))}
                </div>

                <div className="flex items-center justify-between gap-2 pt-2 border-t border-border/60">
                  <Link
                    to={buildThemeCollectionsUrl(col.collection_id)}
                    className="text-xs font-medium text-primary hover:underline"
                  >
                    View Collection Showcase →
                  </Link>
                  <Link
                    to={buildThemeDirectoryUrl({ collection: col.collection_id })}
                    className="text-xs text-muted-foreground hover:text-foreground"
                  >
                    Filter Grid
                  </Link>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Genres */}
      <section className="space-y-3">
        <h2 className="text-sm font-semibold uppercase tracking-wider text-muted-foreground">
          All Microsite Genres ({overview.genre_facets.length})
        </h2>
        <div className="flex flex-wrap gap-2">
          {overview.genre_facets.map((g) => (
            <Link
              key={g.key}
              to={buildThemeDirectoryUrl({ genre: g.key })}
              className="inline-flex items-center gap-1.5 rounded-full border border-border bg-card px-3 py-1.5 text-xs hover:border-primary/60 hover:text-primary transition-colors"
            >
              <span>{g.label}</span>
              <span className="text-[10px] text-muted-foreground">{g.count}</span>
            </Link>
          ))}
        </div>
      </section>

      {/* Professions */}
      <section className="space-y-3">
        <h2 className="text-sm font-semibold uppercase tracking-wider text-muted-foreground">
          Matched Professions & Business Types ({overview.profession_facets.length})
        </h2>
        <div className="flex flex-wrap gap-1.5">
          {overview.profession_facets.map((p) => (
            <Link
              key={p.key}
              to={buildThemeDirectoryUrl({ profession: p.key })}
              className="inline-flex items-center gap-1 rounded-md border border-border bg-background px-2.5 py-1 text-[11px] hover:border-primary/60 transition-colors"
            >
              <span>{p.label}</span>
              <span className="text-muted-foreground">({p.count})</span>
            </Link>
          ))}
        </div>
      </section>
    </div>
  );
}
