// [LAYER: UI]
import { useState } from "react";
import { CornerDownRight, MessageSquare, Star, ThumbsUp, Trash2 } from "lucide-react";
import type {
  ThemeCommunitySummary,
  ThemeReviewRecord,
} from "@/lib/cms-theme-catalog";
import { cn, formatRelativeTime } from "@/lib/utils";

export function ThemeReviewThread({
  summary,
  reviews,
  currentTenantId,
  onSubmitReview,
  onMarkHelpful,
  onDeleteComment,
}: {
  summary: ThemeCommunitySummary;
  reviews: ThemeReviewRecord[];
  currentTenantId: string;
  onSubmitReview: (req: {
    rating?: number;
    headline?: string;
    body: string;
    author_label?: string;
    parent_comment_id?: string;
  }) => Promise<void>;
  onMarkHelpful: (commentId: string) => Promise<void>;
  onDeleteComment: (commentId: string) => Promise<void>;
}) {
  const [postMode, setPostMode] = useState<"review" | "comment">("review");
  const [rating, setRating] = useState<number>(5);
  const [headline, setHeadline] = useState("");
  const [authorLabel, setAuthorLabel] = useState("");
  const [body, setBody] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const [replyTargetId, setReplyTargetId] = useState<string | null>(null);
  const [replyBody, setReplyBody] = useState("");
  const [busyCommentId, setBusyCommentId] = useState<string | null>(null);

  const topLevel = reviews.filter((r) => !r.parent_comment_id);
  const repliesByParent = new Map<string, ThemeReviewRecord[]>();
  for (const rev of reviews) {
    if (!rev.parent_comment_id) continue;
    const arr = repliesByParent.get(rev.parent_comment_id) ?? [];
    arr.push(rev);
    repliesByParent.set(rev.parent_comment_id, arr);
  }

  const handleMainSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!body.trim()) {
      setFormError("Please enter your review or feedback.");
      return;
    }
    setFormError(null);
    setSubmitting(true);
    try {
      await onSubmitReview({
        ...(postMode === "review" ? { rating } : {}),
        ...(headline.trim() ? { headline: headline.trim() } : {}),
        ...(authorLabel.trim() ? { author_label: authorLabel.trim() } : {}),
        body: body.trim(),
      });
      setBody("");
      setHeadline("");
    } catch (err) {
      setFormError(err instanceof Error ? err.message : "Failed to publish review.");
    } finally {
      setSubmitting(false);
    }
  };

  const handleReplySubmit = async (parentId: string) => {
    if (!replyBody.trim()) return;
    setBusyCommentId(parentId);
    try {
      await onSubmitReview({
        body: replyBody.trim(),
        ...(authorLabel.trim() ? { author_label: authorLabel.trim() } : {}),
        parent_comment_id: parentId,
      });
      setReplyBody("");
      setReplyTargetId(null);
    } finally {
      setBusyCommentId(null);
    }
  };

  const avgDisplay =
    summary.avg_rating_milli > 0 ? (summary.avg_rating_milli / 1000).toFixed(1) : "—";

  return (
    <div className="grid gap-6 lg:grid-cols-12">
      {/* Left: Rating Breakdown & Form */}
      <div className="space-y-4 lg:col-span-5">
        <div className="rounded-xl border border-border bg-card p-5 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <div className="text-3xl font-bold">{avgDisplay}</div>
              <div className="text-xs text-muted-foreground">
                {summary.review_count} {summary.review_count === 1 ? "rating" : "ratings"} ·{" "}
                {summary.comment_count} total posts
              </div>
            </div>
            <div className="flex items-center gap-0.5 text-amber-400">
              {[1, 2, 3, 4, 5].map((s) => (
                <Star
                  key={s}
                  className={cn(
                    "h-4 w-4",
                    summary.avg_rating_milli / 1000 >= s - 0.3
                      ? "fill-amber-400 text-amber-400"
                      : "text-muted-foreground/40",
                  )}
                />
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            {[5, 4, 3, 2, 1].map((star) => {
              const count = summary.rating_histogram[star - 1] ?? 0;
              const pct =
                summary.review_count > 0 ? Math.round((count / summary.review_count) * 100) : 0;
              return (
                <div key={star} className="flex items-center gap-2 text-xs">
                  <span className="w-8 text-muted-foreground">{star}★</span>
                  <div className="h-2 flex-1 overflow-hidden rounded-full bg-muted">
                    <div
                      className="h-full rounded-full bg-amber-400 transition-all"
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                  <span className="w-6 text-right text-muted-foreground">{count}</span>
                </div>
              );
            })}
          </div>
        </div>

        <form onSubmit={handleMainSubmit} className="rounded-xl border border-border bg-card p-5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold">Share Review or Question</h3>
            <div className="inline-flex rounded-lg border border-border p-0.5 text-[11px]">
              <button
                type="button"
                onClick={() => setPostMode("review")}
                className={cn(
                  "rounded-md px-2 py-0.5 font-medium",
                  postMode === "review" ? "bg-primary text-primary-foreground" : "text-muted-foreground",
                )}
              >
                Star Review
              </button>
              <button
                type="button"
                onClick={() => setPostMode("comment")}
                className={cn(
                  "rounded-md px-2 py-0.5 font-medium",
                  postMode === "comment" ? "bg-primary text-primary-foreground" : "text-muted-foreground",
                )}
              >
                Discussion
              </button>
            </div>
          </div>

          {postMode === "review" && (
            <div className="flex items-center gap-1.5">
              <span className="text-xs text-muted-foreground mr-1">Rating:</span>
              {[1, 2, 3, 4, 5].map((star) => (
                <button
                  key={star}
                  type="button"
                  aria-label={`Rate ${star} stars`}
                  onClick={() => setRating(star)}
                  className="p-0.5"
                >
                  <Star
                    className={cn(
                      "h-4 w-4 transition-colors",
                      star <= rating ? "fill-amber-400 text-amber-400" : "text-muted-foreground/40",
                    )}
                  />
                </button>
              ))}
            </div>
          )}

          <input
            type="text"
            value={authorLabel}
            onChange={(e) => setAuthorLabel(e.target.value)}
            placeholder={`Display name (default: ${currentTenantId})`}
            maxLength={64}
            className="h-8 w-full rounded-md border border-border bg-background px-2.5 text-xs"
          />

          <input
            type="text"
            value={headline}
            onChange={(e) => setHeadline(e.target.value)}
            placeholder="Headline (optional)"
            maxLength={140}
            className="h-8 w-full rounded-md border border-border bg-background px-2.5 text-xs"
          />

          <textarea
            value={body}
            onChange={(e) => setBody(e.target.value)}
            placeholder={
              postMode === "review"
                ? "How did this theme fit your site, typography, and conversion goals?"
                : "Ask about section compatibility, layout customization, or localization..."
            }
            rows={4}
            maxLength={2000}
            className="w-full rounded-md border border-border bg-background p-2.5 text-xs"
          />

          {formError && <p className="text-xs text-rose-500">{formError}</p>}

          <button
            type="submit"
            disabled={submitting}
            className="w-full rounded-lg bg-primary px-3 py-2 text-xs font-medium text-primary-foreground hover:opacity-90 disabled:opacity-50"
          >
            {submitting ? "Publishing..." : postMode === "review" ? "Publish Review" : "Post Comment"}
          </button>
        </form>
      </div>

      {/* Right: Threaded Comments List */}
      <div className="space-y-3 lg:col-span-7">
        {topLevel.length === 0 ? (
          <div className="rounded-xl border border-dashed border-border p-10 text-center space-y-1.5">
            <MessageSquare className="mx-auto h-6 w-6 text-muted-foreground/60" />
            <p className="text-sm font-medium">No reviews or discussions yet</p>
            <p className="text-xs text-muted-foreground">
              Be the first workspace owner to rate this theme or start a design thread.
            </p>
          </div>
        ) : (
          topLevel.map((rev) => {
            const replies = repliesByParent.get(rev.comment_id) ?? [];
            const isAuthor = rev.tenant_id === currentTenantId;
            return (
              <div
                key={rev.comment_id}
                className="rounded-xl border border-border bg-card p-4 space-y-2.5"
              >
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="space-y-0.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-xs font-semibold">{rev.author_label}</span>
                      <span className="rounded bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground">
                        {rev.author_role}
                      </span>
                      {typeof rev.rating === "number" && (
                        <span className="inline-flex items-center gap-0.5 text-xs font-medium text-amber-500">
                          <Star className="h-3 w-3 fill-amber-400 text-amber-400" /> {rev.rating}.0
                        </span>
                      )}
                    </div>
                    {rev.headline && <div className="text-sm font-medium">{rev.headline}</div>}
                  </div>
                  <span className="text-[11px] text-muted-foreground">
                    {formatRelativeTime(rev.created_at)}
                  </span>
                </div>

                <p className="text-xs leading-relaxed text-foreground/90 whitespace-pre-line">
                  {rev.body}
                </p>

                <div className="flex flex-wrap items-center gap-2 pt-1">
                  <button
                    type="button"
                    disabled={busyCommentId === rev.comment_id}
                    onClick={async () => {
                      setBusyCommentId(rev.comment_id);
                      try {
                        await onMarkHelpful(rev.comment_id);
                      } finally {
                        setBusyCommentId(null);
                      }
                    }}
                    className="inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-[11px] text-muted-foreground hover:text-foreground"
                  >
                    <ThumbsUp className="h-3 w-3" /> Helpful ({rev.helpful_count})
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      setReplyTargetId((cur) => (cur === rev.comment_id ? null : rev.comment_id))
                    }
                    className="inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-[11px] text-muted-foreground hover:text-foreground"
                  >
                    <CornerDownRight className="h-3 w-3" /> Reply
                  </button>
                  {isAuthor && (
                    <button
                      type="button"
                      disabled={busyCommentId === rev.comment_id}
                      onClick={async () => {
                        setBusyCommentId(rev.comment_id);
                        try {
                          await onDeleteComment(rev.comment_id);
                        } finally {
                          setBusyCommentId(null);
                        }
                      }}
                      className="inline-flex items-center gap-1 rounded-md border border-rose-500/30 px-2 py-1 text-[11px] text-rose-500 hover:bg-rose-500/10"
                    >
                      <Trash2 className="h-3 w-3" /> Delete
                    </button>
                  )}
                </div>

                {replyTargetId === rev.comment_id && (
                  <div className="mt-2 flex gap-2 pl-4 border-l-2 border-border">
                    <input
                      type="text"
                      value={replyBody}
                      onChange={(e) => setReplyBody(e.target.value)}
                      placeholder="Write a threaded reply..."
                      className="h-8 flex-1 rounded-md border border-border bg-background px-2.5 text-xs"
                    />
                    <button
                      type="button"
                      disabled={!replyBody.trim() || busyCommentId === rev.comment_id}
                      onClick={() => void handleReplySubmit(rev.comment_id)}
                      className="h-8 rounded-md bg-primary px-3 text-xs font-medium text-primary-foreground"
                    >
                      Reply
                    </button>
                  </div>
                )}

                {replies.length > 0 && (
                  <div className="mt-2 space-y-2 pl-4 border-l-2 border-border/80">
                    {replies.map((rep) => {
                      const canDelRep = rep.tenant_id === currentTenantId;
                      return (
                        <div key={rep.comment_id} className="rounded-lg bg-muted/40 p-2.5 space-y-1">
                          <div className="flex items-center justify-between text-[11px]">
                            <span className="font-semibold">{rep.author_label}</span>
                            <div className="flex items-center gap-2">
                              <span className="text-muted-foreground">
                                {formatRelativeTime(rep.created_at)}
                              </span>
                              {canDelRep && (
                                <button
                                  type="button"
                                  onClick={() => void onDeleteComment(rep.comment_id)}
                                  className="text-rose-500 hover:underline"
                                >
                                  Delete
                                </button>
                              )}
                            </div>
                          </div>
                          <p className="text-xs text-foreground/90">{rep.body}</p>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
