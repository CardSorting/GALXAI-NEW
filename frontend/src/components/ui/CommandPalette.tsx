// [LAYER: UI]
import { useEffect, useMemo, useRef, useState } from "react";
import {
  AppWindow,
  BarChart3,
  Database,
  ExternalLink,
  Globe,
  Home,
  LayoutTemplate,
  MessageCircle,
  Moon,
  Palette,
  Plus,
  RefreshCw,
  Search,
  Server,
  Settings,
  ShieldCheck,
  Sun,
} from "lucide-react";
import { BUILTIN_CMS_THEMES } from "@/lib/cms-theme-catalog";
import { APP_ROUTES, buildThemeDetailUrl } from "@/lib/routes";
import { resolveBackendPath } from "@/lib/site-urls";
import { cn } from "@/lib/utils";
import type { BuilderApp, NavSection } from "@/types/galxai";

interface CommandItem {
  id: string;
  group: "Navigation" | "Apps" | "Actions";
  label: string;
  hint?: string;
  icon: typeof Plus;
  onSelect: () => void;
}

export type PaletteWorkspaceAction =
  | "open-cms-pages"
  | "open-cms-themes"
  | "open-cms-design"
  | "open-publish";

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  apps: BuilderApp[];
  activeAppId?: string | null;
  theme: "light" | "dark" | "system";
  onNavigate: (section: NavSection) => void;
  onSelectApp: (appId: string) => void;
  onNavigateRoute?: (path: string) => void;
  onOpenWorkspaceAction?: (action: PaletteWorkspaceAction) => void;
  onToggleTheme: () => void;
  onRefreshFabric: () => void;
}

export function CommandPalette({
  open,
  onClose,
  apps,
  activeAppId,
  theme,
  onNavigate,
  onSelectApp,
  onNavigateRoute,
  onOpenWorkspaceAction,
  onToggleTheme,
  onRefreshFabric,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIndex(0);
      window.setTimeout(() => inputRef.current?.focus(), 10);
    }
  }, [open]);

  const items = useMemo<CommandItem[]>(() => {
    const navItems: CommandItem[] = [
      {
        id: "nav-landing",
        group: "Navigation",
        label: "Home",
        hint: "GALXAI Landing Page",
        icon: Home,
        onSelect: () => onNavigate("landing"),
      },
      {
        id: "nav-home",
        group: "Navigation",
        label: "New CMS App",
        hint: "Prompt composer",
        icon: Plus,
        onSelect: () => onNavigate("home"),
      },
      {
        id: "nav-workspace",
        group: "Navigation",
        label: "CMS Studio",
        hint: "Split chat, CMS overlay & live preview",
        icon: AppWindow,
        onSelect: () => onNavigate("workspace"),
      },
      {
        id: "nav-marketplace",
        group: "Navigation",
        label: "Theme Marketplace",
        hint: "32 themes, 10 collections, reviews & demos",
        icon: Palette,
        onSelect: () => onNavigate("marketplace"),
      },
      ...(onNavigateRoute
        ? [
            {
              id: "nav-theme-collections",
              group: "Navigation" as const,
              label: "Theme Collections & Genres",
              hint: "Explore 10 curated collections & professions",
              icon: LayoutTemplate,
              onSelect: () => onNavigateRoute(APP_ROUTES.themeCollections),
            },
            {
              id: "nav-theme-favorites",
              group: "Navigation" as const,
              label: "Saved Favorite Themes",
              hint: "Your bookmarked marketplace themes",
              icon: Palette,
              onSelect: () => onNavigateRoute(`${APP_ROUTES.themes}?favorites=1`),
            },
          ]
        : []),
      {
        id: "nav-shards",
        group: "Navigation",
        label: "Shards & Workload Pools",
        hint: "Federated routing & capacity",
        icon: Server,
        onSelect: () => onNavigate("shards"),
      },
      {
        id: "nav-ledger",
        group: "Navigation",
        label: "Ledger, JoyRide Cache & CAS",
        hint: "Cache efficiency & usage",
        icon: Database,
        onSelect: () => onNavigate("ledger"),
      },
      {
        id: "nav-settings",
        group: "Navigation",
        label: "Settings",
        hint: "Connection, tenant & appearance",
        icon: Settings,
        onSelect: () => onNavigate("settings"),
      },
    ];

    const appItems: CommandItem[] = apps.map((app) => ({
      id: `app-${app.id}`,
      group: "Apps",
      label: app.name,
      hint: app.published?.isPublished
        ? `${app.published.domain ?? "Live"} · v${app.versions.length || 1}`
        : `v${app.versions.length || 1} · ${app.model}`,
      icon: AppWindow,
      onSelect: () => onSelectApp(app.id),
    }));

    const previewItems: CommandItem[] = apps
      .filter((app) => app.published?.isPublished && app.published.slug)
      .flatMap((app) => [
        {
          id: `preview-${app.id}`,
          group: "Actions" as const,
          label: `Open Live Preview: ${app.name}`,
          hint: app.published?.domain ?? app.published?.slug,
          icon: ExternalLink,
          onSelect: () => {
            window.open(
              resolveBackendPath(
                `/v1/cms/sites/${encodeURIComponent(app.published!.slug)}/preview`,
              ),
              "_blank",
              "noopener,noreferrer",
            );
          },
        },
        {
          id: `shop-portal-${app.id}`,
          group: "Actions" as const,
          label: `Open Storefront Shop & Cart: ${app.name}`,
          hint: "Catalog, Cart & Checkout",
          icon: ExternalLink,
          onSelect: () => {
            window.open(
              resolveBackendPath(
                `/v1/cms/sites/${encodeURIComponent(app.published!.slug)}/portal?view=shop`,
              ),
              "_blank",
              "noopener,noreferrer",
            );
          },
        },
        {
          id: `track-orders-${app.id}`,
          group: "Actions" as const,
          label: `Track Customer Orders: ${app.name}`,
          hint: "Public Order Status Lookup",
          icon: ExternalLink,
          onSelect: () => {
            window.open(
              resolveBackendPath(
                `/v1/cms/sites/${encodeURIComponent(app.published!.slug)}/portal?view=track`,
              ),
              "_blank",
              "noopener,noreferrer",
            );
          },
        },
      ]);

    const workspaceActions: CommandItem[] =
      activeAppId && onOpenWorkspaceAction
        ? [
            {
              id: "ws-cms-pages",
              group: "Actions",
              label: "Edit CMS Pages & Sections",
              hint: "CMS Studio",
              icon: LayoutTemplate,
              onSelect: () => onOpenWorkspaceAction("open-cms-pages"),
            },
            {
              id: "ws-cms-themes",
              group: "Actions",
              label: "Browse Microsite Theme Store",
              hint: "Themes & Templates",
              icon: Palette,
              onSelect: () => onOpenWorkspaceAction("open-cms-themes"),
            },
            {
              id: "ws-cms-design",
              group: "Actions",
              label: "Customize CMS Design Presets & Theme",
              hint: "CMS Design",
              icon: Palette,
              onSelect: () => onOpenWorkspaceAction("open-cms-design"),
            },
            {
              id: "ws-publish",
              group: "Actions",
              label: "Publish Site to HEAV3NS-PRESS",
              hint: "Deployment",
              icon: Globe,
              onSelect: () => onOpenWorkspaceAction("open-publish"),
            },
            ...(onNavigateRoute
              ? [
                  {
                    id: "ws-admin",
                    group: "Actions" as const,
                    label: "Open Admin & Catalog Console",
                    hint: "Products, RBAC, Orders, Inventory",
                    icon: ShieldCheck,
                    onSelect: () =>
                      onNavigateRoute(`${APP_ROUTES.admin}/${encodeURIComponent(activeAppId)}`),
                  },
                  {
                    id: "ws-admin-catalog",
                    group: "Actions" as const,
                    label: "Manage Catalog & Product Integrity",
                    hint: "Slugs, Drafts, Publish, Index",
                    icon: ShieldCheck,
                    onSelect: () =>
                      onNavigateRoute(`${APP_ROUTES.admin}/${encodeURIComponent(activeAppId)}?tab=catalog`),
                  },
                  {
                    id: "ws-admin-orders",
                    group: "Actions" as const,
                    label: "Manage Orders & Fulfillment",
                    hint: "Ship, Refund, Promotions",
                    icon: ShieldCheck,
                    onSelect: () =>
                      onNavigateRoute(`${APP_ROUTES.admin}/${encodeURIComponent(activeAppId)}?tab=orders`),
                  },
                  {
                    id: "ws-admin-rbac",
                    group: "Actions" as const,
                    label: "Manage Users & RBAC Roles",
                    hint: "Staff vs Customer permissions",
                    icon: ShieldCheck,
                    onSelect: () =>
                      onNavigateRoute(`${APP_ROUTES.admin}/${encodeURIComponent(activeAppId)}?tab=rbac`),
                  },
                  {
                    id: "ws-analytics",
                    group: "Actions" as const,
                    label: "Open Visitor Analytics",
                    hint: "Traffic, Bio CTR & QR/NFC",
                    icon: BarChart3,
                    onSelect: () =>
                      onNavigateRoute(
                        `${APP_ROUTES.analytics}/${encodeURIComponent(activeAppId)}`,
                      ),
                  },
                  {
                    id: "ws-inbox",
                    group: "Actions" as const,
                    label: "Open Live Messenger Inbox",
                    hint: "Customer chat & drafts",
                    icon: MessageCircle,
                    onSelect: () =>
                      onNavigateRoute(`${APP_ROUTES.inbox}/${encodeURIComponent(activeAppId)}`),
                  },
                ]
              : []),
          ]
        : [];

    const actionItems: CommandItem[] = [
      ...workspaceActions,
      ...previewItems,
      {
        id: "act-theme",
        group: "Actions",
        label: theme === "dark" ? "Switch to Light Theme" : "Switch to Dark Theme",
        hint: "Appearance",
        icon: theme === "dark" ? Sun : Moon,
        onSelect: onToggleTheme,
      },
      {
        id: "act-refresh",
        group: "Actions",
        label: "Refresh Fabric Telemetry",
        hint: "Sync shards, pools & cache",
        icon: RefreshCw,
        onSelect: onRefreshFabric,
      },
    ];

    const q = query.trim().toLowerCase();
    const themeItems: CommandItem[] =
      q.length >= 2 && onNavigateRoute
        ? BUILTIN_CMS_THEMES.filter((t) => {
            const hay = `${t.name} ${t.theme_id} ${t.tagline} ${t.marketplace.genre} ${t.marketplace.professions.join(" ")} ${t.tags.join(" ")}`.toLowerCase();
            return hay.includes(q);
          })
            .slice(0, 6)
            .map((t) => ({
              id: `theme-${t.theme_id}`,
              group: "Actions" as const,
              label: `Theme: ${t.name}`,
              hint: `${t.marketplace.genre.replaceAll("_", " ")} · Live Preview`,
              icon: Palette,
              onSelect: () => onNavigateRoute(buildThemeDetailUrl(t.theme_id)),
            }))
        : [];

    const all = [...appItems, ...navItems, ...actionItems];
    if (!q) return all;
    const filtered = all.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        (item.hint && item.hint.toLowerCase().includes(q)) ||
        item.group.toLowerCase().includes(q),
    );
    return [...filtered, ...themeItems];
  }, [apps, activeAppId, theme, query, onNavigate, onSelectApp, onNavigateRoute, onOpenWorkspaceAction, onToggleTheme, onRefreshFabric]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIndex((i) => (items.length ? (i + 1) % items.length : 0));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIndex((i) =>
          items.length ? (i - 1 + items.length) % items.length : 0,
        );
      } else if (e.key === "Enter" && items[activeIndex]) {
        e.preventDefault();
        items[activeIndex].onSelect();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, items, activeIndex, onClose]);

  if (!open) return null;

  const activeOptionId = items[activeIndex] ? `cmd-opt-${items[activeIndex].id}` : undefined;

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/45 px-4 pt-[14vh] backdrop-blur-[2px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        className="w-full max-w-lg overflow-hidden rounded-2xl border border-border bg-card shadow-2xl"
      >
        <div className="flex items-center gap-2.5 border-b border-border px-4 py-3">
          <Search className="h-4 w-4 text-muted-foreground shrink-0" />
          <input
            ref={inputRef}
            role="combobox"
            aria-expanded="true"
            aria-controls="command-palette-list"
            aria-activedescendant={activeOptionId}
            aria-label="Command search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Jump to app, CMS studio, view, or action…"
            className="w-full bg-transparent text-sm text-foreground placeholder:text-muted-foreground/70 focus:outline-none"
          />
          <kbd className="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">
            ESC
          </kbd>
        </div>

        <div
          id="command-palette-list"
          role="listbox"
          aria-label="Available commands"
          className="max-h-80 overflow-y-auto p-2"
        >
          {items.length === 0 ? (
            <div className="py-8 text-center text-xs text-muted-foreground">
              No matching commands or apps for “{query}”.
            </div>
          ) : (
            <div className="space-y-0.5">
              {items.map((item, idx) => {
                const Icon = item.icon;
                const active = idx === activeIndex;
                return (
                  <button
                    key={item.id}
                    id={`cmd-opt-${item.id}`}
                    type="button"
                    role="option"
                    aria-selected={active}
                    onMouseEnter={() => setActiveIndex(idx)}
                    onClick={() => {
                      item.onSelect();
                      onClose();
                    }}
                    className={cn(
                      "flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2 text-left transition-colors cursor-pointer",
                      active
                        ? "bg-primary/12 text-foreground"
                        : "text-muted-foreground hover:bg-muted/60 hover:text-foreground",
                    )}
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <Icon
                        className={cn(
                          "h-4 w-4 shrink-0",
                          active ? "text-primary" : "text-muted-foreground",
                        )}
                      />
                      <span className="truncate text-xs font-medium text-foreground">
                        {item.label}
                      </span>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      {item.hint && (
                        <span className="text-[11px] text-muted-foreground">
                          {item.hint}
                        </span>
                      )}
                      <span className="rounded bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground">
                        {item.group}
                      </span>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/70 bg-background-lighter/60 px-4 py-2 text-[11px] text-muted-foreground">
          <span>↑↓ Navigate · ↵ Open · Esc Close</span>
          <span>⌘K Palette · ⌘B Sidebar</span>
        </div>
      </div>
    </div>
  );
}
