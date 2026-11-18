// [LAYER: UI]
import { ArrowRight, Globe, Layers, Plus, Sparkles } from "lucide-react";
import { BUILTIN_CMS_THEMES } from "@/lib/cms-theme-catalog";
import { extractMicroThemeFromFiles } from "@/lib/micro-cms-sync";
import type { BuilderApp } from "@/types/galxai";

interface ThemeSiteContextBarProps {
  apps: BuilderApp[];
  selectedAppId: string;
  onSelectAppId: (appId: string) => void;
  onOpenInStudio: (appId: string) => void;
}

/**
 * Persistent site-binding context bar shown across Marketplace routes so users
 * always see which microsite will receive a 1-click theme apply or start fresh.
 */
export function ThemeSiteContextBar({
  apps,
  selectedAppId,
  onSelectAppId,
  onOpenInStudio,
}: ThemeSiteContextBarProps) {
  const selectedApp = apps.find((a) => a.id === selectedAppId) ?? apps[0] ?? null;

  if (!selectedApp) {
    return (
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-primary/30 bg-primary/5 px-4 py-2.5 text-xs">
        <div className="flex items-center gap-2 text-foreground">
          <Sparkles className="h-4 w-4 text-primary shrink-0" />
          <span>
            No microsite yet — click{" "}
            <strong className="font-semibold">Start Site</strong> on any theme
            below to launch a pre-styled site in CMS Studio in 1 click.
          </span>
        </div>
        <span className="inline-flex items-center gap-1 rounded-full border border-primary/30 bg-card px-2.5 py-0.5 text-[11px] font-medium text-primary">
          <Plus className="h-3 w-3" /> Instant Cold-Start Ready
        </span>
      </div>
    );
  }

  const micro = extractMicroThemeFromFiles(selectedApp.files);
  const activeManifest = micro.themeId
    ? BUILTIN_CMS_THEMES.find((t) => t.theme_id === micro.themeId)
    : undefined;
  const activeLabel =
    activeManifest?.name ??
    (micro.themeId ? micro.themeId : `${micro.layout || "showcase"} (${micro.surface})`);

  return (
    <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-border bg-card px-4 py-2.5 text-xs shadow-2xs">
      <div className="flex flex-wrap items-center gap-2.5 min-w-0">
        <div className="inline-flex items-center gap-1.5 text-muted-foreground font-medium">
          <Globe className="h-3.5 w-3.5 text-primary shrink-0" />
          <span>Target Site:</span>
        </div>
        <select
          aria-label="Target microsite for marketplace actions"
          value={selectedApp.id}
          onChange={(e) => onSelectAppId(e.target.value)}
          className="h-7 rounded-md border border-border bg-background px-2 text-xs font-medium text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
        >
          {apps.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
            </option>
          ))}
        </select>
        <span className="inline-flex items-center gap-1 rounded-full border border-primary/30 bg-primary/10 px-2.5 py-0.5 text-[11px] font-medium text-primary">
          <Layers className="h-3 w-3 shrink-0" />
          <span>Active Theme: {activeLabel}</span>
        </span>
      </div>
      <button
        type="button"
        onClick={() => onOpenInStudio(selectedApp.id)}
        className="inline-flex items-center gap-1 rounded-md border border-border bg-background px-2.5 py-1 text-[11px] font-medium text-foreground hover:border-primary/40 hover:bg-muted transition-colors cursor-pointer"
      >
        <span>Open in Studio</span>
        <ArrowRight className="h-3 w-3" />
      </button>
    </div>
  );
}
