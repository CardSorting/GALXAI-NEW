// [LAYER: UI]
import { Check, Columns2, ExternalLink, Eye, ShieldCheck, Tag } from "lucide-react";
import { Link } from "react-router-dom";
import {
  ThemeRatingBadge,
  ThemeSocialBar,
  emptyCommunitySummary,
} from "@/components/marketplace/ThemeCommunityWidgets";
import {
  THEME_CATEGORY_LABELS,
  type CmsThemeManifest,
  type ThemeCommunitySummary,
  type ThemeVoteKind,
} from "@/lib/cms-theme-catalog";
import { buildThemeDetailUrl, buildThemePreviewUrl } from "@/lib/routes";
import { cn } from "@/lib/utils";

interface CmsThemeGalleryCardProps {
  theme: CmsThemeManifest;
  isCurrent: boolean;
  inCompare: boolean;
  summary?: ThemeCommunitySummary;
  onSelectProfession: (profession: string) => void;
  onPreview: (theme: CmsThemeManifest) => void;
  onToggleCompare: (themeId: string) => void;
  onApply: (theme: CmsThemeManifest) => void;
  onVote?: (themeId: string, vote: ThemeVoteKind) => void;
  onToggleFavorite?: (themeId: string, favorited: boolean) => void;
}

export function CmsThemeGalleryCard({
  theme,
  isCurrent,
  inCompare,
  summary,
  onSelectProfession,
  onPreview,
  onToggleCompare,
  onApply,
  onVote,
  onToggleFavorite,
}: CmsThemeGalleryCardProps) {
  const effectiveSummary = summary ?? emptyCommunitySummary(theme.theme_id);
  const isStaffPick = theme.marketplace?.collection_badges?.includes("staff_picks");
  const contrastRatio = ((theme.marketplace?.contrast_ratio_milli || 7000) / 1000).toFixed(1);

  return (
    <div
      className={cn(
        "rounded-xl border bg-card overflow-hidden flex flex-col justify-between transition-shadow hover:shadow-md",
        isCurrent ? "border-primary ring-1 ring-primary/30" : "border-border",
      )}
    >
      {/* Visual Mini-Wireframe Thumbnail */}
      <div
        className="p-3.5 border-b"
        style={{
          backgroundColor: theme.palette.bg,
          color: theme.palette.text,
          borderColor: theme.palette.border,
          fontFamily: theme.typography.body_font,
        }}
      >
        <div className="flex items-center justify-between gap-2 mb-2.5 flex-wrap">
          <div className="flex items-center gap-1.5">
            <span
              className="px-2 py-0.5 text-[9px] font-semibold uppercase tracking-wider"
              style={{
                backgroundColor: theme.palette.surface_2,
                color: theme.palette.accent_solid,
                border: `1px solid ${theme.palette.border}`,
                borderRadius: `${Math.min(theme.visual.radius_button_px, 999)}px`,
              }}
            >
              {THEME_CATEGORY_LABELS[theme.category]}
            </span>
            {isStaffPick && (
              <span className="rounded-full bg-amber-500/90 px-2 py-0.5 text-[9px] font-semibold text-amber-950">
                Staff Pick
              </span>
            )}
          </div>
          {isCurrent ? (
            <span className="inline-flex items-center gap-1 rounded-full bg-emerald-600 px-2 py-0.5 text-[9px] font-semibold text-white">
              <Check className="h-2.5 w-2.5" />
              <span>Active</span>
            </span>
          ) : (
            <span className="inline-flex items-center gap-1 rounded-full border border-current/20 px-1.5 py-0.5 font-mono text-[9px] opacity-80">
              <ShieldCheck className="h-2.5 w-2.5" />
              <span>{contrastRatio}:1</span>
            </span>
          )}
        </div>

        <div
          className="p-3 border space-y-2"
          style={{
            backgroundColor: theme.palette.surface,
            borderColor: theme.palette.border,
            borderRadius: `${theme.visual.radius_card_px}px`,
          }}
        >
          <div className="flex items-center justify-between gap-2">
            <div
              className="text-sm font-bold truncate"
              style={{ fontFamily: theme.typography.heading_font }}
            >
              {theme.name}
            </div>
            <div className="flex items-center gap-1 shrink-0">
              {[
                theme.palette.bg,
                theme.palette.accent_solid,
                theme.palette.accent,
                theme.palette.text,
              ].map((hex, i) => (
                <span
                  key={i}
                  className="h-2.5 w-2.5 rounded-full border border-black/20"
                  style={{ backgroundColor: hex }}
                />
              ))}
            </div>
          </div>
          <div
            className={cn(
              "grid gap-1.5",
              theme.visual.layout_mode === "docs"
                ? "grid-cols-[44px_1fr]"
                : theme.visual.layout_mode === "editorial" ||
                    theme.visual.layout_mode === "magazine"
                  ? "grid-cols-1"
                  : "grid-cols-2",
            )}
          >
            <div
              className="h-6 rounded border px-1.5 flex items-center text-[9px]"
              style={{ borderColor: theme.palette.border, color: theme.palette.muted }}
            >
              {theme.visual.layout_mode}
            </div>
            {theme.visual.layout_mode !== "editorial" &&
              theme.visual.layout_mode !== "magazine" && (
                <div
                  className="h-6 rounded px-1.5 flex items-center justify-center text-[9px] font-semibold text-white"
                  style={{
                    backgroundColor: theme.palette.accent_solid,
                    borderRadius: `${Math.min(theme.visual.radius_button_px, 12)}px`,
                  }}
                >
                  {theme.templates.length} templates
                </div>
              )}
          </div>
        </div>
      </div>

      {/* Metadata, Professions, Templates & Actions */}
      <div className="p-3.5 space-y-2.5 flex-1 flex flex-col justify-between">
        <div className="space-y-2">
          <div className="flex items-center justify-between gap-2">
            <h4 className="text-xs font-semibold text-foreground">{theme.name}</h4>
            <span className="font-mono text-[10px] text-muted-foreground">
              v{theme.version} · {theme.typography.font_preset}
            </span>
          </div>
          <p className="text-[11px] text-muted-foreground line-clamp-2">{theme.tagline}</p>
          {theme.marketplace?.professions?.length > 0 && (
            <div className="flex flex-wrap items-center gap-1">
              <Tag className="h-2.5 w-2.5 text-muted-foreground shrink-0" />
              {theme.marketplace.professions.slice(0, 3).map((prof) => (
                <button
                  key={prof}
                  type="button"
                  onClick={() => onSelectProfession(prof)}
                  className="rounded border border-border bg-background px-1.5 py-0.5 text-[10px] text-muted-foreground hover:border-primary/40 hover:text-foreground cursor-pointer"
                >
                  {prof}
                </button>
              ))}
            </div>
          )}
          <div className="flex flex-wrap gap-1">
            {theme.templates.map((tpl) => (
              <span
                key={tpl.template_id}
                className="rounded bg-muted/60 px-1.5 py-0.5 font-mono text-[9px] text-muted-foreground"
              >
                /{tpl.slug}
              </span>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            <Link
              to={buildThemeDetailUrl(theme.theme_id)}
              className="text-xs font-medium text-primary hover:underline truncate"
            >
              Details &amp; Reviews ({effectiveSummary.comment_count})
            </Link>
            <ThemeRatingBadge
              avgRatingMilli={effectiveSummary.avg_rating_milli}
              reviewCount={effectiveSummary.review_count}
              compact
            />
          </div>
          {onVote && onToggleFavorite && (
            <ThemeSocialBar
              summary={effectiveSummary}
              compact
              onVote={(v) => onVote(theme.theme_id, v)}
              onToggleFavorite={(fav) => onToggleFavorite(theme.theme_id, fav)}
            />
          )}
        </div>

        <div className="flex items-center justify-between gap-1.5 pt-1">
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => onPreview(theme)}
              className="inline-flex items-center gap-1 rounded-lg border border-border bg-background px-2 py-1 text-[11px] font-medium text-foreground hover:border-primary/40 cursor-pointer"
            >
              <Eye className="h-3 w-3" />
              <span>Modal</span>
            </button>
            <Link
              to={buildThemePreviewUrl(theme.theme_id)}
              title="Open full page sandboxed marketplace demo"
              className="inline-flex items-center gap-1 rounded-lg border border-border bg-background px-2 py-1 text-[11px] font-medium text-foreground hover:border-primary/40"
            >
              <ExternalLink className="h-3 w-3" />
              <span>Demo</span>
            </Link>
            <button
              type="button"
              aria-pressed={inCompare}
              onClick={() => onToggleCompare(theme.theme_id)}
              className={cn(
                "inline-flex items-center gap-1 rounded-lg border px-2 py-1 text-[11px] font-medium cursor-pointer",
                inCompare
                  ? "border-primary bg-primary/10 text-primary"
                  : "border-border bg-background text-muted-foreground hover:text-foreground",
              )}
            >
              <Columns2 className="h-3 w-3" />
              <span>{inCompare ? "Added" : "Compare"}</span>
            </button>
          </div>
          <button
            type="button"
            onClick={() => onApply(theme)}
            className={cn(
              "inline-flex items-center gap-1 rounded-lg px-3 py-1 text-[11px] font-semibold cursor-pointer",
              isCurrent
                ? "border border-primary/40 bg-primary/10 text-primary"
                : "bg-primary text-primary-foreground hover:opacity-90",
            )}
          >
            <span>{isCurrent ? "Active Theme" : "Apply Theme"}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
