// [LAYER: UI]
import { Link } from "react-router-dom";
import {
  ExternalLink,
  Eye,
  LayoutTemplate,
  Lock,
  Palette,
  QrCode,
  Sparkles,
} from "lucide-react";
import { resolveBackendOrigin, resolveBackendPath } from "@/lib/site-urls";
import { cn } from "@/lib/utils";
import type { BioQrTarget } from "@/components/workspace/BioQrModal";

export type StudioSection = "pages" | "themes" | "design";

interface CmsStudioTopBarProps {
  section: StudioSection;
  onSelectSection: (section: StudioSection) => void;
  pageCount: number;
  activeThemeName?: string;
  siteTitle: string;
  appId: string;
  publishedSlug?: string;
  syncStatus: "idle" | "saving" | "saved" | "local";
  onOpenPreview?: () => void;
  onOpenBioQr: (target: BioQrTarget) => void;
}

export function CmsStudioTopBar({
  section,
  onSelectSection,
  pageCount,
  activeThemeName,
  siteTitle,
  appId,
  publishedSlug,
  syncStatus,
  onOpenPreview,
  onOpenBioQr,
}: CmsStudioTopBarProps) {
  return (
    <div className="flex items-center justify-between gap-2 border-b border-border px-4 py-2 bg-background-lighter/60 shrink-0 flex-wrap">
      <div
        role="tablist"
        aria-label="CMS Studio sections"
        className="flex items-center gap-1 rounded-lg border border-border bg-background p-0.5"
      >
        <button
          type="button"
          role="tab"
          aria-selected={section === "pages"}
          onClick={() => onSelectSection("pages")}
          className={cn(
            "flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
            section === "pages"
              ? "bg-card text-foreground shadow-2xs border border-border/60"
              : "text-muted-foreground hover:text-foreground",
          )}
        >
          <LayoutTemplate className="h-3.5 w-3.5" />
          <span>Pages ({pageCount})</span>
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={section === "themes"}
          onClick={() => onSelectSection("themes")}
          className={cn(
            "flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
            section === "themes"
              ? "bg-card text-foreground shadow-2xs border border-border/60"
              : "text-muted-foreground hover:text-foreground",
          )}
        >
          <Sparkles className="h-3.5 w-3.5 text-primary" />
          <span>Themes</span>
          {activeThemeName && (
            <span className="hidden md:inline rounded bg-primary/10 px-1.5 py-0.2 text-[10px] text-primary">
              {activeThemeName}
            </span>
          )}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={section === "design"}
          onClick={() => onSelectSection("design")}
          className={cn(
            "flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
            section === "design"
              ? "bg-card text-foreground shadow-2xs border border-border/60"
              : "text-muted-foreground hover:text-foreground",
          )}
        >
          <Palette className="h-3.5 w-3.5" />
          <span>Customize</span>
        </button>
      </div>

      <div className="flex items-center gap-2 flex-wrap">
        {syncStatus !== "idle" && (
          <span
            aria-live="polite"
            className={cn(
              "rounded-full border px-2 py-0.5 text-[10px] font-medium",
              syncStatus === "saving" &&
                "border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-300",
              syncStatus === "saved" &&
                "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
              syncStatus === "local" &&
                "border-border bg-muted/60 text-muted-foreground",
            )}
          >
            {syncStatus === "saving"
              ? "Syncing…"
              : syncStatus === "saved"
                ? "Synced"
                : "Local draft"}
          </span>
        )}
        {onOpenPreview && (
          <button
            type="button"
            onClick={onOpenPreview}
            className="inline-flex items-center gap-1 rounded-full border border-border bg-card px-2.5 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 transition-colors cursor-pointer"
          >
            <Eye className="h-2.5 w-2.5 text-primary" />
            <span>Open Canvas</span>
          </button>
        )}
        {publishedSlug && (
          <>
            <a
              href={resolveBackendPath(`/v1/cms/sites/${encodeURIComponent(publishedSlug)}/preview`)}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1 rounded-full border border-primary/30 bg-primary/10 px-2.5 py-0.5 text-[10px] font-medium text-primary hover:bg-primary/15 transition-colors"
            >
              <span>Preview Site</span>
              <ExternalLink className="h-2.5 w-2.5" />
            </a>
            <a
              href={resolveBackendPath(`/v1/cms/sites/${encodeURIComponent(publishedSlug)}/bio`)}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1 rounded-full border border-border bg-card px-2.5 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 transition-colors"
            >
              <span>Link in Bio</span>
              <ExternalLink className="h-2.5 w-2.5" />
            </a>
            <button
              type="button"
              onClick={() =>
                onOpenBioQr({
                  label: `${siteTitle} · Link in Bio`,
                  url: `${resolveBackendOrigin()}/v1/cms/sites/${encodeURIComponent(publishedSlug)}/bio`,
                  publishedSlug,
                })
              }
              className="inline-flex items-center gap-1 rounded-full border border-border bg-card px-2.5 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 transition-colors cursor-pointer"
            >
              <QrCode className="h-2.5 w-2.5 text-primary" />
              <span>Bio QR</span>
            </button>
            {appId && (
              <Link
                to={`/analytics/${encodeURIComponent(appId)}`}
                className="inline-flex items-center gap-1 rounded-full border border-border bg-card px-2.5 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 transition-colors"
              >
                <span>Analytics</span>
              </Link>
            )}
          </>
        )}
        <span className="hidden sm:inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-0.5 text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
          <Lock className="h-3 w-3" />
          <span>Core Immutable</span>
        </span>
      </div>
    </div>
  );
}
