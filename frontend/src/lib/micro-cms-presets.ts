// [LAYER: UI]
export type MicroSurface = "light" | "paper" | "dark";
export type MicroFont = "sans" | "serif" | "mono";
export type MicroRadius = "sharp" | "rounded" | "pill";
export type MicroAccent = "indigo" | "emerald" | "rose" | "amber" | "violet";
export type MicroLayout = "showcase" | "editorial" | "docs" | "garden";
export type MicroDensity = "compact" | "comfortable" | "airy";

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
