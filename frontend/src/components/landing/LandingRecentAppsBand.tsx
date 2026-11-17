// [LAYER: UI]
import { Link } from "react-router-dom";
import { ExternalLink, Globe, History, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { APP_ROUTES } from "@/lib/routes";
import { resolveBackendPath } from "@/lib/site-urls";
import { formatRelativeTime } from "@/lib/utils";
import type { BuilderApp } from "@/types/galxai";

interface LandingRecentAppsBandProps {
  apps: BuilderApp[];
  onOpenApp: (appId: string) => void;
  onDeleteApp: (appId: string) => void;
}

/**
 * Displays recently edited CMS apps on the landing view with published-status
 * indicators, direct local preview links, and delete confirmation actions.
 */
export function LandingRecentAppsBand({
  apps,
  onOpenApp,
  onDeleteApp,
}: LandingRecentAppsBandProps) {
  if (apps.length === 0) return null;

  return (
    <section className="mx-auto max-w-6xl px-4 py-10 sm:px-6 border-t border-border/60">
      <div className="flex items-center justify-between gap-2 mb-4">
        <div className="flex items-center gap-2">
          <History className="h-4 w-4 text-primary" aria-hidden="true" />
          <h2 className="text-base font-semibold tracking-tight">
            Jump Back Into Recent CMS Apps
          </h2>
        </div>
        <Link
          to={APP_ROUTES.studio}
          className="text-xs font-medium text-primary hover:underline"
        >
          View all in Studio →
        </Link>
      </div>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {apps.map((app) => (
          <div
            key={app.id}
            className="group flex flex-col justify-between rounded-xl border border-border bg-card p-4 hover:border-primary/40 hover:shadow-xs transition-all"
          >
            <button
              type="button"
              onClick={() => onOpenApp(app.id)}
              className="text-left cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-lg"
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 min-w-0">
                  <span className="text-sm font-semibold text-foreground truncate group-hover:text-primary transition-colors">
                    {app.name}
                  </span>
                  {app.published?.isPublished && (
                    <span className="inline-flex items-center gap-0.5 rounded bg-emerald-500/12 px-1.5 py-0.2 text-[10px] font-medium text-emerald-700 dark:text-emerald-300 shrink-0">
                      <Globe className="h-2.5 w-2.5" aria-hidden="true" />
                      Live
                    </span>
                  )}
                </div>
                <Badge variant="default">v{app.activeVersion}</Badge>
              </div>
              <p className="mt-1.5 text-xs text-muted-foreground line-clamp-2">
                {app.published?.domain
                  ? `${app.published.domain} · ${app.description}`
                  : app.description}
              </p>
            </button>
            <div className="mt-3 pt-2.5 border-t border-border/60 flex items-center justify-between text-[11px] text-muted-foreground">
              <span className="font-mono">{app.model}</span>
              <div className="flex items-center gap-1.5">
                <span>{formatRelativeTime(app.updated_at)}</span>
                {app.published?.isPublished && app.published.slug && (
                  <a
                    href={resolveBackendPath(
                      `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/preview`,
                    )}
                    target="_blank"
                    rel="noreferrer"
                    aria-label={`Open live preview for ${app.name}`}
                    title={`Open live preview for ${app.name}`}
                    className="rounded p-1 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-500/15 transition-colors"
                  >
                    <ExternalLink className="h-3.5 w-3.5" aria-hidden="true" />
                  </a>
                )}
                <button
                  type="button"
                  onClick={() => onDeleteApp(app.id)}
                  aria-label={`Delete ${app.name}`}
                  className="rounded p-1 text-muted-foreground hover:text-destructive hover:bg-muted/60 transition-colors cursor-pointer"
                >
                  <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
              </div>
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}
