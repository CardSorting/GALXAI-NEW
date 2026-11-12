// [LAYER: UI]
import { useEffect, useMemo, useRef, useState } from "react";
import {
  AppWindow,
  Database,
  Home,
  Moon,
  Plus,
  RefreshCw,
  Search,
  Server,
  Settings,
  Sun,
} from "lucide-react";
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

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  apps: BuilderApp[];
  theme: "light" | "dark" | "system";
  onNavigate: (section: NavSection) => void;
  onSelectApp: (appId: string) => void;
  onToggleTheme: () => void;
  onRefreshFabric: () => void;
}

export function CommandPalette({
  open,
  onClose,
  apps,
  theme,
  onNavigate,
  onSelectApp,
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
        label: "New App",
        hint: "Prompt composer",
        icon: Plus,
        onSelect: () => onNavigate("home"),
      },
      {
        id: "nav-workspace",
        group: "Navigation",
        label: "App Builder",
        hint: "Split chat & live preview",
        icon: AppWindow,
        onSelect: () => onNavigate("workspace"),
      },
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
      hint: `v${app.versions.length || 1} · ${app.model}`,
      icon: AppWindow,
      onSelect: () => onSelectApp(app.id),
    }));

    const actionItems: CommandItem[] = [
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

    const all = [...appItems, ...navItems, ...actionItems];
    const q = query.trim().toLowerCase();
    if (!q) return all;
    return all.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        (item.hint && item.hint.toLowerCase().includes(q)) ||
        item.group.toLowerCase().includes(q),
    );
  }, [apps, theme, query, onNavigate, onSelectApp, onToggleTheme, onRefreshFabric]);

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
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Jump to app, view, or action…"
            className="w-full bg-transparent text-sm text-foreground placeholder:text-muted-foreground/70 focus:outline-none"
          />
          <kbd className="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">
            ESC
          </kbd>
        </div>

        <div className="max-h-80 overflow-y-auto p-2">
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
                    type="button"
                    onMouseEnter={() => setActiveIndex(idx)}
                    onClick={() => {
                      item.onSelect();
                      onClose();
                    }}
                    className={cn(
                      "flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2 text-left transition-colors",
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
      </div>
    </div>
  );
}
