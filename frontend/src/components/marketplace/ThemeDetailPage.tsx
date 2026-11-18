// [LAYER: UI]
import { useEffect, useMemo, useState } from "react";
import {
  ArrowLeft,
  Check,
  Copy,
  Eye,
  Layers,
  Plus,
  Sparkles,
} from "lucide-react";
import { Link, useNavigate } from "react-router-dom";
import { useToast } from "@/components/ui/Toast";
import {
  BUILTIN_CMS_THEMES,
  THEME_CATEGORY_LABELS,
  recommendBuiltinThemesLocal,
  type CmsThemeManifest,
  type ThemeCommunityDetail,
  type ThemeVoteKind,
} from "@/lib/cms-theme-catalog";
import { buildSimulatedThemePreviewHtml } from "@/lib/cms-theme-preview-html";
import type { GalxaiClient } from "@/lib/galxai-client";
import {
  buildThemeCollectionsUrl,
  buildThemeDetailUrl,
  buildThemeDirectoryUrl,
  buildThemePreviewUrl,
  sectionToPath,
  type ThemeDetailTab,
} from "@/lib/routes";
import { cn } from "@/lib/utils";
import type { BuilderApp } from "@/types/galxai";
import {
  ThemeRatingBadge,
  ThemeSocialBar,
  ThemeWireframeMini,
  emptyCommunitySummary,
} from "./ThemeCommunityWidgets";
import { ThemeReviewThread } from "./ThemeReviewThread";

export function ThemeDetailPage({
  themeId,
  activeTab,
  client,
  tenantId,
  apps,
  selectedAppId = "",
  onSelectTargetAppId,
  onSelectApp,
  onApplyThemeToApp,
  onCreateAppFromTheme,
  onRefreshWorkspace,
}: {
  themeId: string;
  activeTab: ThemeDetailTab;
  client: GalxaiClient;
  tenantId: string;
  apps: BuilderApp[];
  selectedAppId?: string;
  onSelectTargetAppId?: (appId: string) => void;
  onSelectApp: (appId: string) => void;
  onApplyThemeToApp?: (
    appId: string,
    theme: CmsThemeManifest,
    seedMissing?: boolean,
  ) => Promise<boolean>;
  onCreateAppFromTheme?: (theme: CmsThemeManifest) => Promise<BuilderApp>;
  onRefreshWorkspace: () => Promise<void>;
}) {
  const navigate = useNavigate();
  const { toast } = useToast();
  const [theme, setTheme] = useState<CmsThemeManifest | null>(
    () => BUILTIN_CMS_THEMES.find((t) => t.theme_id === themeId) ?? null,
  );
  const [community, setCommunity] = useState<ThemeCommunityDetail>(() => ({
    summary: emptyCommunitySummary(themeId),
    reviews: [],
    similar_theme_ids: recommendBuiltinThemesLocal([], themeId)
      .filter((r) => r.theme_id !== themeId)
      .slice(0, 4)
      .map((r) => r.theme_id),
  }));
  const [loadingError, setLoadingError] = useState<string | null>(null);
  const [busySocial, setBusySocial] = useState(false);
  const [copiedUrl, setCopiedUrl] = useState(false);
  const [heroView, setHeroView] = useState<"live" | "wireframe">("live");
  const [liveSlug, setLiveSlug] = useState<string>("");

  useEffect(() => {
    setLiveSlug("");
  }, [themeId]);

  useEffect(() => {
    const onMessage = (ev: MessageEvent) => {
      if (ev.data && typeof ev.data === "object" && ev.data.type === "galxai-preview-page") {
        const s = String(ev.data.slug ?? "");
        if (s) setLiveSlug(s);
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, []);

  const [localTargetAppId, setLocalTargetAppId] = useState<string>(
    selectedAppId || apps[0]?.id || "",
  );
  useEffect(() => {
    if (selectedAppId && apps.some((a) => a.id === selectedAppId)) {
      setLocalTargetAppId(selectedAppId);
    } else if (!localTargetAppId && apps[0]?.id) {
      setLocalTargetAppId(apps[0].id);
    }
  }, [apps, selectedAppId, localTargetAppId]);
  const targetAppId =
    selectedAppId && apps.some((a) => a.id === selectedAppId)
      ? selectedAppId
      : localTargetAppId;
  const [seedMissingTemplates, setSeedMissingTemplates] = useState(false);
  const [applying, setApplying] = useState(false);
  const [creatingSite, setCreatingSite] = useState(false);
  const [applyBanner, setApplyBanner] = useState<string | null>(null);

  const loadData = async () => {
    try {
      const [fetchedTheme, fetchedComm] = await Promise.all([
        client.themes.getTheme(themeId),
        client.themes.getThemeCommunity(themeId),
      ]);
      setTheme(fetchedTheme);
      setCommunity(fetchedComm);
      setLoadingError(null);
    } catch (err) {
      if (!BUILTIN_CMS_THEMES.some((t) => t.theme_id === themeId)) {
        setLoadingError(err instanceof Error ? err.message : "Theme not found.");
      }
    }
  };

  useEffect(() => {
    setTheme(BUILTIN_CMS_THEMES.find((t) => t.theme_id === themeId) ?? null);
    void loadData();
  }, [themeId, client]);

  const similarThemes = useMemo(
    () =>
      community.similar_theme_ids
        .map((id) => BUILTIN_CMS_THEMES.find((t) => t.theme_id === id))
        .filter((t): t is CmsThemeManifest => Boolean(t)),
    [community.similar_theme_ids],
  );

  if (loadingError || !theme) {
    return (
      <div className="mx-auto max-w-4xl px-6 py-16 text-center space-y-4">
        <h1 className="text-xl font-bold">Theme Not Found</h1>
        <p className="text-sm text-muted-foreground">{loadingError ?? `No theme '${themeId}' exists.`}</p>
        <Link
          to={buildThemeDirectoryUrl()}
          className="inline-flex items-center gap-1.5 rounded-lg bg-primary px-4 py-2 text-xs font-medium text-primary-foreground"
        >
          <ArrowLeft className="h-3.5 w-3.5" /> Back to Marketplace
        </Link>
      </div>
    );
  }

  const handleVote = async (vote: ThemeVoteKind) => {
    setBusySocial(true);
    try {
      const summary = await client.themes.setThemeVote(theme.theme_id, vote);
      setCommunity((prev) => ({ ...prev, summary }));
    } catch (err) {
      toast({
        title: "Vote not saved",
        description: err instanceof Error ? err.message : "Request failed",
        tone: "error",
      });
    } finally {
      setBusySocial(false);
    }
  };

  const handleFavorite = async (favorited: boolean) => {
    setBusySocial(true);
    try {
      const summary = await client.themes.setThemeFavorite(theme.theme_id, favorited);
      setCommunity((prev) => ({ ...prev, summary }));
    } catch (err) {
      toast({
        title: "Favorite not saved",
        description: err instanceof Error ? err.message : "Request failed",
        tone: "error",
      });
    } finally {
      setBusySocial(false);
    }
  };

  const handleApplyToApp = async () => {
    if (!targetAppId) return;
    setApplying(true);
    setApplyBanner(null);
    try {
      if (onApplyThemeToApp) {
        const ok = await onApplyThemeToApp(targetAppId, theme, seedMissingTemplates);
        if (!ok) throw new Error("Theme apply did not complete.");
      } else {
        await client.themes.applyAppTheme(targetAppId, {
          theme_id: theme.theme_id,
          version: theme.version,
          preserve_overrides: true,
          seed_missing_templates: seedMissingTemplates,
        });
        await onRefreshWorkspace();
      }
      setApplyBanner(`Applied "${theme.name}" cleanly without overwriting your copy.`);
      toast({ title: `Applied "${theme.name}"`, tone: "success" });
    } catch (err) {
      setApplyBanner(err instanceof Error ? err.message : "Failed to apply theme.");
    } finally {
      setApplying(false);
    }
  };

  const handleStartNewSite = async () => {
    if (!onCreateAppFromTheme) {
      navigate(sectionToPath("home"));
      return;
    }
    setCreatingSite(true);
    try {
      const created = await onCreateAppFromTheme(theme);
      onSelectApp(created.id);
    } catch (err) {
      toast({
        title: "Could not start new site",
        description: err instanceof Error ? err.message : "Unknown error",
        tone: "error",
      });
    } finally {
      setCreatingSite(false);
    }
  };

  return (
    <div className="mx-auto max-w-6xl px-6 py-8 space-y-6">
      {/* Breadcrumb */}
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
        <div className="flex items-center gap-2">
          <Link to={buildThemeDirectoryUrl()} className="hover:text-foreground">
            Marketplace
          </Link>
          <span>/</span>
          <Link
            to={buildThemeDirectoryUrl({ category: theme.category })}
            className="hover:text-foreground"
          >
            {THEME_CATEGORY_LABELS[theme.category]}
          </Link>
          <span>/</span>
          <span className="font-medium text-foreground">{theme.name}</span>
        </div>
        <Link
          to={buildThemeDirectoryUrl()}
          className="inline-flex items-center gap-1 hover:text-foreground"
        >
          <ArrowLeft className="h-3.5 w-3.5" /> Back to Themes
        </Link>
      </div>

      {/* Hero Showcase Card */}
      <div className="grid gap-6 rounded-2xl border border-border bg-card p-6 lg:grid-cols-12">
        <div className="space-y-3 lg:col-span-6">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="inline-flex rounded-lg border border-border p-0.5 text-[11px]">
              <button
                type="button"
                onClick={() => setHeroView("live")}
                className={cn(
                  "rounded-md px-2.5 py-1 font-medium",
                  heroView === "live" ? "bg-primary text-primary-foreground" : "text-muted-foreground",
                )}
              >
                Interactive Site Preview
              </button>
              <button
                type="button"
                onClick={() => setHeroView("wireframe")}
                className={cn(
                  "rounded-md px-2.5 py-1 font-medium",
                  heroView === "wireframe"
                    ? "bg-primary text-primary-foreground"
                    : "text-muted-foreground",
                )}
              >
                Layout Blueprint
              </button>
            </div>
            {heroView === "live" && (
              <div className="flex flex-wrap gap-1">
                {theme.templates.map((t) => (
                  <button
                    key={t.template_id}
                    type="button"
                    onClick={() => setLiveSlug(t.slug)}
                    className={cn(
                      "rounded px-1.5 py-0.5 text-[10px] border",
                      (liveSlug || theme.templates[0]?.slug) === t.slug
                        ? "border-primary bg-primary/10 text-primary font-medium"
                        : "border-border text-muted-foreground hover:text-foreground",
                    )}
                  >
                    /{t.slug}
                  </button>
                ))}
              </div>
            )}
          </div>

          {heroView === "live" ? (
            <div className="h-[340px] w-full overflow-hidden rounded-xl border border-border bg-background shadow-sm">
              <iframe
                key={`${theme.theme_id}:${liveSlug || theme.templates[0]?.slug}`}
                title={`${theme.name} interactive site flow`}
                sandbox="allow-scripts"
                srcDoc={buildSimulatedThemePreviewHtml(theme, liveSlug || theme.templates[0]?.slug)}
                className="h-full w-full border-0"
              />
            </div>
          ) : (
            <ThemeWireframeMini theme={theme} tall />
          )}

          <div className="flex flex-wrap items-center gap-2">
            {[
              { label: "Bg", hex: theme.palette.bg },
              { label: "Surface", hex: theme.palette.surface },
              { label: "Text", hex: theme.palette.text },
              { label: "Accent", hex: theme.palette.accent },
            ].map((sw) => (
              <span
                key={sw.label}
                className="inline-flex items-center gap-1.5 rounded-md border border-border bg-background px-2 py-1 text-[11px]"
              >
                <span
                  className="h-3 w-3 rounded-sm border border-border/60"
                  style={{ backgroundColor: sw.hex }}
                />
                {sw.label} <code className="text-muted-foreground">{sw.hex}</code>
              </span>
            ))}
          </div>
        </div>

        <div className="flex flex-col justify-between space-y-4 lg:col-span-6">
          <div className="space-y-2.5">
            <div className="flex flex-wrap items-center gap-2 text-[11px]">
              <span className="rounded-full bg-primary/10 px-2.5 py-0.5 font-medium text-primary">
                v{theme.version}
              </span>
              <span className="rounded-full border border-border px-2.5 py-0.5 text-muted-foreground">
                {theme.marketplace.genre.replaceAll("_", " ")}
              </span>
              <span className="rounded-full border border-border px-2.5 py-0.5 text-muted-foreground">
                {(theme.marketplace.contrast_ratio_milli / 1000).toFixed(1)}:1 WCAG
              </span>
              <ThemeRatingBadge
                avgRatingMilli={community.summary.avg_rating_milli}
                reviewCount={community.summary.review_count}
              />
            </div>

            <h1 className="text-2xl font-bold tracking-tight">{theme.name}</h1>
            <p className="text-sm text-muted-foreground">{theme.tagline}</p>

            {theme.marketplace.ideal_team_size && (
              <p className="text-xs text-muted-foreground">
                <strong>Ideal for:</strong> {theme.marketplace.ideal_team_size} · Author:{" "}
                {theme.author}
              </p>
            )}

            <div className="flex flex-wrap items-center gap-2 pt-1">
              <ThemeSocialBar
                summary={community.summary}
                busy={busySocial}
                onVote={(v) => void handleVote(v)}
                onToggleFavorite={(fav) => void handleFavorite(fav)}
              />
              <button
                type="button"
                onClick={() => {
                  const full =
                    typeof window !== "undefined"
                      ? `${window.location.origin}${buildThemeDetailUrl(theme.theme_id)}`
                      : buildThemeDetailUrl(theme.theme_id);
                  if (typeof navigator !== "undefined" && navigator.clipboard) {
                    void navigator.clipboard.writeText(full);
                  }
                  setCopiedUrl(true);
                  window.setTimeout(() => setCopiedUrl(false), 1800);
                }}
                className="inline-flex items-center gap-1 rounded-md border border-border px-2.5 py-1 text-[11px] hover:bg-muted"
              >
                {copiedUrl ? <Check className="h-3 w-3 text-emerald-500" /> : <Copy className="h-3 w-3" />}
                {copiedUrl ? "Link Copied" : "Share URL"}
              </button>
            </div>
          </div>

          {/* Primary Actions & Site Apply Box */}
          <div className="rounded-xl border border-border bg-background/70 p-3.5 space-y-3">
            <div className="flex flex-wrap items-center gap-2">
              <Link
                to={buildThemePreviewUrl(theme.theme_id)}
                className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg bg-primary px-4 py-2 text-xs font-medium text-primary-foreground hover:opacity-90"
              >
                <Eye className="h-4 w-4" /> Fullscreen Interactive Demo
              </Link>
              <Link
                to={buildThemePreviewUrl(theme.theme_id, {
                  page: theme.templates[1]?.slug ?? theme.templates[0]?.slug,
                })}
                className="inline-flex items-center gap-1.5 rounded-lg border border-border px-3 py-2 text-xs font-medium hover:bg-muted"
              >
                Preview Pages ({theme.templates.length})
              </Link>
            </div>

            {apps.length > 0 ? (
              <div className="space-y-2.5 pt-2 border-t border-border/60">
                <div className="flex flex-wrap items-center gap-2">
                  <select
                    aria-label="Target microsite"
                    value={targetAppId}
                    onChange={(e) => {
                      setLocalTargetAppId(e.target.value);
                      onSelectTargetAppId?.(e.target.value);
                    }}
                    className="h-8 flex-1 rounded-md border border-border bg-background px-2 text-xs cursor-pointer"
                  >
                    {apps.map((a) => (
                      <option key={a.id} value={a.id}>
                        Site: {a.name}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    disabled={applying || !targetAppId}
                    onClick={() => void handleApplyToApp()}
                    className="h-8 rounded-md bg-emerald-600 px-3 text-xs font-medium text-white hover:bg-emerald-500 disabled:opacity-50 cursor-pointer"
                  >
                    {applying ? "Applying..." : "Apply to Site"}
                  </button>
                </div>
                <label className="flex items-center gap-2 text-[11px] text-muted-foreground">
                  <input
                    type="checkbox"
                    checked={seedMissingTemplates}
                    onChange={(e) => setSeedMissingTemplates(e.target.checked)}
                  />
                  Seed missing starter pages without touching existing copy
                </label>
                {applyBanner && (
                  <div className="flex items-center justify-between text-xs text-emerald-500">
                    <span>{applyBanner}</span>
                    <button
                      type="button"
                      onClick={() => onSelectApp(targetAppId)}
                      className="underline font-medium cursor-pointer"
                    >
                      Open CMS Studio →
                    </button>
                  </div>
                )}
                {onCreateAppFromTheme && (
                  <div className="pt-1 border-t border-border/40 flex items-center justify-between text-[11px]">
                    <span className="text-muted-foreground">Or launch a separate fresh project:</span>
                    <button
                      type="button"
                      disabled={creatingSite}
                      onClick={() => void handleStartNewSite()}
                      className="inline-flex items-center gap-1 font-medium text-primary hover:underline disabled:opacity-50 cursor-pointer"
                    >
                      <Plus className="h-3 w-3" />
                      <span>{creatingSite ? "Creating..." : "Start New Site with This Theme"}</span>
                    </button>
                  </div>
                )}
              </div>
            ) : (
              <div className="pt-2 border-t border-border/60 flex flex-wrap items-center justify-between gap-2 text-xs">
                <span className="text-muted-foreground">
                  Launch a bespoke microsite pre-styled with {theme.name}:
                </span>
                <button
                  type="button"
                  disabled={creatingSite}
                  onClick={() => void handleStartNewSite()}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-3.5 py-2 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-50 cursor-pointer"
                >
                  <Plus className="h-3.5 w-3.5" />
                  <span>{creatingSite ? "Creating Site..." : "Start New Site with This Theme"}</span>
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Tab Navigation */}
      <div className="flex flex-wrap gap-1 border-b border-border">
        {(
          [
            { id: "overview", label: "Overview & Specs" },
            { id: "pages", label: `Starter Pages & Blocks (${theme.templates.length})` },
            { id: "reviews", label: `Reviews & Discussion (${community.summary.comment_count})` },
            { id: "versions", label: "Changelog & Compatibility" },
          ] as const
        ).map((tab) => (
          <button
            key={tab.id}
            type="button"
            onClick={() => navigate(buildThemeDetailUrl(theme.theme_id, tab.id))}
            className={cn(
              "border-b-2 px-4 py-2 text-xs font-medium transition-colors",
              activeTab === tab.id
                ? "border-primary text-primary"
                : "border-transparent text-muted-foreground hover:text-foreground",
            )}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {/* Tab Bodies */}
      {activeTab === "overview" && (
        <div className="grid gap-6 md:grid-cols-12">
          <div className="space-y-5 md:col-span-7">
            <div className="rounded-xl border border-border bg-card p-5 space-y-2">
              <h2 className="text-sm font-semibold">About This Theme</h2>
              <p className="text-sm leading-relaxed text-muted-foreground">{theme.description}</p>
            </div>
            <div className="rounded-xl border border-border bg-card p-5 space-y-3">
              <h2 className="text-sm font-semibold">Signature Design Highlights</h2>
              <ul className="space-y-2 text-xs text-foreground/90">
                {(theme.marketplace.featured_highlights ?? []).map((h) => (
                  <li key={h} className="flex items-start gap-2">
                    <Sparkles className="mt-0.5 h-3.5 w-3.5 shrink-0 text-primary" />
                    <span>{h}</span>
                  </li>
                ))}
              </ul>
            </div>
          </div>

          <div className="space-y-5 md:col-span-5">
            <div className="rounded-xl border border-border bg-card p-5 space-y-3">
              <h2 className="text-sm font-semibold">Professions & Collections</h2>
              <div className="flex flex-wrap gap-1.5">
                {theme.marketplace.professions.map((p) => (
                  <Link
                    key={p}
                    to={buildThemeDirectoryUrl({ profession: p })}
                    className="rounded-md bg-muted px-2 py-1 text-[11px] hover:text-primary"
                  >
                    {p}
                  </Link>
                ))}
              </div>
              <div className="flex flex-wrap gap-1.5 pt-2 border-t border-border/60">
                {theme.marketplace.collection_badges.map((col) => (
                  <Link
                    key={col}
                    to={buildThemeCollectionsUrl(col)}
                    className="inline-flex items-center gap-1 rounded-full border border-border px-2.5 py-0.5 text-[11px] hover:border-primary/60"
                  >
                    <Layers className="h-3 w-3" /> {col.replaceAll("_", " ")}
                  </Link>
                ))}
              </div>
            </div>

            <div className="rounded-xl border border-border bg-card p-5 space-y-2 text-xs">
              <h2 className="text-sm font-semibold">Visual Token Specifications</h2>
              <dl className="grid grid-cols-2 gap-y-1.5">
                <dt className="text-muted-foreground">Surface Mode</dt>
                <dd className="font-medium capitalize">{theme.palette.surface_mode}</dd>
                <dt className="text-muted-foreground">Layout Engine</dt>
                <dd className="font-medium">{theme.visual.layout_mode}</dd>
                <dt className="text-muted-foreground">Font Stack</dt>
                <dd className="font-medium uppercase">{theme.typography.font_preset}</dd>
                <dt className="text-muted-foreground">Container Max</dt>
                <dd className="font-medium">{theme.visual.max_width_px}px</dd>
                <dt className="text-muted-foreground">Density</dt>
                <dd className="font-medium capitalize">{theme.visual.density}</dd>
              </dl>
            </div>
          </div>
        </div>
      )}

      {activeTab === "pages" && (
        <div className="space-y-6">
          <div className="grid gap-4 md:grid-cols-2">
            {theme.templates.map((tpl) => (
              <div key={tpl.template_id} className="rounded-xl border border-border bg-card p-5 space-y-2.5">
                <div className="flex items-center justify-between">
                  <span className="rounded-md bg-primary/10 px-2 py-0.5 text-[11px] font-medium text-primary">
                    /{tpl.slug}
                  </span>
                  <Link
                    to={buildThemePreviewUrl(theme.theme_id, { page: tpl.slug })}
                    className="inline-flex items-center gap-1 text-xs font-medium text-primary hover:underline"
                  >
                    <Eye className="h-3.5 w-3.5" /> Live Preview Page
                  </Link>
                </div>
                <h3 className="text-base font-semibold">{tpl.title}</h3>
                <p className="text-xs text-muted-foreground">{tpl.summary}</p>
              </div>
            ))}
          </div>
          <div className="rounded-xl border border-border bg-card p-5 space-y-3">
            <h2 className="text-sm font-semibold">Included Section Components ({theme.components.length})</h2>
            <div className="grid gap-3 sm:grid-cols-3">
              {theme.components.map((c) => (
                <div key={c.component_id} className="rounded-lg border border-border/70 bg-background p-3">
                  <div className="text-[10px] font-semibold uppercase text-primary">{c.kind}</div>
                  <div className="text-xs font-medium mt-0.5">{c.label}</div>
                  <div className="text-[11px] text-muted-foreground mt-1">{c.description}</div>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {activeTab === "reviews" && (
        <ThemeReviewThread
          summary={community.summary}
          reviews={community.reviews}
          currentTenantId={tenantId}
          onSubmitReview={async (req) => {
            await client.themes.addThemeReview(theme.theme_id, req);
            await loadData();
          }}
          onMarkHelpful={async (commentId) => {
            await client.themes.markCommentHelpful(theme.theme_id, commentId);
            await loadData();
          }}
          onDeleteComment={async (commentId) => {
            await client.themes.deleteThemeComment(theme.theme_id, commentId);
            await loadData();
          }}
        />
      )}

      {activeTab === "versions" && (
        <div className="rounded-xl border border-border bg-card p-5 space-y-3 text-xs">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold">Release v{theme.version}</h2>
            <span className="rounded-md bg-emerald-500/15 px-2 py-0.5 text-emerald-500">
              Engine Compatible &gt;= {theme.min_engine_version}
            </span>
          </div>
          <p className="text-muted-foreground">{theme.marketplace.release_notes}</p>
          <div className="pt-2 border-t border-border/60">
            <span className="font-semibold">Non-destructively Overridable Fields:</span>{" "}
            <span className="text-muted-foreground">{theme.overridable_fields.join(", ")}</span>
          </div>
        </div>
      )}

      {/* Similar Themes Shelf */}
      {similarThemes.length > 0 && (
        <section className="space-y-3 pt-4 border-t border-border">
          <h2 className="text-sm font-semibold uppercase tracking-wider text-muted-foreground">
            Similar & Complementary Themes
          </h2>
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {similarThemes.map((sim) => (
              <Link
                key={sim.theme_id}
                to={buildThemeDetailUrl(sim.theme_id)}
                className="rounded-xl border border-border bg-card p-3 hover:border-primary/50 transition-colors space-y-2"
              >
                <ThemeWireframeMini theme={sim} />
                <div className="text-xs font-semibold truncate">{sim.name}</div>
                <div className="text-[11px] text-muted-foreground truncate">
                  {sim.marketplace.genre.replaceAll("_", " ")}
                </div>
              </Link>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
