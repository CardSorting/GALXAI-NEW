// [LAYER: UI]
import {
  describePageNavLocation,
  describePageSeoStatus,
  normalizeNavPlacement,
  type SiteNavigationPlan,
} from "@/lib/cms-nav";
import { cn } from "@/lib/utils";
import type { CmsNavPlacement, CmsPageOverlay } from "@/types/galxai";

interface CmsPageNavControlsProps {
  page: CmsPageOverlay;
  navPlan: SiteNavigationPlan;
  onUpdate: (patch: Partial<CmsPageOverlay>) => void;
}

const PLACEMENTS: { id: CmsNavPlacement; label: string }[] = [
  { id: "auto", label: "Auto" },
  { id: "header", label: "Header" },
  { id: "footer", label: "Footer" },
  { id: "hidden", label: "Unlisted" },
];

export function CmsPageNavControls({
  page,
  navPlan,
  onUpdate,
}: CmsPageNavControlsProps) {
  return (
    <div className="rounded-lg border border-border bg-background-lighter/60 p-3 space-y-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[11px] font-semibold text-foreground">
          Navigation &amp; Routing
        </span>
        <span className="text-[10px] text-primary font-medium">
          {describePageNavLocation(page, navPlan)}
        </span>
      </div>
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
        <div className="space-y-1">
          <span className="text-[10px] font-medium text-muted-foreground">
            Placement
          </span>
          <div className="flex items-center gap-1" role="group" aria-label="Navigation placement">
            {PLACEMENTS.map((opt) => {
              const active = normalizeNavPlacement(page) === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  aria-pressed={active}
                  onClick={() => onUpdate({ nav_placement: opt.id })}
                  className={cn(
                    "flex-1 rounded-md border px-2 py-1 text-[10px] font-medium transition-colors cursor-pointer",
                    active
                      ? "border-primary bg-primary/12 text-primary"
                      : "border-border bg-card text-muted-foreground hover:text-foreground",
                  )}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>
        <label className="space-y-1 block">
          <span className="text-[10px] font-medium text-muted-foreground">
            Nav Group (Footer &amp; More Menu)
          </span>
          <input
            type="text"
            value={page.nav_group ?? ""}
            placeholder="e.g. Product, Guides, Company"
            onChange={(e) => onUpdate({ nav_group: e.target.value })}
            onBlur={() =>
              onUpdate({ nav_group: page.nav_group?.trim() || undefined })
            }
            className="w-full rounded-md border border-border bg-card px-2.5 py-1 text-xs text-foreground focus:border-primary focus:outline-none"
          />
        </label>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2 text-[10px] text-muted-foreground border-t border-border/60 pt-2">
        <span>Discoverability &amp; SEO</span>
        <span className="font-mono text-right">{describePageSeoStatus(page)}</span>
      </div>
    </div>
  );
}
