// [LAYER: UI]
import { useEffect, useMemo, useState } from "react";
import {
  Activity,
  AppWindow,
  BarChart3,
  ChevronLeft,
  ChevronRight,
  Database,
  Home,
  Layers,
  MessageCircle,
  Moon,
  Palette,
  Plus,
  Search,
  Server,
  Settings,
  ShieldCheck,
  Sun,
  Trash2,
  X,
} from "lucide-react";
import { Link, useLocation } from "react-router-dom";
import { APP_ROUTES } from "@/lib/routes";
import { cn, formatRelativeTime } from "@/lib/utils";
import type { BuilderApp, NavSection } from "@/types/galxai";

interface AppSidebarProps {
  activeSection: NavSection;
  onNavigate: (section: NavSection) => void;
  apps: BuilderApp[];
  activeAppId: string | null;
  onSelectApp: (appId: string) => void;
  onDeleteApp: (appId: string) => void;
  collapsed: boolean;
  onToggleCollapse: () => void;
  mobileOpen: boolean;
  onCloseMobile: () => void;
  onOpenCommandPalette: () => void;
  connectionStatus: "live" | "simulation";
  theme: "light" | "dark" | "system";
  onToggleTheme: () => void;
}

const WORKSPACE_NAV_ITEMS: { id: NavSection; label: string; icon: typeof Plus }[] = [
  { id: "landing", label: "Home", icon: Home },
  { id: "home", label: "Apps & Studio", icon: Plus },
  { id: "workspace", label: "CMS Editor", icon: AppWindow },
  { id: "marketplace", label: "Theme Marketplace", icon: Palette },
];

const INFRA_NAV_ITEMS: { id: NavSection; label: string; icon: typeof Plus }[] = [
  { id: "shards", label: "Shards & Pools", icon: Server },
  { id: "ledger", label: "Ledger & Cache", icon: Database },
  { id: "settings", label: "Settings", icon: Settings },
];

export function AppSidebar({
  activeSection,
  onNavigate,
  apps,
  activeAppId,
  onSelectApp,
  onDeleteApp,
  collapsed,
  onToggleCollapse,
  mobileOpen,
  onCloseMobile,
  onOpenCommandPalette,
  connectionStatus,
  theme,
  onToggleTheme,
}: AppSidebarProps) {
  const [appQuery, setAppQuery] = useState("");
  const location = useLocation();
  const pathname = location.pathname;
  const activeApp = useMemo(
    () => apps.find((a) => a.id === activeAppId) ?? apps[0] ?? null,
    [apps, activeAppId],
  );

  useEffect(() => {
    if (!mobileOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onCloseMobile();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mobileOpen, onCloseMobile]);

  const filteredApps = useMemo(() => {
    const q = appQuery.trim().toLowerCase();
    if (!q) return apps;
    return apps.filter(
      (a) =>
        a.name.toLowerCase().includes(q) ||
        a.model.toLowerCase().includes(q),
    );
  }, [apps, appQuery]);

  const sidebarContent = (isMobile: boolean) => {
    const isCollapsed = !isMobile && collapsed;
    return (
      <aside
        aria-label="Primary navigation"
        className={cn(
          "flex h-full flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground transition-[width] duration-200 select-none shrink-0",
          isCollapsed ? "w-14" : "w-64",
        )}
      >
        {/* Top Brand Bar */}
        <div className="flex h-12 items-center justify-between px-3 border-b border-sidebar-border/60">
          {!isCollapsed && (
            <button
              type="button"
              onClick={() => {
                onNavigate("landing");
                if (isMobile) onCloseMobile();
              }}
              className="flex items-center gap-2 text-left rounded-md focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              <div className="flex h-6 w-6 items-center justify-center rounded-md bg-primary text-primary-foreground shadow-xs">
                <Layers className="h-3.5 w-3.5" />
              </div>
              <div className="flex flex-col leading-none">
                <span className="text-sm font-semibold tracking-tight">
                  GALXAI
                </span>
                <span className="text-[10px] text-muted-foreground">
                  App Studio
                </span>
              </div>
            </button>
          )}
          {isMobile ? (
            <button
              type="button"
              onClick={onCloseMobile}
              aria-label="Close navigation menu"
              className="ml-auto flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-accent-foreground transition-colors"
            >
              <X className="h-4 w-4" />
            </button>
          ) : (
            <button
              type="button"
              onClick={onToggleCollapse}
              title={isCollapsed ? "Expand sidebar (⌘B)" : "Collapse sidebar (⌘B)"}
              aria-label={isCollapsed ? "Expand sidebar" : "Collapse sidebar"}
              className="ml-auto flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-accent-foreground transition-colors"
            >
              {isCollapsed ? (
                <ChevronRight className="h-4 w-4" />
              ) : (
                <ChevronLeft className="h-4 w-4" />
              )}
            </button>
          )}
        </div>

        {/* Quick Command Search Trigger */}
        <div className="px-2 pt-2">
          <button
            type="button"
            onClick={() => {
              onOpenCommandPalette();
              if (isMobile) onCloseMobile();
            }}
            title="Command Palette (⌘K)"
            aria-label="Open command palette"
            className={cn(
              "flex w-full items-center gap-2 rounded-lg border border-sidebar-border bg-background/60 px-2.5 py-1.5 text-xs text-muted-foreground hover:bg-background hover:text-foreground transition-colors",
              isCollapsed && "justify-center px-0",
            )}
          >
            <Search className="h-3.5 w-3.5 shrink-0" />
            {!isCollapsed && (
              <>
                <span className="flex-1 text-left">Quick jump…</span>
                <kbd className="rounded border border-border bg-muted px-1 py-0.2 font-mono text-[10px]">
                  ⌘K
                </kbd>
              </>
            )}
          </button>
        </div>

        {/* Primary Navigation */}
        <nav className="flex flex-col gap-0.5 p-2" aria-label="Workspace views">
          {!isCollapsed && (
            <div className="px-2.5 pb-0.5 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/80">
              Workspace
            </div>
          )}
          {WORKSPACE_NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isSubAppRoute =
              pathname.startsWith(APP_ROUTES.admin) ||
              pathname.startsWith(APP_ROUTES.analytics) ||
              pathname.startsWith(APP_ROUTES.inbox);
            const isActive = activeSection === item.id && !isSubAppRoute;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  onNavigate(item.id);
                  if (isMobile) onCloseMobile();
                }}
                aria-current={isActive ? "page" : undefined}
                title={isCollapsed ? item.label : undefined}
                aria-label={item.label}
                className={cn(
                  "flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-[13px] font-medium transition-colors cursor-pointer",
                  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  isActive
                    ? "bg-sidebar-accent text-sidebar-accent-foreground"
                    : "text-muted-foreground hover:bg-sidebar-accent/50 hover:text-sidebar-foreground",
                  isCollapsed && "justify-center px-0 py-2",
                )}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!isCollapsed && <span>{item.label}</span>}
              </button>
            );
          })}

          {!isCollapsed && (
            <div className="px-2.5 pt-2.5 pb-0.5 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/80">
              Infrastructure
            </div>
          )}
          {isCollapsed && <div className="my-1 border-t border-sidebar-border/60" />}
          {INFRA_NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeSection === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  onNavigate(item.id);
                  if (isMobile) onCloseMobile();
                }}
                aria-current={isActive ? "page" : undefined}
                title={isCollapsed ? item.label : undefined}
                aria-label={item.label}
                className={cn(
                  "flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-[13px] font-medium transition-colors cursor-pointer",
                  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  isActive
                    ? "bg-sidebar-accent text-sidebar-accent-foreground"
                    : "text-muted-foreground hover:bg-sidebar-accent/50 hover:text-sidebar-foreground",
                  isCollapsed && "justify-center px-0 py-2",
                )}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!isCollapsed && <span>{item.label}</span>}
              </button>
            );
          })}
        </nav>

        {/* Active App Context Sub-Navigation (expanded AND collapsed quick-icons) */}
        {activeApp && (
          <div className="px-2 pb-1">
            {!isCollapsed ? (
              <div className="px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/80 truncate">
                {activeApp.name}
              </div>
            ) : (
              <div className="my-1 border-t border-sidebar-border/60" />
            )}
            <nav aria-label="Active app workspace" className="flex flex-col gap-0.5">
              {[
                {
                  to: `${APP_ROUTES.admin}/${encodeURIComponent(activeApp.id)}`,
                  prefix: APP_ROUTES.admin,
                  label: "Admin & Catalog",
                  icon: ShieldCheck,
                },
                {
                  to: `${APP_ROUTES.analytics}/${encodeURIComponent(activeApp.id)}`,
                  prefix: APP_ROUTES.analytics,
                  label: "Visitor Analytics",
                  icon: BarChart3,
                },
                {
                  to: `${APP_ROUTES.inbox}/${encodeURIComponent(activeApp.id)}`,
                  prefix: APP_ROUTES.inbox,
                  label: "Live Inbox",
                  icon: MessageCircle,
                },
              ].map((sub) => {
                const SubIcon = sub.icon;
                const active = pathname.startsWith(sub.prefix);
                return (
                  <Link
                    key={sub.prefix}
                    to={sub.to}
                    title={isCollapsed ? `${activeApp.name}: ${sub.label}` : undefined}
                    aria-label={sub.label}
                    onClick={() => {
                      if (isMobile) onCloseMobile();
                    }}
                    aria-current={active ? "page" : undefined}
                    className={cn(
                      "flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-xs font-medium transition-colors",
                      "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                      active
                        ? "bg-primary/12 text-primary font-semibold"
                        : "text-muted-foreground hover:bg-sidebar-accent/50 hover:text-sidebar-foreground",
                      isCollapsed && "justify-center px-0 py-2",
                    )}
                  >
                    <SubIcon className="h-3.5 w-3.5 shrink-0" />
                    {!isCollapsed && <span className="truncate">{sub.label}</span>}
                  </Link>
                );
              })}
            </nav>
          </div>
        )}

        {/* Apps List */}
        {!isCollapsed && (
          <div className="mt-1 flex-1 flex flex-col min-h-0 px-2 pb-2">
            <div className="flex items-center justify-between px-2.5 py-1.5">
              <span className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground/80">
                Your Apps ({apps.length})
              </span>
              <button
                type="button"
                onClick={() => {
                  onNavigate("home");
                  if (isMobile) onCloseMobile();
                }}
                title="Create new app"
                aria-label="Create new app"
                className="rounded p-0.5 text-muted-foreground hover:bg-sidebar-accent hover:text-foreground transition-colors"
              >
                <Plus className="h-3.5 w-3.5" />
              </button>
            </div>

            {apps.length >= 3 && (
              <div className="px-1 pb-1.5">
                <input
                  value={appQuery}
                  onChange={(e) => setAppQuery(e.target.value)}
                  placeholder="Filter apps…"
                  aria-label="Filter your apps"
                  className="w-full rounded-md border border-sidebar-border bg-background/60 px-2.5 py-1 text-xs text-foreground placeholder:text-muted-foreground/70 focus:outline-none focus:border-ring"
                />
              </div>
            )}

            <div className="flex-1 overflow-y-auto">
              {apps.length === 0 ? (
                <p className="px-2.5 py-2 text-xs text-muted-foreground/70 leading-relaxed">
                  No apps yet. Describe an idea on New CMS App to build your first site.
                </p>
              ) : filteredApps.length === 0 ? (
                <p className="px-2.5 py-2 text-xs text-muted-foreground/70">
                  No apps match “{appQuery}”.
                </p>
              ) : (
                <div className="flex flex-col gap-0.5">
                  {filteredApps.map((app) => {
                    const isSelected =
                      activeSection === "workspace" && activeAppId === app.id;
                    return (
                      <div
                        key={app.id}
                        className={cn(
                          "group relative flex items-center rounded-lg transition-colors",
                          isSelected
                            ? "bg-sidebar-accent text-sidebar-accent-foreground"
                            : "hover:bg-sidebar-accent/50",
                        )}
                      >
                        <button
                          type="button"
                          onClick={() => {
                            onSelectApp(app.id);
                            if (isMobile) onCloseMobile();
                          }}
                          className="flex flex-1 min-w-0 flex-col gap-0.5 px-2.5 py-2 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-lg"
                        >
                          <div className="flex items-center justify-between gap-2 pr-5">
                            <div className="flex items-center gap-2 min-w-0">
                              <span
                                className={cn(
                                  "h-1.5 w-1.5 rounded-full shrink-0",
                                  app.status === "Succeeded" && "bg-emerald-500",
                                  (app.status === "Streaming" ||
                                    app.status === "Queued") &&
                                    "bg-primary animate-pulse",
                                  app.status === "Failed" && "bg-destructive",
                                )}
                              />
                              <span className="truncate text-xs font-medium text-sidebar-foreground">
                                {app.name}
                              </span>
                              {app.published?.isPublished && (
                                <span className="rounded bg-emerald-500/12 px-1 py-0.2 text-[9px] font-medium text-emerald-700 dark:text-emerald-300 shrink-0">
                                  Live
                                </span>
                              )}
                            </div>
                            <span className="rounded bg-background/70 px-1 py-0.2 font-mono text-[10px] text-muted-foreground shrink-0">
                              v{app.versions.length || 1}
                            </span>
                          </div>
                          <div className="flex items-center justify-between pl-3.5 text-[10px] text-muted-foreground">
                            <span className="font-mono truncate">{app.model}</span>
                            <span className="shrink-0">
                              {formatRelativeTime(app.updated_at)}
                            </span>
                          </div>
                        </button>
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            onDeleteApp(app.id);
                          }}
                          title={`Delete ${app.name}`}
                          aria-label={`Delete ${app.name}`}
                          className="absolute right-1.5 top-2 rounded p-1 text-muted-foreground opacity-100 sm:opacity-0 sm:group-hover:opacity-100 sm:focus:opacity-100 hover:bg-destructive/10 hover:text-destructive transition-all"
                        >
                          <Trash2 className="h-3 w-3" />
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        )}

        {isCollapsed && <div className="flex-1" />}

        {/* Bottom Status & Theme */}
        <div className="border-t border-sidebar-border/60 p-2 flex items-center justify-between gap-1">
          {!isCollapsed && (
            <button
              type="button"
              onClick={() => {
                onNavigate("settings");
                if (isMobile) onCloseMobile();
              }}
              title="Configure fabric connection"
              className="flex items-center gap-1.5 rounded-md px-2 py-1 text-[11px] text-muted-foreground hover:bg-sidebar-accent hover:text-foreground transition-colors"
            >
              <Activity
                className={cn(
                  "h-3 w-3",
                  connectionStatus === "live"
                    ? "text-emerald-500"
                    : "text-primary",
                )}
              />
              <span>
                {connectionStatus === "live" ? "Live API" : "Local Simulation"}
              </span>
            </button>
          )}
          <button
            type="button"
            onClick={onToggleTheme}
            title="Toggle theme"
            aria-label="Toggle theme"
            className={cn(
              "flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-accent-foreground transition-colors",
              isCollapsed && "mx-auto",
            )}
          >
            {theme === "dark" ? (
              <Sun className="h-3.5 w-3.5" />
            ) : (
              <Moon className="h-3.5 w-3.5" />
            )}
          </button>
        </div>
      </aside>
    );
  };

  return (
    <>
      {/* Desktop persistent sidebar */}
      <div className="hidden md:block h-full shrink-0">
        {sidebarContent(false)}
      </div>

      {/* Mobile slide-over drawer */}
      {mobileOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Navigation menu"
          className="fixed inset-0 z-40 flex md:hidden bg-black/45 backdrop-blur-[1px]"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) onCloseMobile();
          }}
        >
          <div className="h-full shadow-2xl">{sidebarContent(true)}</div>
        </div>
      )}
    </>
  );
}
