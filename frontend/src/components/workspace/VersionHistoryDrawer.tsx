// [LAYER: UI]
import { useEffect, useState } from "react";
import { Bookmark, History, RotateCcw, X } from "lucide-react";
import { cn, formatRelativeTime } from "@/lib/utils";
import type { BuilderApp } from "@/types/galxai";

interface VersionHistoryDrawerProps {
  open: boolean;
  onClose: () => void;
  app: BuilderApp;
  onSelectVersion: (version: number) => void;
  onToggleBookmark: (version: number) => void;
}

export function VersionHistoryDrawer({
  open,
  onClose,
  app,
  onSelectVersion,
  onToggleBookmark,
}: VersionHistoryDrawerProps) {
  const [onlyBookmarked, setOnlyBookmarked] = useState(false);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const versions = [...app.versions]
    .reverse()
    .filter((v) => (!onlyBookmarked ? true : Boolean(v.bookmarked)));

  return (
    <div
      className="fixed inset-0 z-40 flex justify-end bg-black/35 backdrop-blur-[1px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Version History"
        className="flex h-full w-full max-w-sm flex-col border-l border-border bg-card shadow-xl"
      >
        <div className="flex h-12 items-center justify-between border-b border-border px-4">
          <div className="flex items-center gap-2">
            <History className="h-4 w-4 text-primary" />
            <span className="text-sm font-semibold text-foreground">
              Version History
            </span>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close version history"
            className="rounded-md p-1 text-muted-foreground hover:bg-muted hover:text-foreground"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex items-center justify-between border-b border-border/70 px-4 py-2 text-xs">
          <span className="text-muted-foreground">
            {app.versions.length} snapshot{app.versions.length === 1 ? "" : "s"}
          </span>
          <button
            type="button"
            onClick={() => setOnlyBookmarked((v) => !v)}
            className={cn(
              "flex items-center gap-1 rounded-md px-2 py-1 font-medium transition-colors",
              onlyBookmarked
                ? "bg-primary/12 text-primary"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <Bookmark className="h-3 w-3" />
            <span>Bookmarked</span>
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-3 space-y-2">
          {versions.length === 0 ? (
            <p className="py-8 text-center text-xs text-muted-foreground">
              {onlyBookmarked
                ? "No bookmarked versions yet."
                : "No version snapshots recorded yet."}
            </p>
          ) : (
            versions.map((v) => {
              const isCurrent = app.activeVersion === v.version;
              return (
                <div
                  key={v.version}
                  className={cn(
                    "rounded-xl border p-3 space-y-2 transition-colors",
                    isCurrent
                      ? "border-primary/40 bg-primary/5"
                      : "border-border bg-background/60",
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <span className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] font-semibold text-foreground">
                        v{v.version}
                      </span>
                      {isCurrent && (
                        <span className="text-[10px] font-medium text-primary">
                          Active
                        </span>
                      )}
                    </div>
                    <div className="flex items-center gap-1">
                      <span className="text-[11px] text-muted-foreground">
                        {formatRelativeTime(v.created_at)}
                      </span>
                      <button
                        type="button"
                        onClick={() => onToggleBookmark(v.version)}
                        title={v.bookmarked ? "Remove bookmark" : "Bookmark milestone"}
                        className={cn(
                          "rounded p-1 transition-colors",
                          v.bookmarked
                            ? "text-amber-500"
                            : "text-muted-foreground hover:text-foreground",
                        )}
                      >
                        <Bookmark
                          className={cn("h-3.5 w-3.5", v.bookmarked && "fill-current")}
                        />
                      </button>
                    </div>
                  </div>

                  <p className="text-xs text-foreground line-clamp-2">{v.prompt}</p>

                  <div className="flex items-center justify-between pt-0.5">
                    <span className="font-mono text-[10px] text-muted-foreground">
                      {v.model}
                      {v.shard_id ? ` · ${v.shard_id}` : ""}
                    </span>
                    {!isCurrent && (
                      <button
                        type="button"
                        onClick={() => onSelectVersion(v.version)}
                        className="flex items-center gap-1 text-[11px] font-medium text-primary hover:underline"
                      >
                        <RotateCcw className="h-3 w-3" />
                        <span>Restore</span>
                      </button>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}

