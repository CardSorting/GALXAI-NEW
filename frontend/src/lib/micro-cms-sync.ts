// [LAYER: UI]
import type { AppFile, CmsPageOverlay, CmsSectionBlock } from "@/types/galxai";

export type MicroSurface = "light" | "paper" | "dark";
export type MicroFont = "sans" | "serif" | "mono";
export type MicroRadius = "sharp" | "rounded" | "pill";
export type MicroAccent = "indigo" | "emerald" | "rose" | "amber" | "violet";

export interface MicroThemeConfig {
  siteTitle: string;
  subtitle: string;
  accentClass: string;
  surface: MicroSurface;
  font: MicroFont;
  radius: MicroRadius;
}

export const ACCENT_HEX_MAP: Record<MicroAccent, { primary: string; soft: string; text: string }> = {
  indigo: { primary: "#4f46e5", soft: "#eef2ff", text: "#4338ca" },
  emerald: { primary: "#059669", soft: "#ecfdf5", text: "#047857" },
  rose: { primary: "#e11d48", soft: "#fff1f2", text: "#be123c" },
  amber: { primary: "#d97706", soft: "#fffbeb", text: "#b45309" },
  violet: { primary: "#7c3aed", soft: "#f5f3ff", text: "#6d28d9" },
};

const DEFAULT_THEME: MicroThemeConfig = {
  siteTitle: "HEAV3NS-PRESS Site",
  subtitle: "Powered by HEAV3NS-MICRO + React",
  accentClass: "indigo",
  surface: "light",
  font: "sans",
  radius: "rounded",
};

/**
 * Walks a balanced JSON array/object literal starting right after `anchorRegex`,
 * respecting string literals and backslash escapes so `];` or `};` inside
 * page copy never truncates extraction.
 */
function extractBalancedJsonLiteral(
  source: string,
  anchorRegex: RegExp,
  openChar: "[" | "{",
  closeChar: "]" | "}",
): string | null {
  const match = anchorRegex.exec(source);
  if (!match) return null;
  const start = source.indexOf(openChar, match.index + match[0].length - 1);
  if (start < 0) return null;

  let depth = 0;
  let inString = false;
  let escaped = false;

  for (let i = start; i < source.length; i++) {
    const ch = source[i];
    if (inString) {
      if (escaped) {
        escaped = false;
      } else if (ch === "\\") {
        escaped = true;
      } else if (ch === '"') {
        inString = false;
      }
      continue;
    }
    if (ch === '"') {
      inString = true;
    } else if (ch === openChar) {
      depth += 1;
    } else if (ch === closeChar) {
      depth -= 1;
      if (depth === 0) {
        return source.slice(start, i + 1);
      }
    }
  }
  return null;
}

/**
 * Extracts `CMS_PAGES` from `src/micro/pages.ts` so the frontend CMS Studio
 * and multi-tenant Rust `HEAV3NS-PRESS` bridge share one source of truth.
 */
export function extractMicroPagesFromFiles(files: AppFile[]): CmsPageOverlay[] {
  const pagesFile = files.find((f) => f.path === "src/micro/pages.ts");
  if (!pagesFile) return [];
  const raw = extractBalancedJsonLiteral(
    pagesFile.content,
    /export const CMS_PAGES:\s*CmsPage\[\]\s*=\s*\[/,
    "[",
    "]",
  );
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw);
    if (Array.isArray(parsed)) {
      return parsed.filter(
        (p): p is CmsPageOverlay =>
          Boolean(p && typeof p.slug === "string" && typeof p.title === "string"),
      );
    }
  } catch {
    // Ignore non-JSON hand edits gracefully
  }
  return [];
}

/**
 * Extracts `MICRO_THEME` from `src/micro/pages.ts` with safe defaults.
 */
export function extractMicroThemeFromFiles(files: AppFile[]): MicroThemeConfig {
  const pagesFile = files.find((f) => f.path === "src/micro/pages.ts");
  if (!pagesFile) return { ...DEFAULT_THEME };
  const raw = extractBalancedJsonLiteral(
    pagesFile.content,
    /export const MICRO_THEME:\s*MicroTheme\s*=\s*\{/,
    "{",
    "}",
  );
  if (!raw) return { ...DEFAULT_THEME };
  try {
    // Support both JSON and unquoted-key JS object literals
    const normalized = raw.replace(
      /([{,]\s*)([A-Za-z_][A-Za-z0-9_]*)\s*:/g,
      '$1"$2":',
    );
    const parsed = JSON.parse(normalized) as Partial<MicroThemeConfig>;
    return {
      siteTitle: parsed.siteTitle || DEFAULT_THEME.siteTitle,
      subtitle: parsed.subtitle || DEFAULT_THEME.subtitle,
      accentClass: parsed.accentClass || DEFAULT_THEME.accentClass,
      surface:
        parsed.surface === "paper" || parsed.surface === "dark" ? parsed.surface : "light",
      font: parsed.font === "serif" || parsed.font === "mono" ? parsed.font : "sans",
      radius:
        parsed.radius === "sharp" || parsed.radius === "pill" ? parsed.radius : "rounded",
    };
  } catch {
    return { ...DEFAULT_THEME };
  }
}

/**
 * Serializes updated `CMS_PAGES` and `MICRO_THEME` back into `src/micro/pages.ts`
 * without mutating any `HEAV3NS-PRESS` core runtime files.
 */
export function serializeMicroPagesFile(
  theme: MicroThemeConfig,
  pages: CmsPageOverlay[],
): string {
  return `// HEAV3NS-MICRO Page & Customization Overlay (edits here never mutate HEAV3NS-PRESS core)
export type CmsSectionBlock =
  | { id: string; type: "stats"; heading: string; items: { label: string; value: string }[] }
  | { id: string; type: "cards"; heading: string; items: { title: string; tag: string; description: string }[] }
  | { id: string; type: "faq"; heading: string; items: { question: string; answer: string }[] }
  | { id: string; type: "cta"; heading: string; subtext: string; buttonLabel: string };

export interface CmsPage {
  slug: string;
  title: string;
  badge: string;
  summary: string;
  body: string[];
  sections?: CmsSectionBlock[];
}

export interface MicroTheme {
  siteTitle: string;
  subtitle: string;
  accentClass: string;
  surface: "light" | "paper" | "dark";
  font: "sans" | "serif" | "mono";
  radius: "sharp" | "rounded" | "pill";
}

export const MICRO_THEME: MicroTheme = ${JSON.stringify(theme, null, 2)};

export const CMS_PAGES: CmsPage[] = ${JSON.stringify(pages, null, 2)};`;
}

export function createDefaultSection(
  type: CmsSectionBlock["type"],
): CmsSectionBlock {
  const id = `sec_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`;
  switch (type) {
    case "stats":
      return {
        id,
        type: "stats",
        heading: "Platform Telemetry",
        items: [
          { label: "Core Runtime", value: "Immutable" },
          { label: "Edge Latency", value: "<12ms" },
          { label: "Syndication", value: "Atom + RSS" },
        ],
      };
    case "cards":
      return {
        id,
        type: "cards",
        heading: "Key Highlights",
        items: [
          {
            title: "Starter Tier",
            tag: "Free",
            description: "Instant HEAV3NS-PRESS container with CAS storage and Atom/RSS feeds.",
          },
          {
            title: "Pro Studio",
            tag: "$29/mo",
            description: "Custom domains, multi-page HEAV3NS-MICRO overlays, and AI rewrites.",
          },
          {
            title: "Federated Scale",
            tag: "Enterprise",
            description: "Dedicated workload pools, tenant isolation, and signed manifests.",
          },
        ],
      };
    case "faq":
      return {
        id,
        type: "faq",
        heading: "Frequently Asked Questions",
        items: [
          {
            question: "Do visual edits touch HEAV3NS-PRESS core?",
            answer: "Never. All layout, theme, and page edits live in HEAV3NS-MICRO overlays.",
          },
          {
            question: "Can I export or self-host the React client?",
            answer: "Yes. Every page and theme token compiles to clean React + TypeScript.",
          },
        ],
      };
    case "cta":
      return {
        id,
        type: "cta",
        heading: "Ready to publish your CMS?",
        subtext: "Ship instant HEAV3NS-MICRO updates while keeping your core container locked.",
        buttonLabel: "Publish Live",
      };
  }
}

export type PageBlueprintKind = "blank" | "pricing" | "faq" | "changelog";

export function createBlueprintPage(
  kind: PageBlueprintKind,
  existingSlugs: string[],
): CmsPageOverlay {
  const makeUniqueSlug = (base: string) =>
    existingSlugs.includes(base) ? `${base}-${existingSlugs.length + 1}` : base;

  switch (kind) {
    case "pricing":
      return {
        slug: makeUniqueSlug("pricing"),
        title: "Pricing & Plans",
        badge: "Plans",
        summary: "Transparent multi-tenant tiers backed by HEAV3NS-PRESS quotas.",
        body: ["Scale from a free personal publication to federated enterprise workspaces."],
        sections: [createDefaultSection("cards"), createDefaultSection("faq")],
      };
    case "faq":
      return {
        slug: makeUniqueSlug("faq"),
        title: "FAQ & Architecture",
        badge: "Help",
        summary: "Answers on immutable core containers, CAS storage, and React overlays.",
        body: ["Everything you need to know about publishing with HEAV3NS-MICRO."],
        sections: [createDefaultSection("faq"), createDefaultSection("cta")],
      };
    case "changelog":
      return {
        slug: makeUniqueSlug("changelog"),
        title: "Release Notes",
        badge: "Changelog",
        summary: "Recent HEAV3NS-MICRO page updates and React client improvements.",
        body: ["Each overlay revision is content-addressed and tracked without core downtime."],
        sections: [createDefaultSection("stats")],
      };
    case "blank":
    default:
      return {
        slug: makeUniqueSlug(`page-${existingSlugs.length + 1}`),
        title: `New Page ${existingSlugs.length + 1}`,
        badge: "HEAV3NS-MICRO",
        summary: "Describe what this page covers in your CMS app.",
        body: ["Draft your content here or click Ask Agent to generate structured copy."],
        sections: [],
      };
  }
}

/**
 * Generates deterministic CSS variables for `src/styles.css` from `MicroThemeConfig`.
 */
export function buildMicroStylesCss(theme: MicroThemeConfig): string {
  const accentKey = (
    theme.accentClass in ACCENT_HEX_MAP ? theme.accentClass : "indigo"
  ) as MicroAccent;
  const accent = ACCENT_HEX_MAP[accentKey];

  const surfaceVars =
    theme.surface === "dark"
      ? {
          bg: "#09090b",
          surface: "#18181b",
          border: "#27272a",
          text: "#f4f4f5",
          muted: "#a1a1aa",
        }
      : theme.surface === "paper"
        ? {
            bg: "#faf7f2",
            surface: "#fffdf9",
            border: "#e7e0d3",
            text: "#1c1917",
            muted: "#78716c",
          }
        : {
            bg: "#f8fafc",
            surface: "#ffffff",
            border: "#e2e8f0",
            text: "#0f172a",
            muted: "#64748b",
          };

  const fontStack =
    theme.font === "serif"
      ? 'Georgia, "Times New Roman", serif'
      : theme.font === "mono"
        ? '"JetBrains Mono", ui-monospace, SFMono-Regular, monospace'
        : 'Inter, ui-sans-serif, system-ui, -apple-system, sans-serif';

  const radiusVal =
    theme.radius === "sharp" ? "4px" : theme.radius === "pill" ? "20px" : "12px";

  return `/* HEAV3NS-MICRO Theme Variables (never modifies HEAV3NS-PRESS core runtime) */
:root {
  --cms-bg: ${surfaceVars.bg};
  --cms-surface: ${surfaceVars.surface};
  --cms-border: ${surfaceVars.border};
  --cms-text: ${surfaceVars.text};
  --cms-muted: ${surfaceVars.muted};
  --cms-accent: ${accent.primary};
  --cms-accent-soft: ${accent.soft};
  --cms-accent-text: ${accent.text};
  --cms-radius: ${radiusVal};
  --cms-font: ${fontStack};
}

body {
  margin: 0;
  background-color: var(--cms-bg);
  color: var(--cms-text);
  font-family: var(--cms-font);
  -webkit-font-smoothing: antialiased;
}

.cms-shell {
  min-height: 100vh;
  background-color: var(--cms-bg);
  color: var(--cms-text);
}

.cms-surface {
  background-color: var(--cms-surface);
  border-color: var(--cms-border);
  border-radius: var(--cms-radius);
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
`;
}

export function slugifyPageTitle(title: string): string {
  const slug = title
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return slug || "page";
}

