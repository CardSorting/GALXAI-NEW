// [LAYER: UI]
import {
  ArrowDown,
  ArrowUp,
  FilePlus2,
  GripVertical,
  Search,
} from "lucide-react";
import type { PageBlueprintKind } from "@/lib/micro-cms-sync";
import { cn } from "@/lib/utils";
import type { CmsPageOverlay } from "@/types/galxai";

interface CmsPageTreeSidebarProps {
  pages: CmsPageOverlay[];
  filteredPages: CmsPageOverlay[];
  activePageIdx: number;
  pageQuery: string;
  missingStandardPages: PageBlueprintKind[];
  draggedPageIdx: number | null;
  dragOverPageIdx: number | null;
  onSelectSlug: (slug: string) => void;
  onPageQueryChange: (q: string) => void;
  onAddPage: (kind: "blank" | PageBlueprintKind) => void;
  onAddMissingStandardPages: () => void;
  onMovePage: (index: number, delta: -1 | 1) => void;
  onReorderPage: (fromIndex: number, toIndex: number) => void;
  onSetDraggedPageIdx: (idx: number | null) => void;
  onSetDragOverPageIdx: (idx: number | null) => void;
}

const BLUEPRINTS: readonly PageBlueprintKind[] = [
  "bio",
  "contact",
  "pricing",
  "faq",
  "changelog",
  "about",
  "privacy",
  "cookies",
  "terms",
];

export function CmsPageTreeSidebar({
  pages,
  filteredPages,
  activePageIdx,
  pageQuery,
  missingStandardPages,
  draggedPageIdx,
  dragOverPageIdx,
  onSelectSlug,
  onPageQueryChange,
  onAddPage,
  onAddMissingStandardPages,
  onMovePage,
  onReorderPage,
  onSetDraggedPageIdx,
  onSetDragOverPageIdx,
}: CmsPageTreeSidebarProps) {
  return (
    <aside
      aria-label="Site page tree"
      className="w-full sm:w-56 shrink-0 border-b sm:border-b-0 sm:border-r border-border bg-background-lighter/30 flex flex-col min-h-0 max-h-48 sm:max-h-none"
    >
      <div className="px-3 py-2 border-b border-border/60 space-y-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
            Site Pages
          </span>
          <button
            type="button"
            onClick={() => onAddPage("blank")}
            className="inline-flex items-center gap-1 rounded-md border border-border bg-card px-2 py-0.5 text-[11px] font-medium text-foreground hover:border-primary/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors cursor-pointer"
          >
            <FilePlus2 className="h-3 w-3" aria-hidden="true" />
            <span>Add</span>
          </button>
        </div>
        <div className="flex flex-wrap gap-1">
          {BLUEPRINTS.map((bp) => (
            <button
              key={bp}
              type="button"
              onClick={() => onAddPage(bp)}
              className="rounded-md border border-border/80 bg-background px-1.5 py-0.5 text-[10px] font-medium capitalize text-muted-foreground hover:text-foreground hover:border-primary/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
            >
              + {bp}
            </button>
          ))}
        </div>
        {missingStandardPages.length > 0 && (
          <button
            type="button"
            onClick={onAddMissingStandardPages}
            className="w-full rounded-md border border-primary/30 bg-primary/8 px-2 py-1 text-[10px] font-medium text-primary hover:bg-primary/14 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors cursor-pointer text-left"
          >
            + Add missing standard ({missingStandardPages.join(", ")})
          </button>
        )}
        <div className="relative">
          <Search
            aria-hidden="true"
            className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground"
          />
          <input
            value={pageQuery}
            onChange={(e) => onPageQueryChange(e.target.value)}
            placeholder="Filter pages..."
            aria-label="Filter site pages"
            className="w-full rounded-md border border-border bg-background pl-6 pr-2 py-1 text-[11px] text-foreground placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
        </div>
      </div>
      <div className="flex-1 overflow-y-auto p-2 space-y-1">
        {filteredPages.length === 0 ? (
          <div className="px-2 py-4 text-center text-[11px] text-muted-foreground space-y-1">
            <p>No pages match "{pageQuery}".</p>
            <button
              type="button"
              onClick={() => onPageQueryChange("")}
              className="text-primary underline underline-offset-2 cursor-pointer"
            >
              Clear filter
            </button>
          </div>
        ) : (
          filteredPages.map((p) => {
            const idx = pages.indexOf(p);
            const selected = idx === activePageIdx;
            return (
              <div
                key={`${p.slug}-${idx}`}
                draggable={pages.length > 1}
                onDragStart={(e) => {
                  onSetDraggedPageIdx(idx);
                  e.dataTransfer.effectAllowed = "move";
                  e.dataTransfer.setData("text/plain", p.slug);
                }}
                onDragOver={(e) => {
                  if (draggedPageIdx === null) return;
                  e.preventDefault();
                  onSetDragOverPageIdx(idx);
                }}
                onDrop={(e) => {
                  e.preventDefault();
                  if (draggedPageIdx !== null) {
                    onReorderPage(draggedPageIdx, idx);
                  }
                  onSetDraggedPageIdx(null);
                  onSetDragOverPageIdx(null);
                }}
                onDragEnd={() => {
                  onSetDraggedPageIdx(null);
                  onSetDragOverPageIdx(null);
                }}
                className={cn(
                  "group flex items-center justify-between gap-1 rounded-lg border px-2 py-2 text-left transition-colors",
                  selected
                    ? "border-primary/40 bg-primary/8 text-foreground"
                    : "border-transparent hover:bg-muted/50 text-muted-foreground",
                  dragOverPageIdx === idx &&
                    draggedPageIdx !== idx &&
                    "ring-2 ring-primary/50 border-primary/60",
                )}
              >
                {pages.length > 1 && (
                  <GripVertical
                    aria-hidden="true"
                    className="h-3.5 w-3.5 shrink-0 cursor-grab text-muted-foreground/50 group-hover:text-muted-foreground"
                  />
                )}
                <button
                  type="button"
                  aria-current={selected ? "page" : undefined}
                  onClick={() => onSelectSlug(p.slug)}
                  className="min-w-0 flex-1 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-sm cursor-pointer"
                >
                  <div className="flex items-center gap-1.5">
                    <span className="truncate text-xs font-medium text-foreground">
                      {p.title}
                    </span>
                    {p.translations && Object.keys(p.translations).length > 0 && (
                      <span className="rounded bg-primary/10 px-1 py-0.5 font-mono text-[9px] font-semibold text-primary shrink-0">
                        {Object.keys(p.translations).length}L
                      </span>
                    )}
                  </div>
                  <div className="truncate font-mono text-[10px] text-muted-foreground">
                    /{p.slug}
                  </div>
                </button>
                <div className="flex items-center gap-0.5 opacity-70 group-hover:opacity-100 focus-within:opacity-100">
                  <button
                    type="button"
                    disabled={idx === 0}
                    onClick={() => onMovePage(idx, -1)}
                    aria-label={`Move ${p.title} up`}
                    className="p-0.5 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-xs disabled:opacity-25 cursor-pointer"
                  >
                    <ArrowUp className="h-3 w-3" aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    disabled={idx === pages.length - 1}
                    onClick={() => onMovePage(idx, 1)}
                    aria-label={`Move ${p.title} down`}
                    className="p-0.5 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-xs disabled:opacity-25 cursor-pointer"
                  >
                    <ArrowDown className="h-3 w-3" aria-hidden="true" />
                  </button>
                </div>
              </div>
            );
          })
        )}
      </div>
    </aside>
  );
}
