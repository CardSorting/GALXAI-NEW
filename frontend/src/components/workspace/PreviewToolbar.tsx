// [LAYER: UI]
import {
  ChevronLeft,
  ChevronRight,
  Code2,
  ExternalLink,
  Eye,
  GitBranch,
  Globe,
  LayoutTemplate,
  Maximize2,
  Minimize2,
  Monitor,
  MousePointerClick,
  Palette,
  RefreshCw,
  Smartphone,
  Tablet,
} from "lucide-react";
import { getCmsLocaleSpec } from "@/lib/cms-i18n";
import { cn } from "@/lib/utils";
import type { AppVersion } from "@/types/galxai";

export type WorkbenchTab = "preview" | "cms" | "code" | "trace";
export type ViewportSize = "desktop" | "tablet" | "mobile";

interface PreviewToolbarProps {
  activeTab: WorkbenchTab;
  onSelectTab: (tab: WorkbenchTab) => void;
  visualEditMode: boolean;
  onToggleVisualEdit: () => void;
  viewport: ViewportSize;
  onSelectViewport: (vp: ViewportSize) => void;
  versions: AppVersion[];
  activeVersion: number;
  canStepPrev: boolean;
  canStepNext: boolean;
  onSelectVersion: (version: number) => void;
  onRefreshPreview: () => void;
  onOpenNewTab: () => void;
  isPreviewExpanded: boolean;
  onToggleExpand: () => void;
  previewLocale?: string;
  availableLocales?: string[];
  onSelectPreviewLocale?: (locale: string) => void;
  activeThemeLabel?: string;
  onOpenThemes?: () => void;
}

export function PreviewToolbar({
  activeTab,
  onSelectTab,
  visualEditMode,
  onToggleVisualEdit,
  viewport,
  onSelectViewport,
  versions,
  activeVersion,
  canStepPrev,
  canStepNext,
  onSelectVersion,
  onRefreshPreview,
  onOpenNewTab,
  isPreviewExpanded,
  onToggleExpand,
  previewLocale,
  availableLocales,
  onSelectPreviewLocale,
  activeThemeLabel,
  onOpenThemes,
}: PreviewToolbarProps) {
  return (
    <div className="flex h-11 shrink-0 items-center justify-between gap-2 border-b border-border px-3 bg-background-lighter/80">
      <div
        role="tablist"
        aria-label="Workbench views"
        className="flex items-center gap-1 rounded-lg border border-border bg-background p-0.5"
      >
        {(
          [
            { id: "preview", label: "Preview", icon: Eye },
            { id: "cms", label: "CMS", icon: LayoutTemplate },
            { id: "code", label: "Code", icon: Code2 },
            { id: "trace", label: "Trace", icon: GitBranch },
          ] as const
        ).map((tab, idx, allTabs) => {
          const Icon = tab.icon;
          const active = activeTab === tab.id;
          return (
            <button
              key={tab.id}
              id={`workbench-tab-${tab.id}`}
              type="button"
              role="tab"
              aria-selected={active}
              aria-controls={`workbench-panel-${tab.id}`}
              onClick={() => onSelectTab(tab.id)}
              onKeyDown={(e) => {
                let nextIdx: number | null = null;
                if (e.key === "ArrowRight") nextIdx = (idx + 1) % allTabs.length;
                else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + allTabs.length) % allTabs.length;
                else if (e.key === "Home") nextIdx = 0;
                else if (e.key === "End") nextIdx = allTabs.length - 1;
                if (nextIdx !== null) {
                  e.preventDefault();
                  onSelectTab(allTabs[nextIdx].id);
                  (e.currentTarget.parentElement?.children[nextIdx] as HTMLElement | undefined)?.focus();
                }
              }}
              className={cn(
                "flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer",
                active
                  ? "bg-card text-foreground shadow-2xs border border-border/60"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <Icon className="h-3.5 w-3.5" aria-hidden="true" />
              <span>{tab.label}</span>
            </button>
          );
        })}
      </div>

      <div className="flex items-center gap-1.5">
        {activeTab === "preview" && activeThemeLabel && onOpenThemes && (
          <button
            type="button"
            onClick={onOpenThemes}
            title="Switch or customize active site theme"
            className="hidden lg:inline-flex items-center gap-1.5 rounded-lg border border-border bg-background px-2 py-1 text-[11px] font-medium text-muted-foreground hover:text-foreground hover:border-primary/40 transition-colors cursor-pointer"
          >
            <Palette className="h-3 w-3 text-primary shrink-0" />
            <span className="max-w-[110px] truncate">{activeThemeLabel}</span>
          </button>
        )}

        {activeTab === "preview" && (
          <button
            type="button"
            onClick={onToggleVisualEdit}
            aria-pressed={visualEditMode}
            title="Visual Edit: click any element in the preview to target it"
            className={cn(
              "flex items-center gap-1 rounded-lg border px-2 py-1 text-xs font-medium transition-colors cursor-pointer",
              visualEditMode
                ? "border-primary bg-primary/12 text-primary"
                : "border-border bg-background text-muted-foreground hover:text-foreground",
            )}
          >
            <MousePointerClick className="h-3.5 w-3.5" />
            <span className="hidden xl:inline">Select</span>
          </button>
        )}

        {activeTab === "preview" && (
          <div className="hidden lg:flex items-center rounded-lg border border-border bg-background p-0.5">
            {(
              [
                { id: "desktop", icon: Monitor, title: "Desktop" },
                { id: "tablet", icon: Tablet, title: "Tablet" },
                { id: "mobile", icon: Smartphone, title: "Mobile" },
              ] as const
            ).map((vp) => {
              const Icon = vp.icon;
              return (
                  <button
                    key={vp.id}
                    type="button"
                    title={vp.title}
                    aria-label={`${vp.title} viewport`}
                    aria-pressed={viewport === vp.id}
                    onClick={() => onSelectViewport(vp.id)}
                  className={cn(
                    "rounded-md p-1 transition-colors cursor-pointer",
                    viewport === vp.id
                      ? "bg-primary/12 text-primary"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  <Icon className="h-3.5 w-3.5" />
                </button>
              );
            })}
          </div>
        )}

        {activeTab === "preview" &&
          availableLocales &&
          availableLocales.length > 1 &&
          onSelectPreviewLocale && (
            <div className="hidden sm:flex items-center gap-1 rounded-lg border border-border bg-background px-1.5 py-0.5 text-xs">
              <Globe className="h-3 w-3 text-muted-foreground shrink-0" />
              <select
                aria-label="Preview language"
                value={previewLocale || availableLocales[0]}
                onChange={(e) => onSelectPreviewLocale(e.target.value)}
                className="bg-transparent text-[11px] font-medium text-foreground focus:outline-none cursor-pointer"
              >
                {availableLocales.map((code) => {
                  const spec = getCmsLocaleSpec(code);
                  return (
                    <option key={spec.code} value={spec.code}>
                      {spec.nativeName}
                    </option>
                  );
                })}
              </select>
            </div>
          )}

        {versions.length > 0 && (
          <div className="flex items-center rounded-lg border border-border bg-background">
            <button
              type="button"
              disabled={!canStepPrev}
              onClick={() => onSelectVersion(activeVersion - 1)}
              title="Previous version"
              aria-label="Previous version"
              className="p-1 text-muted-foreground hover:text-foreground disabled:opacity-30 cursor-pointer disabled:cursor-not-allowed"
            >
              <ChevronLeft className="h-3.5 w-3.5" />
            </button>
            <select
              aria-label="App Version"
              value={activeVersion}
              onChange={(e) => onSelectVersion(Number(e.target.value))}
              className="bg-transparent px-1 py-1 font-mono text-xs text-foreground focus:outline-none cursor-pointer"
            >
              {versions.map((v) => (
                <option key={v.version} value={v.version}>
                  v{v.version}
                </option>
              ))}
            </select>
            <button
              type="button"
              disabled={!canStepNext}
              onClick={() => onSelectVersion(activeVersion + 1)}
              title="Next version"
              aria-label="Next version"
              className="p-1 text-muted-foreground hover:text-foreground disabled:opacity-30 cursor-pointer disabled:cursor-not-allowed"
            >
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        <button
          type="button"
          onClick={onRefreshPreview}
          title="Refresh preview"
          aria-label="Refresh preview"
          className="rounded-lg border border-border bg-background p-1.5 text-muted-foreground hover:text-foreground cursor-pointer"
        >
          <RefreshCw className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          onClick={onOpenNewTab}
          title="Open preview in new tab"
          aria-label="Open preview in new tab"
          className="rounded-lg border border-border bg-background p-1.5 text-muted-foreground hover:text-foreground cursor-pointer"
        >
          <ExternalLink className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          onClick={onToggleExpand}
          title={isPreviewExpanded ? "Show chat pane" : "Expand preview"}
          aria-label={isPreviewExpanded ? "Show chat pane" : "Expand preview"}
          className="rounded-lg border border-border bg-background p-1.5 text-muted-foreground hover:text-foreground cursor-pointer"
        >
          {isPreviewExpanded ? (
            <Minimize2 className="h-3.5 w-3.5" />
          ) : (
            <Maximize2 className="h-3.5 w-3.5" />
          )}
        </button>
      </div>
    </div>
  );
}

