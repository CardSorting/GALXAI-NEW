// [LAYER: UI]
import type { AppFile, CmsPageOverlay, CmsSectionBlock } from "@/types/galxai";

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

const DEFAULT_THEME: MicroThemeConfig = {
  siteTitle: "HEAV3NS-PRESS Site",
  subtitle: "Powered by HEAV3NS-MICRO + React",
  accentClass: "indigo",
  surface: "light",
  font: "sans",
  radius: "rounded",
  layout: "showcase",
  density: "comfortable",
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
    const result: MicroThemeConfig = {
      siteTitle: parsed.siteTitle || DEFAULT_THEME.siteTitle,
      subtitle: parsed.subtitle || DEFAULT_THEME.subtitle,
      accentClass: normalizeAccentKey(parsed.accentClass),
      surface:
        parsed.surface === "paper" || parsed.surface === "dark" ? parsed.surface : "light",
      font: parsed.font === "serif" || parsed.font === "mono" ? parsed.font : "sans",
      radius:
        parsed.radius === "sharp" || parsed.radius === "pill" ? parsed.radius : "rounded",
    };
    if (
      parsed.layout === "showcase" ||
      parsed.layout === "editorial" ||
      parsed.layout === "docs" ||
      parsed.layout === "garden"
    ) {
      result.layout = parsed.layout;
    }
    if (
      parsed.density === "compact" ||
      parsed.density === "comfortable" ||
      parsed.density === "airy"
    ) {
      result.density = parsed.density;
    }
    if (typeof parsed.defaultLocale === "string" && parsed.defaultLocale.trim()) {
      result.defaultLocale = parsed.defaultLocale.trim();
    }
    if (Array.isArray(parsed.enabledLocales)) {
      const cleaned = parsed.enabledLocales
        .filter((x): x is string => typeof x === "string" && x.trim().length > 0)
        .map((x) => x.trim());
      if (cleaned.length > 0) result.enabledLocales = cleaned;
    }
    return result;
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
  const normalizedTheme: MicroThemeConfig = {
    siteTitle: theme.siteTitle,
    subtitle: theme.subtitle,
    accentClass: normalizeAccentKey(theme.accentClass),
    surface: theme.surface,
    font: theme.font,
    radius: theme.radius,
    ...(theme.layout ? { layout: theme.layout } : {}),
    ...(theme.density ? { density: theme.density } : {}),
    ...(theme.defaultLocale ? { defaultLocale: theme.defaultLocale } : {}),
    ...(theme.enabledLocales && theme.enabledLocales.length > 0
      ? { enabledLocales: theme.enabledLocales }
      : {}),
  };
  return `// HEAV3NS-MICRO Page & Customization Overlay (edits here never mutate HEAV3NS-PRESS core)
export type CmsSectionBlock =
  | { id: string; type: "stats"; heading: string; items: { label: string; value: string }[] }
  | { id: string; type: "cards"; heading: string; items: { title: string; tag: string; description: string }[] }
  | { id: string; type: "faq"; heading: string; items: { question: string; answer: string }[] }
  | { id: string; type: "cta"; heading: string; subtext: string; buttonLabel: string };

export interface CmsPageTranslation {
  title: string;
  badge: string;
  summary: string;
  body: string[];
}

export interface CmsPage {
  slug: string;
  title: string;
  badge: string;
  summary: string;
  body: string[];
  sections?: CmsSectionBlock[];
  nav_placement?: "auto" | "header" | "footer" | "hidden";
  nav_group?: string;
  translations?: Record<string, CmsPageTranslation>;
}

export interface MicroTheme {
  siteTitle: string;
  subtitle: string;
  accentClass: string;
  surface: "light" | "paper" | "dark";
  font: "sans" | "serif" | "mono";
  radius: "sharp" | "rounded" | "pill";
  layout?: "showcase" | "editorial" | "docs" | "garden";
  density?: "compact" | "comfortable" | "airy";
  defaultLocale?: string;
  enabledLocales?: string[];
}

export const MICRO_THEME: MicroTheme = ${JSON.stringify(normalizedTheme, null, 2)};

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
    case "links":
      return {
        id,
        type: "links",
        heading: "Creator Links",
        handle: "@creator",
        bio: "Connect across all channels. Zero maintenance required.",
        items: [
          {
            id: "website",
            platform: "website",
            label: "Official Website",
            href: "https://heav3ns.dev",
          },
          {
            id: "github",
            platform: "github",
            label: "GitHub · @heav3ns",
            handle: "@heav3ns",
            href: "https://github.com/heav3ns",
          },
        ],
      };
  }
}

export type PageBlueprintKind =
  | "blank"
  | "bio"
  | "pricing"
  | "faq"
  | "changelog"
  | "about"
  | "privacy"
  | "cookies"
  | "terms"
  | "contact";

export function createBlueprintPage(
  kind: PageBlueprintKind,
  existingSlugs: string[],
  siteTitle = "This Site",
): CmsPageOverlay {
  const makeUniqueSlug = (base: string) =>
    existingSlugs.includes(base) ? `${base}-${existingSlugs.length + 1}` : base;

  switch (kind) {
    case "bio":
      return {
        slug: makeUniqueSlug("bio"),
        title: "Link in Bio",
        badge: "Link in Bio",
        summary: `All official social accounts and featured links for ${siteTitle}.`,
        body: [
          "Zero-maintenance Link-in-Bio page synced directly with your HEAV3NS-PRESS theme.",
          "Chat with the builder or use Studio to add, update, or remove connected accounts anytime.",
        ],
        sections: [
          {
            id: `sec_links_${Date.now().toString(36)}`,
            type: "links",
            heading: siteTitle,
            handle: `@${siteTitle.toLowerCase().replace(/[^a-z0-9]+/g, "").slice(0, 20) || "creator"}`,
            bio: `Official links & accounts for ${siteTitle}.`,
            items: [],
          },
        ],
        nav_placement: "header",
        nav_group: "Social",
      };
    case "about":
      return {
        slug: makeUniqueSlug("about"),
        title: "About Us",
        badge: "Company",
        summary: `Our mission, publishing architecture, and standards behind ${siteTitle}.`,
        body: [
          `${siteTitle} runs on HEAV3NS-PRESS with a content-addressable storage ledger, paired with hot-swappable HEAV3NS-MICRO overlays for rapid editorial iteration.`,
          "Every published page includes clean semantic markup, XML sitemaps, and RSS/Atom/llms.txt syndication out of the box.",
        ],
        sections: [createDefaultSection("stats")],
        nav_placement: "auto",
        nav_group: "Company",
      };
    case "privacy":
      return {
        slug: makeUniqueSlug("privacy"),
        title: "Privacy Policy",
        badge: "Legal · Privacy",
        summary: `How ${siteTitle} collects, uses, and safeguards visitor information.`,
        body: [
          `${siteTitle} practices strict data minimization. Standard page delivery on HEAV3NS-PRESS serves pre-rendered content without third-party ad trackers.`,
          "Any contact inquiries or account details submitted directly are used solely to fulfill your request, protected in transit, and never sold to external brokers.",
        ],
        sections: [],
        nav_placement: "footer",
        nav_group: "Legal",
      };
    case "cookies":
      return {
        slug: makeUniqueSlug("cookies"),
        title: "Cookie Policy",
        badge: "Legal · Cookies",
        summary: `Details on strictly necessary storage, preferences, and cookie controls on ${siteTitle}.`,
        body: [
          `${siteTitle} uses only essential browser storage required for core navigation, accessibility preferences, and session integrity.`,
          "Non-essential advertising cookies are disabled by default. You can inspect or clear browser storage anytime in your browser settings.",
        ],
        sections: [],
        nav_placement: "footer",
        nav_group: "Legal",
      };
    case "terms":
      return {
        slug: makeUniqueSlug("terms"),
        title: "Terms of Service",
        badge: "Legal · Terms",
        summary: `Guidelines, content ownership, and acceptable use governing ${siteTitle}.`,
        body: [
          `By accessing or using ${siteTitle}, you agree to comply with applicable laws and refrain from abusive scraping, unauthorized automated load, or redistribution that violates copyright.`,
          "All trademarks, articles, and original works remain the property of their respective authors unless explicitly licensed otherwise.",
        ],
        sections: [],
        nav_placement: "footer",
        nav_group: "Legal",
      };
    case "contact":
      return {
        slug: makeUniqueSlug("contact"),
        title: "Contact",
        badge: "Company",
        summary: `Reach the ${siteTitle} editorial and support team.`,
        body: [
          `Have feedback, press inquiries, or legal questions regarding ${siteTitle}? Reach out through our published channels or official feed metadata.`,
        ],
        sections: [createDefaultSection("cta")],
        nav_placement: "footer",
        nav_group: "Company",
      };
    case "pricing":
      return {
        slug: makeUniqueSlug("pricing"),
        title: "Pricing & Plans",
        badge: "Plans",
        summary: "Transparent multi-tenant tiers backed by HEAV3NS-PRESS quotas.",
        body: ["Scale from a free personal publication to federated enterprise workspaces."],
        sections: [createDefaultSection("cards"), createDefaultSection("faq")],
        nav_group: "Product",
      };
    case "faq":
      return {
        slug: makeUniqueSlug("faq"),
        title: "FAQ & Architecture",
        badge: "Help",
        summary: "Answers on immutable core containers, CAS storage, and React overlays.",
        body: ["Everything you need to know about publishing with HEAV3NS-MICRO."],
        sections: [createDefaultSection("faq"), createDefaultSection("cta")],
        nav_group: "Resources",
      };
    case "changelog":
      return {
        slug: makeUniqueSlug("changelog"),
        title: "Release Notes",
        badge: "Changelog",
        summary: "Recent HEAV3NS-MICRO page updates and React client improvements.",
        body: ["Each overlay revision is content-addressed and tracked without core downtime."],
        sections: [createDefaultSection("stats")],
        nav_group: "Resources",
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

export const STANDARD_PAGE_KINDS = ["about", "privacy", "cookies", "terms"] as const;

export function findMissingStandardBlueprints(
  pages: CmsPageOverlay[],
): ("about" | "privacy" | "cookies" | "terms")[] {
  const slugs = pages.map((p) => p.slug.toLowerCase());
  const hasMatch = (kind: (typeof STANDARD_PAGE_KINDS)[number]) =>
    slugs.some((s) =>
      kind === "cookies"
        ? s === "cookies" || s.startsWith("cookie")
        : s === kind || s.startsWith(`${kind}-`),
    );
  return STANDARD_PAGE_KINDS.filter((kind) => !hasMatch(kind));
}

export function ensureStandardSitePages(
  pages: CmsPageOverlay[],
  siteTitle = "This Site",
): CmsPageOverlay[] {
  const missing = findMissingStandardBlueprints(pages);
  if (missing.length === 0) return pages;
  const next = [...pages];
  for (const kind of missing) {
    next.push(
      createBlueprintPage(
        kind,
        next.map((p) => p.slug),
        siteTitle,
      ),
    );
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

  const surfaceVars =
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

  const fontStack =
    theme.font === "serif"
      ? 'Georgia, "Times New Roman", serif'
      : theme.font === "mono"
        ? '"JetBrains Mono", ui-monospace, SFMono-Regular, monospace'
        : 'Inter, ui-sans-serif, system-ui, -apple-system, sans-serif';

  const radiusVal =
    theme.radius === "sharp" ? "4px" : theme.radius === "pill" ? "20px" : "12px";

  const spacing =
    density === "compact"
      ? { pad: "1.15rem", gap: "0.9rem" }
      : density === "airy"
        ? { pad: "2.1rem", gap: "1.65rem" }
        : { pad: "1.6rem", gap: "1.25rem" };

  const maxW = layout === "editorial" ? "760px" : "1120px";

  return `/* HEAV3NS-MICRO Theme Variables (never modifies HEAV3NS-PRESS core runtime) */
:root {
  --cms-bg: ${surfaceVars.bg};
  --cms-surface: ${surfaceVars.surface};
  --cms-border: ${surfaceVars.border};
  --cms-text: ${surfaceVars.text};
  --cms-muted: ${surfaceVars.muted};
  --cms-accent: ${accent.primary};
  --cms-accent-soft: ${surfaceVars.softBadgeBg};
  --cms-accent-text: ${surfaceVars.softBadgeFg};
  --cms-radius: ${radiusVal};
  --cms-font: ${fontStack};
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

export function slugifyPageTitle(title: string): string {
  const slug = title
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return slug || "page";
}

