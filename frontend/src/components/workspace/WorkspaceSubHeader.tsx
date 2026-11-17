// [LAYER: UI]
import {
  AppWindow,
  BarChart3,
  ChevronRight,
  ExternalLink,
  MessageCircle,
  ShieldCheck,
} from "lucide-react";
import type { ReactNode } from "react";
import { Link, useNavigate } from "react-router-dom";
import { APP_ROUTES, sectionToPath } from "@/lib/routes";
import { resolveBackendPath } from "@/lib/site-urls";
import { cn } from "@/lib/utils";
import type { BuilderApp } from "@/types/galxai";

export type SubAppMode = "workspace" | "admin" | "analytics" | "inbox";

interface WorkspaceSubHeaderProps {
  appId: string;
  apps: BuilderApp[];
  currentMode: SubAppMode;
  subtitle?: string;
  badge?: ReactNode;
  actions?: ReactNode;
}

const MODE_LINKS: {
  id: SubAppMode;
  label: string;
  icon: typeof AppWindow;
  buildPath: (id: string) => string;
}[] = [
  {
    id: "workspace",
    label: "Studio",
    icon: AppWindow,
    buildPath: (id) => sectionToPath("workspace", id),
  },
  {
    id: "admin",
    label: "Admin & Catalog",
    icon: ShieldCheck,
    buildPath: (id) => `${APP_ROUTES.admin}/${encodeURIComponent(id)}`,
  },
  {
    id: "analytics",
    label: "Analytics",
    icon: BarChart3,
    buildPath: (id) => `${APP_ROUTES.analytics}/${encodeURIComponent(id)}`,
  },
  {
    id: "inbox",
    label: "Live Inbox",
    icon: MessageCircle,
    buildPath: (id) => `${APP_ROUTES.inbox}/${encodeURIComponent(id)}`,
  },
];

/**
 * Shared sub-application navigation bar linking Studio Editor, Enterprise Admin/Catalog,
 * Visitor Analytics, and Live Messenger Inbox with direct app-switching breadcrumbs.
 */
export function WorkspaceSubHeader({
  appId,
  apps,
  currentMode,
  subtitle,
  badge,
  actions,
}: WorkspaceSubHeaderProps) {
  const navigate = useNavigate();
  const app = apps.find((a) => a.id === appId) ?? null;
  const activeModeMeta =
    MODE_LINKS.find((m) => m.id === currentMode) ?? MODE_LINKS[1];
  const liveSlug = app?.published?.isPublished ? app.published.slug : null;

  return (
    <div className="border-b border-border bg-card/85 px-4 sm:px-6 py-2.5 space-y-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex items-center gap-1.5 min-w-0 flex-wrap">
          <nav aria-label="Breadcrumb" className="flex items-center gap-1.5 text-xs min-w-0">
            <Link
              to={APP_ROUTES.studio}
              className="rounded px-1 py-0.5 text-muted-foreground hover:text-foreground hover:bg-muted/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              Apps
            </Link>
            <ChevronRight className="h-3.5 w-3.5 text-muted-foreground/60 shrink-0" aria-hidden="true" />
            {apps.length > 1 ? (
              <select
                aria-label="Switch active app"
                value={appId}
                onChange={(e) => {
                  const target = e.target.value;
                  navigate(activeModeMeta.buildPath(target));
                }}
                className="max-w-48 truncate rounded-md border border-border bg-background px-2 py-0.5 text-xs font-semibold text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
              >
                {apps.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name}
                  </option>
                ))}
                {!app && <option value={appId}>{appId}</option>}
              </select>
            ) : (
              <span className="truncate font-semibold text-foreground max-w-48">
                {app?.name ?? appId}
              </span>
            )}
            <ChevronRight className="h-3.5 w-3.5 text-muted-foreground/60 shrink-0" aria-hidden="true" />
            <span className="font-medium text-foreground truncate">
              {activeModeMeta.label}
            </span>
          </nav>
          {badge}
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {liveSlug && (
            <>
              <a
                href={resolveBackendPath(
                  `/v1/cms/sites/${encodeURIComponent(liveSlug)}/portal?view=shop`,
                )}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex h-7 items-center gap-1 rounded-lg border border-border bg-background px-2.5 text-[11px] font-medium text-foreground hover:bg-muted/70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <span>Shop Portal</span>
                <ExternalLink className="h-3 w-3 text-muted-foreground" aria-hidden="true" />
              </a>
              <a
                href={resolveBackendPath(
                  `/v1/cms/sites/${encodeURIComponent(liveSlug)}/portal?view=track`,
                )}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex h-7 items-center gap-1 rounded-lg border border-border bg-background px-2.5 text-[11px] font-medium text-foreground hover:bg-muted/70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <span>Track Order</span>
                <ExternalLink className="h-3 w-3 text-muted-foreground" aria-hidden="true" />
              </a>
              <a
                href={resolveBackendPath(
                  `/v1/cms/sites/${encodeURIComponent(liveSlug)}/preview`,
                )}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex h-7 items-center gap-1 rounded-lg border border-border bg-background px-2.5 text-[11px] font-medium text-foreground hover:bg-muted/70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <span>Live Site</span>
                <ExternalLink className="h-3 w-3 text-muted-foreground" aria-hidden="true" />
              </a>
            </>
          )}
          {actions}
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2">
        <nav
          aria-label="Application surface switcher"
          className="flex items-center gap-1 overflow-x-auto no-scrollbar rounded-lg border border-border bg-background p-0.5"
        >
          {MODE_LINKS.map((m) => {
            const Icon = m.icon;
            const active = currentMode === m.id;
            return (
              <Link
                key={m.id}
                to={m.buildPath(appId)}
                aria-current={active ? "page" : undefined}
                className={cn(
                  "inline-flex items-center gap-1.5 whitespace-nowrap rounded-md px-2.5 py-1 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  active
                    ? "bg-primary/12 text-primary font-semibold"
                    : "text-muted-foreground hover:text-foreground hover:bg-muted/50",
                )}
              >
                <Icon className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                <span>{m.label}</span>
              </Link>
            );
          })}
        </nav>
        {subtitle && (
          <span className="text-[11px] text-muted-foreground hidden sm:inline">
            {subtitle}
          </span>
        )}
      </div>
    </div>
  );
}
