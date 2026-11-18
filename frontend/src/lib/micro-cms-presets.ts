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
        border: cp.border || baseSurface.border,
        text: cp.text || baseSurface.text,
        muted: cp.muted || baseSurface.muted,
        softBadgeBg: cp.accentSoft || baseSurface.softBadgeBg,
        softBadgeFg: cp.accentText || baseSurface.softBadgeFg,
        accent: cp.accent || accent.primary,
      }
    : { ...baseSurface, accent: accent.primary };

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
  --cms-border: ${surfaceVars.border};
  --cms-text: ${surfaceVars.text};
  --cms-muted: ${surfaceVars.muted};
  --cms-accent: ${surfaceVars.accent};
  --cms-accent-soft: ${surfaceVars.softBadgeBg};
  --cms-accent-text: ${surfaceVars.softBadgeFg};
  --cms-radius: ${radiusVal};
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
}

.cms-shell {
  min-height: 100vh;
  background-color: var(--cms-bg);
  color: var(--cms-text);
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
  border-radius: var(--cms-radius);
}

:focus-visible {
  outline: 2px solid var(--cms-accent);
  outline-offset: 2px;
}
`;
}
