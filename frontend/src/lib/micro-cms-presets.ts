// [LAYER: UI]
export type MicroSurface = "light" | "paper" | "dark";
export type MicroFont = "sans" | "serif" | "mono";
export type MicroRadius = "sharp" | "rounded" | "pill";
export type MicroAccent = "indigo" | "emerald" | "rose" | "amber" | "violet";
export type MicroLayout =
  | "showcase"
  | "editorial"
  | "docs"
  | "garden"
  | "split_hero"
  | "magazine"
  | "storefront_grid"
  | "studio_bento";
export type MicroDensity = "compact" | "comfortable" | "airy";

export interface MicroCustomPalette {
  bg: string;
  surface: string;
  surface2?: string;
  border: string;
  text: string;
  muted: string;
  accent: string;
  accentPrimary?: string;
  accentSecondary?: string;
  accentSoft: string;
  accentText: string;
  heroTitleStart?: string;
  heroTitleEnd?: string;
}

export interface MicroThemeConfig {
  siteTitle: string;
  subtitle: string;
  accentClass: string;
  surface: MicroSurface;
  font: MicroFont;
  radius: MicroRadius;
  layout?: MicroLayout;
  density?: MicroDensity;
  defaultLocale?: string;
  enabledLocales?: string[];
  themeId?: string;
  themeVersion?: string;
  headerStyle?: string;
  footerStyle?: string;
  heroStyle?: string;
  shadowStyle?: string;
  headingFont?: string;
  bodyFont?: string;
  maxWidthPx?: number;
  gridMinColPx?: number;
  radiusCardPx?: number;
  radiusHeroPx?: number;
  radiusButtonPx?: number;
  mobileBpPx?: number;
  tabletBpPx?: number;
  customPalette?: MicroCustomPalette;
}

export interface MicroDesignPreset {
  id: string;
  name: string;
  tagline: string;
  theme: Omit<MicroThemeConfig, "siteTitle" | "subtitle">;
}

/** High-contrast (WCAG AA+ against #fff) accent palette tokens. */
export const ACCENT_HEX_MAP: Record<MicroAccent, { primary: string; soft: string; text: string }> = {
  indigo: { primary: "#4f46e5", soft: "#eef2ff", text: "#3730a3" },
  emerald: { primary: "#047857", soft: "#ecfdf5", text: "#065f46" },
  rose: { primary: "#be123c", soft: "#fff1f2", text: "#9f1239" },
  amber: { primary: "#b45309", soft: "#fffbeb", text: "#92400e" },
  violet: { primary: "#6d28d9", soft: "#f5f3ff", text: "#5b21b6" },
};

export const DESIGN_PRESETS: MicroDesignPreset[] = [
  {
    id: "modern-studio",
    name: "Modern Studio",
    tagline: "Balanced hero + bento showcase",
    theme: {
      accentClass: "indigo",
      surface: "light",
      font: "sans",
      radius: "rounded",
      layout: "showcase",
      density: "comfortable",
    },
  },
  {
    id: "editorial-ink",
    name: "Editorial Ink",
    tagline: "Warm paper + serif long-form column",
    theme: {
      accentClass: "indigo",
      surface: "paper",
      font: "serif",
      radius: "sharp",
      layout: "editorial",
      density: "airy",
    },
  },
  {
    id: "technical-docs",
    name: "Technical Docs",
    tagline: "Sticky page outline + crisp monospace accents",
    theme: {
      accentClass: "emerald",
      surface: "light",
      font: "sans",
      radius: "sharp",
      layout: "docs",
      density: "compact",
    },
  },
  {
    id: "noir-launch",
    name: "Noir Launch",
    tagline: "Midnight surface + pill controls",
    theme: {
      accentClass: "violet",
      surface: "dark",
      font: "sans",
      radius: "pill",
      layout: "showcase",
      density: "comfortable",
    },
  },
  {
    id: "botanical-notes",
    name: "Knowledge Garden",
    tagline: "Warm paper matrix + amber highlights",
    theme: {
      accentClass: "amber",
      surface: "paper",
      font: "sans",
      radius: "rounded",
      layout: "garden",
      density: "comfortable",
    },
  },
];

export function normalizeAccentKey(raw?: string): MicroAccent {
  if (!raw) return "indigo";
  const lower = raw.toLowerCase();
  for (const key of Object.keys(ACCENT_HEX_MAP) as MicroAccent[]) {
    if (lower === key || lower.includes(key)) return key;
  }
  return "indigo";
}

function parseHexChannels(hex: string): [number, number, number] | null {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length === 3 && /^[0-9a-f]{3}$/i.test(clean)) {
    return [
      parseInt(clean[0] + clean[0], 16),
      parseInt(clean[1] + clean[1], 16),
      parseInt(clean[2] + clean[2], 16),
    ];
  }
  if (clean.length === 6 && /^[0-9a-f]{6}$/i.test(clean)) {
    return [
      parseInt(clean.slice(0, 2), 16),
      parseInt(clean.slice(2, 4), 16),
      parseInt(clean.slice(4, 6), 16),
    ];
  }
  return null;
}

function relativeLuminance(rgb: [number, number, number]): number {
  const linearize = (v: number) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linearize(rgb[0]) + 0.7152 * linearize(rgb[1]) + 0.0722 * linearize(rgb[2]);
}

/**
 * Computes WCAG 2.1 contrast ratio in milli-units (e.g. 4500 = 4.5:1, 21000 = 21:1).
 */
export function computeContrastRatioMilli(fgHex: string, bgHex: string): number {
  const fg = parseHexChannels(fgHex);
  const bg = parseHexChannels(bgHex);
  if (!fg || !bg) return 7000;
  const l1 = relativeLuminance(fg);
  const l2 = relativeLuminance(bg);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return Math.round(((lighter + 0.05) / (darker + 0.05)) * 1000);
}

const SURFACE_PALETTE_DEFAULTS: Record<
  MicroSurface,
  {
    bg: string;
    surface: string;
    surface2: string;
    border: string;
    text: string;
    muted: string;
    heroTitleStart: string;
    heroTitleEnd: string;
  }
> = {
  light: {
    bg: "#f8fafc",
    surface: "#ffffff",
    surface2: "rgba(248,250,252,0.92)",
    border: "#e2e8f0",
    text: "#0f172a",
    muted: "#475569",
    heroTitleStart: "#0f172a",
    heroTitleEnd: "#334155",
  },
  paper: {
    bg: "#faf7f2",
    surface: "#fffdf9",
    surface2: "rgba(251,249,245,0.92)",
    border: "#e7e0d3",
    text: "#1c1917",
    muted: "#57534e",
    heroTitleStart: "#1c1917",
    heroTitleEnd: "#44403c",
  },
  dark: {
    bg: "#09090b",
    surface: "#18181b",
    surface2: "rgba(24,24,27,0.92)",
    border: "#27272a",
    text: "#f4f4f5",
    muted: "#a1a1aa",
    heroTitleStart: "#fafafa",
    heroTitleEnd: "#cbd5e1",
  },
};

/**
 * Applies partial token patches without customPalette/font/radius fields shadowing user edits.
 */
export function applyMicroThemePatch(
  current: MicroThemeConfig,
  patch: Partial<MicroThemeConfig>,
  resetToPreset = false,
): MicroThemeConfig {
  if (resetToPreset) {
    const cleanSurface = patch.surface ?? current.surface;
    const cleanAccent = normalizeAccentKey(patch.accentClass ?? current.accentClass);
    return {
      siteTitle: current.siteTitle,
      subtitle: current.subtitle,
      accentClass: cleanAccent,
      surface: cleanSurface,
      font: patch.font ?? current.font,
      radius: patch.radius ?? current.radius,
      layout: patch.layout ?? current.layout ?? "showcase",
      density: patch.density ?? current.density ?? "comfortable",
      ...(current.defaultLocale ? { defaultLocale: current.defaultLocale } : {}),
      ...(current.enabledLocales ? { enabledLocales: current.enabledLocales } : {}),
    };
  }

  const next: MicroThemeConfig = { ...current, ...patch };

  if (patch.font !== undefined && patch.bodyFont === undefined) {
    delete next.bodyFont;
    delete next.headingFont;
  }
  if (patch.radius !== undefined && patch.radiusCardPx === undefined) {
    delete next.radiusCardPx;
    delete next.radiusHeroPx;
    delete next.radiusButtonPx;
  }

  if (next.customPalette && patch.customPalette === undefined) {
    let cpNext = { ...next.customPalette };
    if (patch.surface !== undefined) {
      const def = SURFACE_PALETTE_DEFAULTS[patch.surface] ?? SURFACE_PALETTE_DEFAULTS.light;
      cpNext = { ...cpNext, ...def };
    }
    if (patch.accentClass !== undefined) {
      const ak = normalizeAccentKey(patch.accentClass);
      const ax = ACCENT_HEX_MAP[ak];
      cpNext = {
        ...cpNext,
        accent: ax.primary,
        accentPrimary: ax.primary,
        accentSoft: ax.soft,
        accentText: ax.text,
      };
    }
    next.customPalette = cpNext;
  }

  return next;
}

/**
 * Generates deterministic CSS variables for `src/styles.css` from `MicroThemeConfig`.
 */
export function buildMicroStylesCss(theme: MicroThemeConfig): string {
  const accentKey = normalizeAccentKey(theme.accentClass);
  const accent = ACCENT_HEX_MAP[accentKey];
  const layout = theme.layout ?? "showcase";
  const density = theme.density ?? "comfortable";
  const cp = theme.customPalette;

  const baseSurface =
    theme.surface === "dark"
      ? {
          bg: "#09090b",
          surface: "#18181b",
          border: "#27272a",
          text: "#f4f4f5",
          muted: "#a1a1aa",
          softBadgeBg: "rgba(255,255,255,0.08)",
          softBadgeFg: "#e4e4e7",
        }
      : theme.surface === "paper"
        ? {
            bg: "#faf7f2",
            surface: "#fffdf9",
            border: "#e7e0d3",
            text: "#1c1917",
            muted: "#57534e",
            softBadgeBg: accent.soft,
            softBadgeFg: accent.text,
          }
        : {
            bg: "#f8fafc",
            surface: "#ffffff",
            border: "#e2e8f0",
            text: "#0f172a",
            muted: "#475569",
            softBadgeBg: accent.soft,
            softBadgeFg: accent.text,
          };

  const surfaceVars = cp
    ? {
        bg: cp.bg || baseSurface.bg,
        surface: cp.surface || baseSurface.surface,
        surface2: cp.surface2 || cp.surface || baseSurface.surface,
        border: cp.border || baseSurface.border,
        text: cp.text || baseSurface.text,
        muted: cp.muted || baseSurface.muted,
        softBadgeBg: cp.accentSoft || baseSurface.softBadgeBg,
        softBadgeFg: cp.accentText || baseSurface.softBadgeFg,
        accent: cp.accent || accent.primary,
        accentPrimary: cp.accentPrimary || cp.accent || accent.primary,
        accentSecondary: cp.accentSecondary || cp.accent || accent.primary,
        heroStart: cp.heroTitleStart || cp.text || baseSurface.text,
        heroEnd: cp.heroTitleEnd || cp.muted || baseSurface.muted,
      }
    : {
        ...baseSurface,
        surface2: baseSurface.surface,
        accent: accent.primary,
        accentPrimary: accent.primary,
        accentSecondary: accent.primary,
        heroStart: baseSurface.text,
        heroEnd: baseSurface.muted,
      };

  const fontStack =
    theme.bodyFont ||
    (theme.font === "serif"
      ? 'Georgia, "Times New Roman", serif'
      : theme.font === "mono"
        ? '"JetBrains Mono", ui-monospace, SFMono-Regular, monospace'
        : 'Inter, ui-sans-serif, system-ui, -apple-system, sans-serif');
  const headingStack = theme.headingFont || fontStack;

  const radiusVal = theme.radiusCardPx
    ? `${theme.radiusCardPx}px`
    : theme.radius === "sharp"
      ? "4px"
      : theme.radius === "pill"
        ? "20px"
        : "12px";
  const radiusHeroVal = theme.radiusHeroPx ? `${theme.radiusHeroPx}px` : radiusVal;
  const radiusBtnVal = theme.radiusButtonPx
    ? `${theme.radiusButtonPx}px`
    : theme.radius === "pill"
      ? "999px"
      : radiusVal;

  const spacing =
    density === "compact"
      ? { pad: "1.15rem", gap: "0.9rem" }
      : density === "airy"
        ? { pad: "2.1rem", gap: "1.65rem" }
        : { pad: "1.6rem", gap: "1.25rem" };

  const maxW = theme.maxWidthPx
    ? `${theme.maxWidthPx}px`
    : layout === "editorial" || layout === "magazine"
      ? "760px"
      : "1120px";

  return `/* HEAV3NS-MICRO Theme Variables (never modifies HEAV3NS-PRESS core runtime) */
:root {
  --cms-bg: ${surfaceVars.bg};
  --cms-surface: ${surfaceVars.surface};
  --cms-surface-2: ${surfaceVars.surface2};
  --cms-border: ${surfaceVars.border};
  --cms-text: ${surfaceVars.text};
  --cms-muted: ${surfaceVars.muted};
  --cms-accent: ${surfaceVars.accent};
  --cms-accent-primary: ${surfaceVars.accentPrimary};
  --cms-accent-secondary: ${surfaceVars.accentSecondary};
  --cms-accent-soft: ${surfaceVars.softBadgeBg};
  --cms-accent-text: ${surfaceVars.softBadgeFg};
  --cms-hero-start: ${surfaceVars.heroStart};
  --cms-hero-end: ${surfaceVars.heroEnd};
  --cms-radius: ${radiusVal};
  --cms-radius-hero: ${radiusHeroVal};
  --cms-radius-btn: ${radiusBtnVal};
  --cms-font: ${fontStack};
  --cms-font-heading: ${headingStack};
  --cms-pad: ${spacing.pad};
  --cms-gap: ${spacing.gap};
  --cms-max-w: ${maxW};
}

body {
  margin: 0;
  background-color: var(--cms-bg);
  color: var(--cms-text);
  font-family: var(--cms-font);
  -webkit-font-smoothing: antialiased;
}

h1, h2, h3 {
  font-family: var(--cms-font-heading, var(--cms-font));
  letter-spacing: -0.02em;
}

.cms-shell {
  min-height: 100vh;
  background:
    radial-gradient(920px 360px at 85% -12%, color-mix(in srgb, var(--cms-accent-primary, var(--cms-accent)) 14%, transparent), transparent 65%),
    radial-gradient(720px 320px at 10% 18%, color-mix(in srgb, var(--cms-accent-secondary, var(--cms-accent)) 10%, transparent), transparent 60%),
    var(--cms-bg);
  color: var(--cms-text);
}

.cms-promo-bar {
  background: linear-gradient(90deg, var(--cms-accent), color-mix(in srgb, var(--cms-accent) 78%, var(--cms-accent-secondary, var(--cms-accent))));
  color: #ffffff;
  text-align: center;
  padding: 0.42rem 1rem;
  font-size: 0.75rem;
  font-weight: 600;
  letter-spacing: 0.02em;
}

.cms-main {
  max-width: var(--cms-max-w);
  margin: 0 auto;
  padding: var(--cms-pad);
  display: flex;
  flex-direction: column;
  gap: var(--cms-gap);
}

.cms-docs-grid {
  display: grid;
  grid-template-columns: 220px minmax(0, 1fr);
  gap: var(--cms-gap);
  align-items: start;
}

@media (max-width: 760px) {
  .cms-docs-grid {
    grid-template-columns: 1fr;
  }
}

.cms-surface {
  background-color: var(--cms-surface);
  border-color: var(--cms-border);
  border-radius: var(--cms-radius);
}

.cms-header,
.cms-footer {
  border-radius: 0;
  border-left-width: 0;
  border-right-width: 0;
}

[data-header-style="minimal_border"] .cms-header {
  position: static;
  background: transparent;
  backdrop-filter: none;
}

[data-header-style="bold_bar"] .cms-header {
  border-bottom-width: 2px;
  border-bottom-color: var(--cms-accent-primary, var(--cms-accent));
  background-color: var(--cms-surface);
}

[data-header-style="centered_editorial"] .cms-header-inner {
  flex-direction: column;
  text-align: center;
  gap: 0.65rem;
}

[data-footer-style="editorial_colophon"] .cms-footer {
  border-top-width: 3px;
  border-top-color: var(--cms-text);
}

.cms-hero { border-radius: var(--cms-radius-hero, var(--cms-radius)); }
.cms-hero-split { display: grid; grid-template-columns: minmax(0, 1.15fr) minmax(0, 0.85fr); gap: 1.75rem; align-items: center; }
.cms-hero-spotlight {
  text-align: center;
  background: radial-gradient(640px 260px at 50% 0%, color-mix(in srgb, var(--cms-accent-primary, var(--cms-accent)) 20%, transparent), transparent 72%), var(--cms-surface);
}
.cms-hero-masthead { border-top: 3px solid var(--cms-text); border-bottom: 1px solid var(--cms-border); padding: 1.75rem 0; background: transparent; border-left: 0; border-right: 0; border-radius: 0; }
.cms-hero-specimen {
  border: 1px solid color-mix(in srgb, var(--cms-accent-primary, var(--cms-accent)) 25%, var(--cms-border));
  border-radius: var(--cms-radius-hero, var(--cms-radius));
  background: var(--cms-surface-2, var(--cms-surface));
  overflow: hidden;
  box-shadow: 0 22px 48px -18px rgba(0,0,0,0.16);
}
@media (max-width: 760px) { .cms-hero-split { grid-template-columns: 1fr; } }

[data-layout="editorial"] .cms-prose p:first-child::first-letter,
[data-layout="magazine"] .cms-prose p:first-child::first-letter {
  float: left;
  font-family: var(--cms-font-heading, Georgia, serif);
  font-size: 3em;
  line-height: 0.84;
  padding: 0.08em 0.16em 0 0;
  font-weight: 700;
  color: var(--cms-accent);
}

.cms-band { padding-top: 1.5rem; border-top: 1px solid color-mix(in srgb, var(--cms-border) 68%, transparent); }
.cms-band-tint {
  background: color-mix(in srgb, var(--cms-surface) 88%, var(--cms-accent-primary, var(--cms-accent)) 5%);
  padding: 1.25rem;
  border-radius: var(--cms-radius);
  border: 1px solid color-mix(in srgb, var(--cms-border) 75%, transparent);
}
.cms-stat-cell { border-left: 2px solid var(--cms-accent); padding: 0.35rem 0 0.35rem 0.85rem; }
.cms-quote { border-left: 3px solid var(--cms-accent); padding: 0.35rem 0 0.35rem 1rem; }
.cms-price-card { background: var(--cms-surface); border: 1px solid var(--cms-border); border-radius: var(--cms-radius); padding: 1.15rem; }
.cms-price-featured {
  border: 2px solid var(--cms-accent);
  background: linear-gradient(180deg, color-mix(in srgb, var(--cms-accent) 8%, var(--cms-surface)), var(--cms-surface));
  box-shadow: 0 18px 36px -16px color-mix(in srgb, var(--cms-accent) 28%, transparent);
}
.cms-gallery-plate { background: var(--cms-surface); border: 1px solid var(--cms-border); border-radius: var(--cms-radius); overflow: hidden; transition: transform 0.16s ease; }
.cms-gallery-plate:hover { transform: translateY(-2px); }

.cms-dropdown {
  background-color: var(--cms-surface);
  border-color: var(--cms-border);
  border-radius: var(--cms-radius);
  box-shadow: 0 14px 34px rgba(0, 0, 0, 0.16);
}

.cms-nav-desktop {
  display: none;
}

.cms-mobile-toggle {
  display: inline-flex;
}

.cms-search-desktop,
.cms-search-toggle {
  display: none;
}

@media (min-width: 520px) {
  .cms-nav-desktop {
    display: flex;
  }
  .cms-mobile-toggle {
    display: none;
  }
}

@media (min-width: 520px) and (max-width: 767px) {
  .cms-search-toggle {
    display: inline-flex;
  }
}

@media (min-width: 768px) {
  .cms-search-desktop {
    display: flex;
  }
}

.cms-muted {
  color: var(--cms-muted);
}

.accent-badge {
  background-color: var(--cms-accent-soft);
  color: var(--cms-accent-text);
}

.accent-btn {
  background-color: var(--cms-accent);
  color: #ffffff;
  border-radius: var(--cms-radius-btn, var(--cms-radius));
}

:focus-visible {
  outline: 2px solid var(--cms-accent);
  outline-offset: 2px;
}
`;
}
