// [LAYER: UI]
import {
  Bookmark,
  ChevronLeft,
  ChevronRight,
  Star,
  ThumbsDown,
  ThumbsUp,
} from "lucide-react";
import type {
  CmsThemeManifest,
  ThemeCommunitySummary,
  ThemePaginationMeta,
  ThemeVoteKind,
} from "@/lib/cms-theme-catalog-types";
import { cn } from "@/lib/utils";

export function emptyCommunitySummary(themeId: string): ThemeCommunitySummary {
  return {
    theme_id: themeId,
    likes: 0,
    dislikes: 0,
    favorites_count: 0,
    review_count: 0,
    comment_count: 0,
    avg_rating_milli: 0,
    rating_histogram: [0, 0, 0, 0, 0],
    viewer_vote: "none",
    viewer_favorited: false,
  };
}

export function ThemeWireframeMini({
  theme,
  tall = false,
}: {
  theme: CmsThemeManifest;
  tall?: boolean;
}) {
  const { palette, visual } = theme;
  return (
    <div
      className={cn(
        "relative w-full overflow-hidden rounded-lg border p-3 transition-transform duration-200",
        tall ? "h-56" : "h-32",
      )}
      style={{
        backgroundColor: palette.bg,
        borderColor: palette.border.startsWith("rgba") ? "rgba(148,163,184,0.28)" : palette.border,
        color: palette.text,
      }}
    >
      <div className="flex items-center justify-between gap-2 pb-2" style={{ borderBottom: `1px solid ${palette.border}` }}>
        <div className="flex items-center gap-1.5">
          <span className="h-2 w-2 rounded-full" style={{ backgroundColor: palette.accent }} />
          <span className="text-[10px] font-semibold tracking-tight opacity-90 truncate max-w-[140px]">
            {theme.name}
          </span>
        </div>
        <div className="flex gap-1">
          {theme.templates.slice(0, 3).map((tpl) => (
            <span
              key={tpl.template_id}
              className="rounded px-1.5 py-0.5 text-[9px]"
              style={{
                backgroundColor: palette.surface,
                color: palette.muted,
              }}
            >
              {tpl.slug}
            </span>
          ))}
        </div>
      </div>

      <div className={cn("mt-2.5 grid gap-2", tall ? "grid-cols-12" : "grid-cols-3")}>
        <div
          className={cn("rounded p-2.5", tall ? "col-span-7" : "col-span-2")}
          style={{
            backgroundColor: palette.surface,
            borderRadius: Math.min(12, Math.max(3, visual.radius_card_px / 2)),
          }}
        >
          <div
            className="h-1.5 w-12 rounded-full opacity-90"
            style={{ backgroundColor: palette.accent }}
          />
          <div
            className={cn("mt-2 rounded-sm opacity-90", tall ? "h-3 w-4/5" : "h-2 w-4/5")}
            style={{ backgroundColor: palette.hero_title_start }}
          />
          <div
            className="mt-1.5 h-1.5 w-3/5 rounded-sm opacity-60"
            style={{ backgroundColor: palette.muted }}
          />
          <div className="mt-2.5 flex items-center gap-1.5">
            <span
              className="inline-block h-3.5 w-12"
              style={{
                backgroundColor: palette.accent_solid,
                borderRadius: Math.min(999, visual.radius_button_px),
              }}
            />
            <span
              className="inline-block h-3.5 w-10 border"
              style={{
                borderColor: palette.accent,
                borderRadius: Math.min(999, visual.radius_button_px),
              }}
            />
          </div>
          {tall && (
            <div className="mt-4 grid grid-cols-2 gap-1.5">
              {theme.templates.slice(0, 2).map((tpl) => (
                <div
                  key={tpl.template_id}
                  className="rounded p-1.5 text-[9px] truncate"
                  style={{ backgroundColor: palette.bg, color: palette.muted }}
                >
                  /{tpl.slug} · {tpl.title}
                </div>
              ))}
            </div>
          )}
        </div>

        <div className={cn("flex flex-col gap-1.5", tall ? "col-span-5" : "col-span-1")}>
          {[0, 1, ...(tall ? [2] : [])].map((idx) => (
            <div
              key={idx}
              className="flex-1 rounded p-2"
              style={{
                backgroundColor: palette.surface,
                borderRadius: Math.min(10, Math.max(3, visual.radius_card_px / 2)),
              }}
            >
              <div
                className="h-1.5 w-2/3 rounded-sm opacity-80"
                style={{
                  backgroundColor: idx === 0 ? palette.accent_secondary : palette.text,
                }}
              />
              <div
                className="mt-1 h-1 w-full rounded-sm opacity-40"
                style={{ backgroundColor: palette.muted }}
              />
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

export function ThemeRatingBadge({
  avgRatingMilli,
  reviewCount,
  compact = false,
}: {
  avgRatingMilli: number;
  reviewCount: number;
  compact?: boolean;
}) {
  const avg = avgRatingMilli > 0 ? (avgRatingMilli / 1000).toFixed(1) : "—";
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 text-xs",
        reviewCount > 0 ? "text-amber-500 font-medium" : "text-muted-foreground",
      )}
    >
      <Star className={cn("h-3.5 w-3.5", reviewCount > 0 && "fill-amber-400 text-amber-500")} />
      <span>{avg}</span>
      {!compact && (
        <span className="text-[11px] text-muted-foreground">
          ({reviewCount} {reviewCount === 1 ? "review" : "reviews"})
        </span>
      )}
    </span>
  );
}

export function ThemeSocialBar({
  summary,
  onVote,
  onToggleFavorite,
  busy = false,
  compact = false,
}: {
  summary: ThemeCommunitySummary;
  onVote: (nextVote: ThemeVoteKind) => void;
  onToggleFavorite: (nextFav: boolean) => void;
  busy?: boolean;
  compact?: boolean;
}) {
  const isLiked = summary.viewer_vote === "like";
  const isDisliked = summary.viewer_vote === "dislike";
  return (
    <div className="inline-flex items-center gap-1">
      <button
        type="button"
        disabled={busy}
        onClick={(e) => {
          e.stopPropagation();
          onVote(isLiked ? "none" : "like");
        }}
        aria-label={isLiked ? "Remove like" : "Like theme"}
        className={cn(
          "inline-flex items-center gap-1 rounded-md border px-2 py-1 text-[11px] font-medium transition-colors",
          isLiked
            ? "border-emerald-500/60 bg-emerald-500/15 text-emerald-500"
            : "border-border bg-background/70 text-muted-foreground hover:text-foreground hover:bg-muted/60",
        )}
      >
        <ThumbsUp className="h-3 w-3" />
        <span>{summary.likes}</span>
      </button>
      <button
        type="button"
        disabled={busy}
        onClick={(e) => {
          e.stopPropagation();
          onVote(isDisliked ? "none" : "dislike");
        }}
        aria-label={isDisliked ? "Remove dislike" : "Dislike theme"}
        className={cn(
          "inline-flex items-center gap-1 rounded-md border px-2 py-1 text-[11px] font-medium transition-colors",
          isDisliked
            ? "border-rose-500/60 bg-rose-500/15 text-rose-500"
            : "border-border bg-background/70 text-muted-foreground hover:text-foreground hover:bg-muted/60",
        )}
      >
        <ThumbsDown className="h-3 w-3" />
        {!compact && <span>{summary.dislikes}</span>}
      </button>
      <button
        type="button"
        disabled={busy}
        onClick={(e) => {
          e.stopPropagation();
          onToggleFavorite(!summary.viewer_favorited);
        }}
        aria-label={summary.viewer_favorited ? "Remove from favorites" : "Save to favorites"}
        className={cn(
          "inline-flex items-center gap-1 rounded-md border px-2 py-1 text-[11px] font-medium transition-colors",
          summary.viewer_favorited
            ? "border-amber-500/60 bg-amber-500/15 text-amber-500"
            : "border-border bg-background/70 text-muted-foreground hover:text-foreground hover:bg-muted/60",
        )}
      >
        <Bookmark className={cn("h-3 w-3", summary.viewer_favorited && "fill-amber-400")} />
        <span>{summary.favorites_count}</span>
      </button>
    </div>
  );
}

export function ThemePaginationBar({
  pagination,
  onPageChange,
  onPerPageChange,
}: {
  pagination: ThemePaginationMeta;
  onPageChange: (page: number) => void;
  onPerPageChange?: (perPage: number) => void;
}) {
  const { page, total_pages, total_items, per_page, has_prev, has_next } = pagination;
  const pageNumbers = Array.from({ length: total_pages }, (_, idx) => idx + 1);
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border/70 pt-4">
      <div className="text-xs text-muted-foreground">
        Showing page <strong className="text-foreground">{page}</strong> of{" "}
        <strong className="text-foreground">{total_pages}</strong> ({total_items} matching{" "}
        {total_items === 1 ? "theme" : "themes"})
      </div>

      <div className="flex flex-wrap items-center gap-2">
        {onPerPageChange && (
          <select
            aria-label="Themes per page"
            value={per_page}
            onChange={(e) => onPerPageChange(Number(e.target.value))}
            className="h-8 rounded-md border border-border bg-background px-2 text-xs text-foreground"
          >
            <option value={8}>8 / page</option>
            <option value={12}>12 / page</option>
            <option value={24}>24 / page</option>
          </select>
        )}

        <div className="flex items-center gap-1">
          <button
            type="button"
            disabled={!has_prev}
            onClick={() => onPageChange(page - 1)}
            className="inline-flex h-8 items-center gap-1 rounded-md border border-border px-2.5 text-xs font-medium hover:bg-muted disabled:opacity-40"
          >
            <ChevronLeft className="h-3.5 w-3.5" /> Prev
          </button>
          {pageNumbers.map((num) => (
            <button
              key={num}
              type="button"
              onClick={() => onPageChange(num)}
              className={cn(
                "inline-flex h-8 w-8 items-center justify-center rounded-md border text-xs font-medium transition-colors",
                num === page
                  ? "border-primary bg-primary text-primary-foreground"
                  : "border-border bg-background hover:bg-muted",
              )}
            >
              {num}
            </button>
          ))}
          <button
            type="button"
            disabled={!has_next}
            onClick={() => onPageChange(page + 1)}
            className="inline-flex h-8 items-center gap-1 rounded-md border border-border px-2.5 text-xs font-medium hover:bg-muted disabled:opacity-40"
          >
            Next <ChevronRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
}
