// [LAYER: UI]
import { Lock, RotateCcw, Sparkles } from "lucide-react";
import { CmsLocaleSettingsCard } from "@/components/workspace/CmsLocaleSettingsCard";
import { CmsThemeTokenControls } from "@/components/workspace/CmsThemeTokenControls";
import { BUILTIN_CMS_THEMES, manifestToMicroThemeConfig } from "@/lib/cms-theme-catalog";
import {
  ACCENT_HEX_MAP,
  DESIGN_PRESETS,
  normalizeAccentKey,
  type MicroAccent,
  type MicroDensity,
  type MicroFont,
  type MicroLayout,
  type MicroRadius,
  type MicroSurface,
  type MicroThemeConfig,
} from "@/lib/micro-cms-sync";
import { cn } from "@/lib/utils";
import type { CmsPageOverlay } from "@/types/galxai";

interface CmsDesignPanelProps {
  theme: MicroThemeConfig;
  pageCount: number;
  pages?: CmsPageOverlay[];
  previewLocale?: string;
  onBrowseThemes?: () => void;
  onSelectPreviewLocale?: (locale: string) => void;
  onUpdateTheme: (patch: Partial<MicroThemeConfig>) => void;
  onResetPreset?: (presetPatch: Partial<MicroThemeConfig>) => void;
}

const SURFACE_OPTIONS: { id: MicroSurface; label: string }[] = [
  { id: "light", label: "Crisp Light" },
  { id: "paper", label: "Warm Paper" },
  { id: "dark", label: "Midnight" },
];

const LAYOUT_OPTIONS: { id: MicroLayout; label: string; desc: string }[] = [
  { id: "showcase", label: "Showcase", desc: "Lead hero + bento" },
  { id: "editorial", label: "Editorial", desc: "Focused 740px col" },
  { id: "docs", label: "Docs", desc: "Sticky outline nav" },
  { id: "garden", label: "Garden", desc: "Indexed card matrix" },
  { id: "split_hero", label: "Split Hero", desc: "Asymmetric folio" },
  { id: "magazine", label: "Magazine", desc: "Centered broadsheet" },
  { id: "storefront_grid", label: "Storefront", desc: "Lookbook & catalog" },
  { id: "studio_bento", label: "Studio Bento", desc: "Exhibition matrix" },
];

/**
 * Interactive design-system inspector for `HEAV3NS-MICRO` sites.
 * Provides one-click cohesive presets, live structural wireframe preview
 * (layout + surface + accent + typography + radius + density), and WCAG contrast parity
 * while keeping `HEAV3NS-PRESS` core locked.
 */
export function CmsDesignPanel({
  theme,
  pageCount,
  pages,
  previewLocale,
  onBrowseThemes,
  onSelectPreviewLocale,
  onUpdateTheme,
  onResetPreset,
}: CmsDesignPanelProps) {
  const accentKey = normalizeAccentKey(theme.accentClass);
  const activeAccent = ACCENT_HEX_MAP[accentKey];
  const activeLayout = theme.layout ?? "showcase";
  const activeDensity = theme.density ?? "comfortable";
  const boundManifest = theme.themeId
    ? BUILTIN_CMS_THEMES.find((t) => t.theme_id === theme.themeId)
    : undefined;
  const activePreset = DESIGN_PRESETS.find(
    (p) =>
      !theme.themeId &&
      !theme.customPalette &&
      p.theme.surface === theme.surface &&
      p.theme.font === theme.font &&
      p.theme.radius === theme.radius &&
      p.theme.accentClass === accentKey &&
      (p.theme.layout ?? "showcase") === activeLayout &&
      (p.theme.density ?? "comfortable") === activeDensity,
  );

  const surfacePalette =
    theme.surface === "dark"
      ? {
          bg: "#080c14",
          card: "#101726",
          fg: "#f1f5f9",
          muted: "#94a3b8",
          border: "rgba(148,163,184,0.22)",
        }
      : theme.surface === "paper"
        ? {
            bg: "#fbf9f5",
            card: "#ffffff",
            fg: "#1c1917",
            muted: "#57534e",
            border: "rgba(120,113,108,0.2)",
          }
        : {
            bg: "#f8fafc",
            card: "#ffffff",
            fg: "#0f172a",
            muted: "#475569",
            border: "rgba(15,23,42,0.12)",
          };

  const effectivePalette = {
    bg: theme.customPalette?.bg || surfacePalette.bg,
    surface: theme.customPalette?.surface || surfacePalette.card,
    text: theme.customPalette?.text || surfacePalette.fg,
    muted: theme.customPalette?.muted || surfacePalette.muted,
    accent: theme.customPalette?.accent || activeAccent.primary,
    border: theme.customPalette?.border || surfacePalette.border,
    soft:
      theme.customPalette?.accentSoft ||
      (theme.surface === "dark" ? "rgba(255,255,255,0.1)" : activeAccent.soft),
  };

  const swatchRadius =
    theme.radius === "sharp" ? "4px" : theme.radius === "pill" ? "20px" : "12px";

  const swatchFont =
    theme.bodyFont
      ? theme.bodyFont
      : theme.font === "serif"
        ? "Georgia, Cambria, serif"
        : theme.font === "mono"
          ? "ui-monospace, SFMono-Regular, Menlo, monospace"
          : "inherit";

  return (
    <div className="flex-1 min-h-0 overflow-y-auto p-4 space-y-5">
      {/* Live Structural Layout & Token Preview Swatch */}
      <div
        className="border p-4 transition-colors space-y-3"
        style={{
          backgroundColor: effectivePalette.bg,
          color: effectivePalette.text,
          borderColor: effectivePalette.border,
          borderRadius: swatchRadius,
          fontFamily: swatchFont,
        }}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span
            className="px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider"
            style={{
              backgroundColor: effectivePalette.soft,
              color: theme.surface === "dark" ? effectivePalette.text : effectivePalette.accent,
              borderRadius: theme.radius === "sharp" ? "4px" : "999px",
            }}
          >
            {boundManifest ? boundManifest.name : activeLayout} · {theme.surface} · {activeDensity}
          </span>
          <span
            className="px-2.5 py-0.5 text-[11px] font-semibold text-white"
            style={{
              backgroundColor: effectivePalette.accent,
              borderRadius: theme.radius === "sharp" ? "4px" : "999px",
            }}
          >
            Sample CTA
          </span>
        </div>

        <div
          className="border p-3"
          style={{
            backgroundColor: effectivePalette.surface,
            borderColor: effectivePalette.border,
            borderRadius: swatchRadius,
          }}
        >
          <div className="text-sm font-semibold">{theme.siteTitle}</div>
          <div className="text-xs opacity-80">{theme.subtitle}</div>
          <div
            className={cn(
              "mt-2.5 grid gap-1.5",
              activeLayout === "docs"
                ? "grid-cols-[56px_1fr]"
                : activeLayout === "editorial"
                  ? "grid-cols-1 max-w-[85%]"
                  : "grid-cols-2",
            )}
          >
            {activeLayout === "docs" ? (
              <>
                <div
                  className="rounded p-1.5 text-[9px] font-mono"
                  style={{
                    border: `1px solid ${effectivePalette.border}`,
                    color: effectivePalette.muted,
                  }}
                >
                  {pageCount} docs
                </div>
                <div
                  className="rounded p-1.5 text-[9px]"
                  style={{
                    border: `1px solid ${effectivePalette.border}`,
                    color: effectivePalette.muted,
                  }}
                >
                  Sticky outline + anchored prose
                </div>
              </>
            ) : (
              <>
                <div
                  className="rounded p-1.5 text-[9px]"
                  style={{
                    border: `1px solid ${effectivePalette.border}`,
                    color: effectivePalette.muted,
                  }}
                >
                  {activeLayout === "editorial"
                    ? "740px reading column"
                    : `${theme.heroStyle || "split"} hero`}
                </div>
                {activeLayout !== "editorial" && (
                  <div
                    className="rounded p-1.5 text-[9px]"
                    style={{
                      border: `1px solid ${effectivePalette.border}`,
                      color: effectivePalette.muted,
                    }}
                  >
                    {pageCount} page grid
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      </div>

      {/* Active Marketplace Theme Banner */}
      {boundManifest && (
        <div className="rounded-xl border border-primary/30 bg-primary/5 px-3.5 py-2.5 flex flex-wrap items-center justify-between gap-2 text-xs">
          <div className="min-w-0">
            <div className="font-semibold text-foreground truncate">
              {boundManifest.name}{" "}
              <span className="font-mono text-[10px] text-muted-foreground">
                v{theme.themeVersion || boundManifest.version}
              </span>
            </div>
            <div className="text-[11px] text-muted-foreground capitalize truncate">
              {boundManifest.marketplace.genre.replaceAll("_", " ")} ·{" "}
              {theme.heroStyle || "split_asymmetric"} · {theme.headerStyle || "floating_glass"}
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            {onBrowseThemes && (
              <button
                type="button"
                onClick={onBrowseThemes}
                className="rounded-md border border-border bg-card px-2 py-1 text-[11px] font-medium text-foreground hover:border-primary/40 cursor-pointer"
              >
                Switch Theme
              </button>
            )}
            <button
              type="button"
              onClick={() => onUpdateTheme(manifestToMicroThemeConfig(boundManifest, theme))}
              className="inline-flex items-center gap-1 rounded-md border border-primary/30 bg-card px-2 py-1 text-[11px] font-medium text-primary hover:bg-primary/10 cursor-pointer"
            >
              <RotateCcw className="h-3 w-3" />
              <span>Reset to Theme Defaults</span>
            </button>
          </div>
        </div>
      )}

      {/* Curated One-Click Theme Presets */}
      <div className="space-y-2">
        <div className="flex items-center justify-between gap-2">
          <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-foreground">
            <Sparkles className="h-3 w-3 text-primary" />
            <span>Curated CMS Design Presets {theme.themeId ? `· Active: ${theme.themeId}` : ""}</span>
          </span>
          <div className="flex items-center gap-2">
            {onBrowseThemes && (
              <button
                type="button"
                onClick={onBrowseThemes}
                className="rounded-md border border-primary/30 bg-primary/10 px-2 py-0.5 text-[10px] font-semibold text-primary hover:bg-primary/15 cursor-pointer"
              >
                Browse Theme Store
              </button>
            )}
            {!activePreset && (
              <button
                type="button"
                onClick={() =>
                  onResetPreset
                    ? onResetPreset(DESIGN_PRESETS[0].theme)
                    : onUpdateTheme(DESIGN_PRESETS[0].theme)
                }
                className="inline-flex items-center gap-1 text-[10px] font-medium text-muted-foreground hover:text-foreground cursor-pointer"
              >
                <RotateCcw className="h-2.5 w-2.5" />
                <span>Reset preset</span>
              </button>
            )}
          </div>
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
          {DESIGN_PRESETS.map((preset) => {
            const isActive = activePreset?.id === preset.id;
            const swatchHex =
              ACCENT_HEX_MAP[normalizeAccentKey(preset.theme.accentClass)]
                .primary;
            return (
              <button
                key={preset.id}
                type="button"
                aria-pressed={isActive}
                onClick={() =>
                  onResetPreset
                    ? onResetPreset(preset.theme)
                    : onUpdateTheme(preset.theme)
                }
                className={cn(
                  "flex items-center justify-between gap-2 rounded-xl border px-3 py-2 text-left transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  isActive
                    ? "border-primary bg-primary/10 text-foreground"
                    : "border-border bg-card text-muted-foreground hover:text-foreground",
                )}
              >
                <div className="min-w-0">
                  <div className="text-xs font-medium text-foreground truncate">
                    {preset.name}
                  </div>
                  <div className="text-[10px] text-muted-foreground truncate">
                    {preset.tagline}
                  </div>
                </div>
                <span
                  className="h-3.5 w-3.5 rounded-full shrink-0 border border-black/10"
                  style={{ backgroundColor: swatchHex }}
                />
              </button>
            );
          })}
        </div>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <label className="space-y-1 block">
          <span className="text-[11px] font-medium text-muted-foreground">
            Site Title
          </span>
          <input
            type="text"
            value={theme.siteTitle}
            onChange={(e) => onUpdateTheme({ siteTitle: e.target.value })}
            className="w-full rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
          />
        </label>
        <label className="space-y-1 block">
          <span className="text-[11px] font-medium text-muted-foreground">
            Tagline / Subtitle
          </span>
          <input
            type="text"
            value={theme.subtitle}
            onChange={(e) => onUpdateTheme({ subtitle: e.target.value })}
            className="w-full rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
          />
        </label>
      </div>

      {/* Layout Architecture */}
      <div className="space-y-2">
        <span className="text-[11px] font-medium text-muted-foreground block">
          Layout Architecture
        </span>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
          {LAYOUT_OPTIONS.map((opt) => (
            <button
              key={opt.id}
              type="button"
              aria-pressed={activeLayout === opt.id}
              onClick={() => onUpdateTheme({ layout: opt.id })}
              className={cn(
                "rounded-lg border px-2.5 py-2 text-left transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                activeLayout === opt.id
                  ? "border-primary bg-primary/10 text-foreground"
                  : "border-border bg-card text-muted-foreground hover:text-foreground",
              )}
            >
              <div className="text-xs font-medium">{opt.label}</div>
              <div className="text-[10px] opacity-75 truncate">{opt.desc}</div>
            </button>
          ))}
        </div>
      </div>

      <div className="space-y-2">
        <span className="text-[11px] font-medium text-muted-foreground block">
          Accent Palette (AA Contrast)
        </span>
        <div className="flex flex-wrap gap-2">
          {(Object.keys(ACCENT_HEX_MAP) as MicroAccent[]).map((key) => {
            const active = accentKey === key;
            return (
              <button
                key={key}
                type="button"
                aria-pressed={active}
                onClick={() => onUpdateTheme({ accentClass: key })}
                className={cn(
                  "flex items-center gap-2 rounded-lg border px-3 py-1.5 text-xs font-medium capitalize transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  active
                    ? "border-primary bg-primary/10 text-foreground"
                    : "border-border bg-card text-muted-foreground hover:text-foreground",
                )}
              >
                <span
                  className="h-3 w-3 rounded-full"
                  style={{ backgroundColor: ACCENT_HEX_MAP[key].primary }}
                />
                <span>{key}</span>
              </button>
            );
          })}
        </div>
      </div>

      <div className="space-y-2">
        <span className="text-[11px] font-medium text-muted-foreground block">
          Surface Theme
        </span>
        <div className="grid grid-cols-3 gap-2">
          {SURFACE_OPTIONS.map((opt) => (
            <button
              key={opt.id}
              type="button"
              aria-pressed={theme.surface === opt.id}
              onClick={() => onUpdateTheme({ surface: opt.id })}
              className={cn(
                "rounded-lg border px-3 py-2 text-xs font-medium transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                theme.surface === opt.id
                  ? "border-primary bg-primary/10 text-foreground"
                  : "border-border bg-card text-muted-foreground hover:text-foreground",
              )}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
        <div className="space-y-2">
          <span className="text-[11px] font-medium text-muted-foreground block">
            Typography
          </span>
          <div className="flex gap-1">
            {(["sans", "serif", "mono"] as MicroFont[]).map((font) => (
              <button
                key={font}
                type="button"
                aria-pressed={theme.font === font}
                onClick={() => onUpdateTheme({ font })}
                className={cn(
                  "flex-1 rounded-lg border px-2 py-1.5 text-[11px] font-medium capitalize transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  theme.font === font
                    ? "border-primary bg-primary/10 text-foreground"
                    : "border-border bg-card text-muted-foreground hover:text-foreground",
                )}
              >
                {font}
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-2">
          <span className="text-[11px] font-medium text-muted-foreground block">
            Corner Radius
          </span>
          <div className="flex gap-1">
            {(["sharp", "rounded", "pill"] as MicroRadius[]).map((radius) => (
              <button
                key={radius}
                type="button"
                aria-pressed={theme.radius === radius}
                onClick={() => onUpdateTheme({ radius })}
                className={cn(
                  "flex-1 rounded-lg border px-2 py-1.5 text-[11px] font-medium capitalize transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  theme.radius === radius
                    ? "border-primary bg-primary/10 text-foreground"
                    : "border-border bg-card text-muted-foreground hover:text-foreground",
                )}
              >
                {radius}
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-2">
          <span className="text-[11px] font-medium text-muted-foreground block">
            Spacing Rhythm
          </span>
          <div className="flex gap-1">
            {(["compact", "comfortable", "airy"] as MicroDensity[]).map(
              (density) => (
                <button
                  key={density}
                  type="button"
                  aria-pressed={activeDensity === density}
                  onClick={() => onUpdateTheme({ density })}
                  className={cn(
                    "flex-1 rounded-lg border px-1.5 py-1.5 text-[11px] font-medium capitalize transition-colors cursor-pointer truncate focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    activeDensity === density
                      ? "border-primary bg-primary/10 text-foreground"
                      : "border-border bg-card text-muted-foreground hover:text-foreground",
                  )}
                >
                  {density === "comfortable" ? "Normal" : density}
                </button>
              ),
            )}
          </div>
        </div>
      </div>

      <CmsThemeTokenControls
        theme={theme}
        effectivePalette={effectivePalette}
        onUpdateTheme={onUpdateTheme}
      />

      <CmsLocaleSettingsCard
        theme={theme}
        pages={pages}
        previewLocale={previewLocale}
        onUpdateTheme={onUpdateTheme}
        onSelectPreviewLocale={onSelectPreviewLocale}
      />

      <div className="rounded-xl border border-border bg-background-lighter/60 p-3.5 text-xs space-y-1">
        <div className="flex items-center gap-1.5 font-semibold text-foreground">
          <Lock className="h-3.5 w-3.5 text-emerald-600" />
          <span>HEAV3NS-PRESS Core Runtime</span>
        </div>
        <p className="text-[11px] text-muted-foreground">
          <code>press.runtime.json</code> (CAS-SHA256, WAL-AppendOnly,
          Manifest &amp; JSON Feed) stays locked. Design presets, layouts, and
          tokens sync across Studio Preview and published HTML via{" "}
          <code>HEAV3NS-MICRO</code>.
        </p>
      </div>
    </div>
  );
}
