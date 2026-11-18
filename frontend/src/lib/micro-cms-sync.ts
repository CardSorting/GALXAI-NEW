// [LAYER: UI]
import type { AppFile, CmsPageOverlay, CmsSectionBlock } from "@/types/galxai";
import {
  normalizeAccentKey,
  type MicroThemeConfig,
} from "./micro-cms-presets.ts";
export * from "./micro-cms-presets.ts";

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
      parsed.layout === "garden" ||
      parsed.layout === "split_hero" ||
      parsed.layout === "magazine" ||
      parsed.layout === "storefront_grid" ||
      parsed.layout === "studio_bento"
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
    if (typeof parsed.themeId === "string" && parsed.themeId.trim()) result.themeId = parsed.themeId.trim();
    if (typeof parsed.themeVersion === "string" && parsed.themeVersion.trim()) result.themeVersion = parsed.themeVersion.trim();
    if (typeof parsed.headerStyle === "string" && parsed.headerStyle.trim()) result.headerStyle = parsed.headerStyle.trim();
    if (typeof parsed.footerStyle === "string" && parsed.footerStyle.trim()) result.footerStyle = parsed.footerStyle.trim();
    if (typeof parsed.heroStyle === "string" && parsed.heroStyle.trim()) result.heroStyle = parsed.heroStyle.trim();
    if (typeof parsed.shadowStyle === "string" && parsed.shadowStyle.trim()) result.shadowStyle = parsed.shadowStyle.trim();
    if (typeof parsed.headingFont === "string" && parsed.headingFont.trim()) result.headingFont = parsed.headingFont.trim();
    if (typeof parsed.bodyFont === "string" && parsed.bodyFont.trim()) result.bodyFont = parsed.bodyFont.trim();
    if (typeof parsed.maxWidthPx === "number") result.maxWidthPx = parsed.maxWidthPx;
    if (typeof parsed.gridMinColPx === "number") result.gridMinColPx = parsed.gridMinColPx;
    if (typeof parsed.radiusCardPx === "number") result.radiusCardPx = parsed.radiusCardPx;
    if (typeof parsed.radiusHeroPx === "number") result.radiusHeroPx = parsed.radiusHeroPx;
    if (typeof parsed.radiusButtonPx === "number") result.radiusButtonPx = parsed.radiusButtonPx;
    if (typeof parsed.mobileBpPx === "number") result.mobileBpPx = parsed.mobileBpPx;
    if (typeof parsed.tabletBpPx === "number") result.tabletBpPx = parsed.tabletBpPx;
    if (parsed.customPalette && typeof parsed.customPalette === "object") {
      result.customPalette = parsed.customPalette;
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
    ...(theme.themeId ? { themeId: theme.themeId } : {}),
    ...(theme.themeVersion ? { themeVersion: theme.themeVersion } : {}),
    ...(theme.headerStyle ? { headerStyle: theme.headerStyle } : {}),
    ...(theme.footerStyle ? { footerStyle: theme.footerStyle } : {}),
    ...(theme.heroStyle ? { heroStyle: theme.heroStyle } : {}),
    ...(theme.shadowStyle ? { shadowStyle: theme.shadowStyle } : {}),
    ...(theme.headingFont ? { headingFont: theme.headingFont } : {}),
    ...(theme.bodyFont ? { bodyFont: theme.bodyFont } : {}),
    ...(theme.maxWidthPx ? { maxWidthPx: theme.maxWidthPx } : {}),
    ...(theme.gridMinColPx ? { gridMinColPx: theme.gridMinColPx } : {}),
    ...(theme.radiusCardPx ? { radiusCardPx: theme.radiusCardPx } : {}),
    ...(theme.radiusHeroPx ? { radiusHeroPx: theme.radiusHeroPx } : {}),
    ...(theme.radiusButtonPx ? { radiusButtonPx: theme.radiusButtonPx } : {}),
    ...(theme.mobileBpPx ? { mobileBpPx: theme.mobileBpPx } : {}),
    ...(theme.tabletBpPx ? { tabletBpPx: theme.tabletBpPx } : {}),
    ...(theme.customPalette ? { customPalette: theme.customPalette } : {}),
  };
  return `// HEAV3NS-MICRO Page & Customization Overlay (edits here never mutate HEAV3NS-PRESS core)
export type CmsSectionBlock =
  | { id: string; type: "stats"; heading: string; items: { label: string; value: string }[] }
  | { id: string; type: "cards"; heading: string; items: { title: string; tag: string; description: string }[] }
  | { id: string; type: "faq"; heading: string; items: { question: string; answer: string }[] }
  | { id: string; type: "cta"; heading: string; subtext: string; buttonLabel: string }
  | {
      id: string;
      type: "links";
      heading: string;
      handle?: string;
      bio?: string;
      items: { id: string; platform: string; label: string; handle?: string; href: string }[];
    }
  | { id: string; type: "testimonials"; heading: string; items: { quote: string; author: string; role?: string }[] }
  | { id: string; type: "timeline"; heading: string; items: { phase: string; title: string; description: string }[] }
  | { id: string; type: "gallery"; heading: string; items: { title: string; caption: string; aspect?: string }[] }
  | { id: string; type: "pricing_tiers"; heading: string; items: { name: string; price: string; period?: string; badge?: string; features: string[]; ctaLabel?: string }[] }
  | { id: string; type: "feature_split"; heading: string; eyebrow?: string; title: string; description: string; bullets: string[] };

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
  layout?: "showcase" | "editorial" | "docs" | "garden" | "split_hero" | "magazine" | "storefront_grid" | "studio_bento";
  density?: "compact" | "comfortable" | "airy";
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
  customPalette?: Record<string, string>;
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
    case "testimonials":
      return {
        id,
        type: "testimonials",
        heading: "Customer Voices",
        items: [
          {
            quote: "Thoughtful design system and zero-friction publishing.",
            author: "Jordan M.",
            role: "Founder",
          },
        ],
      };
    case "timeline":
      return {
        id,
        type: "timeline",
        heading: "Milestones & Schedule",
        items: [
          {
            phase: "Phase 01",
            title: "Initial Launch",
            description: "Published modular theme configuration.",
          },
        ],
      };
    case "gallery":
      return {
        id,
        type: "gallery",
        heading: "Visual Showcase",
        items: [
          {
            title: "Featured Plate",
            caption: "Design composition · 2026",
            aspect: "16:9",
          },
        ],
      };
    case "pricing_tiers":
      return {
        id,
        type: "pricing_tiers",
        heading: "Plans & Tiers",
        items: [
          {
            name: "Standard",
            price: "$29",
            period: "/ mo",
            badge: "Popular",
            features: ["Custom Themes", "Global Edge"],
            ctaLabel: "Select Plan",
          },
        ],
      };
    case "feature_split":
      return {
        id,
        type: "feature_split",
        heading: "Capability Spotlight",
        eyebrow: "Architecture",
        title: "Content-Preserving Themes",
        description: "Swap visual identity anytime without rebuilding your site copy.",
        bullets: ["Semantic tokens", "Responsive layouts"],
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

export function slugifyPageTitle(title: string): string {
  const slug = title
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return slug || "page";
}

