// [LAYER: UI]
import { ShieldCheck, Sparkles, Wand2 } from "lucide-react";
import { computeContrastRatioMilli, type MicroThemeConfig } from "@/lib/micro-cms-sync";
import { cn } from "@/lib/utils";

interface CmsThemeTokenControlsProps {
  theme: MicroThemeConfig;
  effectivePalette: {
    bg: string;
    surface: string;
    text: string;
    muted: string;
    accent: string;
    border: string;
    soft: string;
  };
  onUpdateTheme: (patch: Partial<MicroThemeConfig>) => void;
}

const HERO_STYLES = [
  { id: "split_asymmetric", label: "Split Specimen" },
  { id: "aurora_spotlight", label: "Spotlight Stage" },
  { id: "masthead_rule", label: "Editorial Masthead" },
  { id: "centered", label: "Clean Centered" },
] as const;

const HEADER_STYLES = [
  { id: "floating_glass", label: "Floating Glass" },
  { id: "minimal_border", label: "Minimal Border" },
  { id: "centered_editorial", label: "Centered Header" },
  { id: "bold_bar", label: "Bold Rule Bar" },
] as const;

const FOOTER_STYLES = [
  { id: "columns", label: "Multi-Column" },
  { id: "minimal", label: "Minimal" },
  { id: "editorial_colophon", label: "Colophon" },
] as const;

/**
 * Interactive semantic color pickers, live WCAG 2.1 contrast checker with auto-fix,
 * and Hero/Header/Footer chrome selectors for Studio theme customization.
 */
export function CmsThemeTokenControls({
  theme,
  effectivePalette,
  onUpdateTheme,
}: CmsThemeTokenControlsProps) {
  const ratioBgMilli = computeContrastRatioMilli(effectivePalette.text, effectivePalette.bg);
  const ratioSurfaceMilli = computeContrastRatioMilli(
    effectivePalette.text,
    effectivePalette.surface,
  );
  const minRatioMilli = Math.min(ratioBgMilli, ratioSurfaceMilli);
  const isAaPass = minRatioMilli >= 4500;
  const isAaaPass = minRatioMilli >= 7000;

  const updateColor = (key: "bg" | "surface" | "text" | "accent", hex: string) => {
    const baseCp = theme.customPalette ?? {
      bg: effectivePalette.bg,
      surface: effectivePalette.surface,
      border: effectivePalette.border,
      text: effectivePalette.text,
      muted: effectivePalette.muted,
      accent: effectivePalette.accent,
      accentSoft: effectivePalette.soft,
      accentText: effectivePalette.accent,
    };
    const nextCp = {
      ...baseCp,
      [key]: hex,
      ...(key === "accent" ? { accentPrimary: hex, accentText: hex } : {}),
      ...(key === "text" ? { heroTitleStart: hex } : {}),
    };
    onUpdateTheme({ customPalette: nextCp });
  };

  const handleAutoFixContrast = () => {
    const bgMilliVsDark = computeContrastRatioMilli("#0f172a", effectivePalette.bg);
    const bgMilliVsLight = computeContrastRatioMilli("#f8fafc", effectivePalette.bg);
    const useDarkInk = bgMilliVsDark >= bgMilliVsLight;
    const nextText = useDarkInk ? "#0f172a" : "#f8fafc";
    const nextMuted = useDarkInk ? "#475569" : "#cbd5e1";
    const baseCp = theme.customPalette ?? {
      bg: effectivePalette.bg,
      surface: effectivePalette.surface,
      border: effectivePalette.border,
      text: nextText,
      muted: nextMuted,
      accent: effectivePalette.accent,
      accentSoft: effectivePalette.soft,
      accentText: effectivePalette.accent,
    };
    onUpdateTheme({
      customPalette: {
        ...baseCp,
        text: nextText,
        muted: nextMuted,
        heroTitleStart: nextText,
        heroTitleEnd: nextMuted,
      },
    });
  };

  const activeHero = theme.heroStyle || "split_asymmetric";
  const activeHeader = theme.headerStyle || "floating_glass";
  const activeFooter = theme.footerStyle || "columns";

  return (
    <div className="space-y-4">
      {/* Live WCAG 2.1 Contrast Inspector */}
      <div
        className={cn(
          "rounded-xl border px-3.5 py-2.5 flex flex-wrap items-center justify-between gap-2 text-xs",
          isAaPass
            ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-800 dark:text-emerald-200"
            : "border-amber-500/40 bg-amber-500/10 text-amber-800 dark:text-amber-200",
        )}
      >
        <div className="flex items-center gap-2">
          <ShieldCheck className="h-4 w-4 shrink-0" />
          <span>
            WCAG Contrast: <strong>{(minRatioMilli / 1000).toFixed(1)}:1</strong>{" "}
            ({isAaaPass ? "AAA" : isAaPass ? "AA Pass" : "Low Contrast <4.5:1"})
          </span>
        </div>
        {!isAaPass && (
          <button
            type="button"
            onClick={handleAutoFixContrast}
            className="inline-flex items-center gap-1 rounded-md bg-amber-600 px-2.5 py-1 text-[11px] font-semibold text-white hover:bg-amber-500 cursor-pointer"
          >
            <Wand2 className="h-3 w-3" />
            <span>Auto-Fix Contrast</span>
          </button>
        )}
      </div>

      {/* Custom Semantic Hex Color Pickers */}
      <div className="space-y-2">
        <span className="text-[11px] font-medium text-muted-foreground block">
          Custom Palette Tokens (Hex Overrides)
        </span>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
          {(
            [
              { key: "bg", label: "Canvas Bg", val: effectivePalette.bg },
              { key: "surface", label: "Surface", val: effectivePalette.surface },
              { key: "text", label: "Ink Text", val: effectivePalette.text },
              { key: "accent", label: "Accent", val: effectivePalette.accent },
            ] as const
          ).map((tok) => {
            const normalizedHex = /^#[0-9a-f]{6}$/i.test(tok.val) ? tok.val : "#4f46e5";
            return (
              <label
                key={tok.key}
                className="flex flex-col gap-1 rounded-lg border border-border bg-card p-2 text-[11px]"
              >
                <span className="text-muted-foreground font-medium">{tok.label}</span>
                <div className="flex items-center gap-1.5">
                  <input
                    type="color"
                    aria-label={`${tok.label} color picker`}
                    value={normalizedHex}
                    onChange={(e) => updateColor(tok.key, e.target.value)}
                    className="h-6 w-6 cursor-pointer rounded border border-border bg-transparent p-0"
                  />
                  <input
                    type="text"
                    aria-label={`${tok.label} hex value`}
                    value={tok.val}
                    onChange={(e) => updateColor(tok.key, e.target.value)}
                    className="min-w-0 flex-1 bg-transparent font-mono text-[10px] text-foreground focus:outline-none"
                  />
                </div>
              </label>
            );
          })}
        </div>
      </div>

      {/* Hero Style */}
      <div className="space-y-1.5">
        <span className="inline-flex items-center gap-1 text-[11px] font-medium text-muted-foreground">
          <Sparkles className="h-3 w-3 text-primary" />
          <span>Hero Presentation Style</span>
        </span>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-1.5">
          {HERO_STYLES.map((opt) => (
            <button
              key={opt.id}
              type="button"
              aria-pressed={activeHero === opt.id}
              onClick={() => onUpdateTheme({ heroStyle: opt.id })}
              className={cn(
                "rounded-lg border px-2 py-1.5 text-[11px] font-medium transition-colors cursor-pointer",
                activeHero === opt.id
                  ? "border-primary bg-primary/10 text-foreground"
                  : "border-border bg-card text-muted-foreground hover:text-foreground",
              )}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      {/* Header & Footer Styles */}
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div className="space-y-1.5">
          <span className="text-[11px] font-medium text-muted-foreground block">
            Header Chrome
          </span>
          <div className="grid grid-cols-2 gap-1.5">
            {HEADER_STYLES.map((opt) => (
              <button
                key={opt.id}
                type="button"
                aria-pressed={activeHeader === opt.id}
                onClick={() => onUpdateTheme({ headerStyle: opt.id })}
                className={cn(
                  "rounded-lg border px-2 py-1.5 text-[11px] font-medium transition-colors cursor-pointer truncate",
                  activeHeader === opt.id
                    ? "border-primary bg-primary/10 text-foreground"
                    : "border-border bg-card text-muted-foreground hover:text-foreground",
                )}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-1.5">
          <span className="text-[11px] font-medium text-muted-foreground block">
            Footer Layout
          </span>
          <div className="grid grid-cols-3 gap-1.5">
            {FOOTER_STYLES.map((opt) => (
              <button
                key={opt.id}
                type="button"
                aria-pressed={activeFooter === opt.id}
                onClick={() => onUpdateTheme({ footerStyle: opt.id })}
                className={cn(
                  "rounded-lg border px-2 py-1.5 text-[11px] font-medium transition-colors cursor-pointer truncate",
                  activeFooter === opt.id
                    ? "border-primary bg-primary/10 text-foreground"
                    : "border-border bg-card text-muted-foreground hover:text-foreground",
                )}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
