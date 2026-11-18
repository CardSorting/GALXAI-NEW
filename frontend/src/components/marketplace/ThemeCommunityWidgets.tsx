// [LAYER: UI]
import {
  Bookmark,
  ChevronLeft,
  ChevronRight,
  Star,
  ThumbsDown,
  ThumbsUp,
} from "lucide-react";
import { ThemeMiniSpecimen } from "@/components/marketplace/ThemeMiniSpecimen";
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
  return <ThemeMiniSpecimen theme={theme} tall={tall} />;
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
