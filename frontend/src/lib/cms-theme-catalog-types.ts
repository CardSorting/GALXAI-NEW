// [LAYER: UI]
import type { SiteThemeBinding } from "@/types/galxai";
import {
  type MicroDensity,
  type MicroFont,
  type MicroLayout,
  type MicroRadius,
  type MicroSurface,
} from "./micro-cms-presets.ts";

export type ThemeCategory =
  | "personal_portfolio"
  | "small_business"
  | "professional_services"
  | "creative_studio"
  | "product_landing"
  | "editorial_publishing"
  | "community_org"
  | "independent_storefront";

export const THEME_CATEGORY_LABELS: Record<ThemeCategory, string> = {
  personal_portfolio: "Personal & Portfolio",
  small_business: "Small Business",
  professional_services: "Professional Services",
  creative_studio: "Creative Studio & Artists",
  product_landing: "Product Landing",
  editorial_publishing: "Editorial & Publishing",
  community_org: "Community & Organization",
  independent_storefront: "Independent Storefront",
};

export interface ThemeMarketplaceMeta {
  genre: string;
  professions: string[];
  industry_verticals: string[];
  collection_badges: string[];
  use_cases: string[];
  featured_highlights?: string[];
  ideal_team_size?: string;
  release_notes?: string;
  contrast_ratio_milli: number;
}

export interface ThemeMarketplaceCollection {
  collection_id: string;
  title: string;
  subtitle: string;
  description: string;
  badge: string;
  theme_ids: string[];
}

export interface ThemeFacetBucket {
  key: string;
  label: string;
  count: number;
}

export interface ThemeMarketplaceOverview {
  total_themes: number;
  featured_theme_ids: string[];
  collections: ThemeMarketplaceCollection[];
  category_facets: ThemeFacetBucket[];
  genre_facets: ThemeFacetBucket[];
  profession_facets: ThemeFacetBucket[];
  surface_facets: ThemeFacetBucket[];
  layout_facets: ThemeFacetBucket[];
  component_facets: ThemeFacetBucket[];
}

export type ThemeVoteKind = "none" | "like" | "dislike";

export interface ThemeReviewRecord {
  comment_id: string;
  theme_id: string;
  tenant_id: string;
  author_label: string;
  author_role: string;
  rating?: number | null;
  headline?: string | null;
  body: string;
  parent_comment_id?: string | null;
  helpful_count: number;
  created_at: string;
}

export interface ThemeCommunitySummary {
  theme_id: string;
  likes: number;
  dislikes: number;
  favorites_count: number;
  review_count: number;
  comment_count: number;
  avg_rating_milli: number;
  rating_histogram: number[];
  viewer_vote: ThemeVoteKind;
  viewer_favorited: boolean;
}

export interface ThemePaginationMeta {
  page: number;
  per_page: number;
  total_items: number;
  total_pages: number;
  has_next: boolean;
  has_prev: boolean;
}

export interface ThemeCommunityDetail {
  summary: ThemeCommunitySummary;
  reviews: ThemeReviewRecord[];
  similar_theme_ids: string[];
}

export interface ThemeFavoriteListResponse {
  favorite_theme_ids: string[];
  themes: CmsThemeManifest[];
}

export type ThemeSortKey =
  | "featured"
  | "popular"
  | "top_rated"
  | "most_liked"
  | "newest"
  | "contrast_desc"
  | "templates_desc"
  | "name_asc";

export interface ThemeCatalogFilterParams {
  category?: string;
  surface?: string;
  layout?: string;
  font?: string;
  genre?: string;
  profession?: string;
  collection?: string;
  component?: string;
  sort?: ThemeSortKey;
  q?: string;
  favorites_only?: boolean;
  page?: number;
  per_page?: number;
}

export interface ThemeColorPalette {
  bg: string;
  surface: string;
  surface_2: string;
  border: string;
  text: string;
  muted: string;
  accent: string;
  accent_secondary: string;
  accent_solid: string;
  hero_title_start: string;
  hero_title_end: string;
  surface_mode: MicroSurface;
  accent_key: string;
}

export interface ThemeTypography {
  heading_font: string;
  body_font: string;
  mono_font: string;
  font_preset: MicroFont;
  base_size_px: number;
  scale_ratio_milli: number;
  heading_weight: number;
  line_height_milli: number;
}

export interface ThemeVisualTokens {
  layout_mode: MicroLayout;
  header_style: string;
  footer_style: string;
  hero_style: string;
  density: MicroDensity;
  radius_preset: MicroRadius;
  radius_card_px: number;
  radius_hero_px: number;
  radius_button_px: number;
  border_width_px: number;
  shadow_style: string;
  max_width_px: number;
  grid_min_col_px: number;
  mobile_bp_px: number;
  tablet_bp_px: number;
  desktop_bp_px: number;
}

export interface ThemePageTemplate {
  template_id: string;
  slug: string;
  title: string;
  badge: string;
  summary: string;
  body: string[];
  sections: unknown[];
  nav_placement?: "auto" | "header" | "footer" | "hidden";
  nav_group?: string;
}

export interface ThemeComponentSpec {
  component_id: string;
  kind: string;
  label: string;
  description: string;
}

export interface CmsThemeManifest {
  theme_id: string;
  name: string;
  tagline: string;
  description: string;
  category: ThemeCategory;
  schema_version: number;
  version: string;
  min_engine_version: string;
  author: string;
  is_builtin: boolean;
  tags: string[];
  style_traits: string[];
  marketplace: ThemeMarketplaceMeta;
  palette: ThemeColorPalette;
  typography: ThemeTypography;
  visual: ThemeVisualTokens;
  templates: ThemePageTemplate[];
  components: ThemeComponentSpec[];
  overridable_fields: string[];
}

export interface ThemeRecommendation {
  theme_id: string;
  name: string;
  category: ThemeCategory;
  score_milli: number;
  content_affinity_milli: number;
  similarity_milli: number;
  empirical_bayes_rate_milli: number;
  style_cluster: string;
  reasons: string[];
}

export interface SiteThemeStateResponse {
  app_id: string;
  active_binding: SiteThemeBinding;
  resolved_manifest: CmsThemeManifest;
  compatibility: "compatible" | "auto_migrated" | "incompatible_major";
  available_upgrade_version?: string | null;
}

export const SANS =
  'ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif';
export const SERIF = 'Georgia, Cambria, "Times New Roman", serif';
export const MONO = 'ui-monospace, SFMono-Regular, Menlo, Monaco, monospace';

export const OVERRIDABLE = [
  "site_title",
  "subtitle",
  "accent",
  "accent_secondary",
  "accent_solid",
  "bg",
  "surface",
  "text",
  "muted",
  "surface_mode",
  "accent_key",
  "font_preset",
  "radius_preset",
  "layout_mode",
  "header_style",
  "footer_style",
  "density",
  "default_locale",
  "enabled_locales",
];

function relLumChannel(c: number): number {
  const s = c / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

export function computeHexContrastMilli(hexA: string, hexB: string): number {
  const parse = (h: string) => {
    const clean = h.replace("#", "");
    if (clean.length !== 6) return [15, 23, 42] as const;
    return [
      parseInt(clean.slice(0, 2), 16) || 0,
      parseInt(clean.slice(2, 4), 16) || 0,
      parseInt(clean.slice(4, 6), 16) || 0,
    ] as const;
  };
  const [r1, g1, b1] = parse(hexA);
  const [r2, g2, b2] = parse(hexB);
  const l1 = 0.2126 * relLumChannel(r1) + 0.7152 * relLumChannel(g1) + 0.0722 * relLumChannel(b1);
  const l2 = 0.2126 * relLumChannel(r2) + 0.7152 * relLumChannel(g2) + 0.0722 * relLumChannel(b2);
  const hi = Math.max(l1, l2);
  const lo = Math.min(l1, l2);
  return Math.round(((hi + 0.05) / (lo + 0.05)) * 1000);
}

const IDEAL_TEAM_BY_CATEGORY: Record<ThemeCategory, string> = {
  personal_portfolio: "Solo Creators & Independent Principals",
  small_business: "Local Teams (1–25 Staff)",
  professional_services: "Practices & Boutiques (2–80 Advisors)",
  creative_studio: "Studios & Collectives (2–30 Makers)",
  product_landing: "Startups & Product Teams (3–150)",
  editorial_publishing: "Writers, Editors & Newsrooms (1–40)",
  community_org: "Nonprofits, Labs & Guilds (5–500 Members)",
  independent_storefront: "Makers & D2C Merchants (1–35 Staff)",
};

function enrichTemplateFlows(input: {
  name: string;
  category: ThemeCategory;
  professions: string[];
  industry_verticals: string[];
  use_cases: string[];
  contrastRatioMilli: number;
  templates: ThemePageTemplate[];
}): ThemePageTemplate[] {
  const profession = input.professions[0] ?? THEME_CATEGORY_LABELS[input.category];
  const vertical = input.industry_verticals[0] ?? THEME_CATEGORY_LABELS[input.category];
  const primaryUc = input.use_cases[0] ?? "Get Started";
  const secondUc = input.use_cases[1] ?? "Explore Offerings";
  const ratio = `${(input.contrastRatioMilli / 1000).toFixed(1)}:1`;

  return input.templates.map((tpl, idx) => {
    const sections = [...(tpl.sections ?? [])];
    const hasType = (kind: string) =>
      sections.some((s) => Boolean(s && typeof s === "object" && (s as Record<string, unknown>).type === kind));
    const slugLow = tpl.slug.toLowerCase();

    if (idx === 0 || slugLow === "home") {
      if (!hasType("stats")) {
        sections.unshift({
          id: `${tpl.template_id}_flow_stats`,
          type: "stats",
          heading: "Key Highlights",
          items: [
            { label: "Primary Specialty", value: profession },
            { label: "Accessibility", value: `${ratio} WCAG` },
            { label: "Focus Track", value: primaryUc },
          ],
        });
      }
      if (!hasType("feature_split")) {
        sections.push({
          id: `${tpl.template_id}_flow_split`,
          type: "feature_split",
          heading: `How ${input.name} Works`,
          eyebrow: vertical,
          title: secondUc,
          description: tpl.summary,
          bullets: [
            `Built specifically for ${profession} storytelling`,
            `Responsive narrative flow across ${tpl.badge || "core"} sections`,
            "Preserves existing copy across instant theme switches",
          ],
        });
      }
      if (!hasType("testimonials")) {
        sections.push({
          id: `${tpl.template_id}_flow_proof`,
          type: "testimonials",
          heading: "Client & Reader Perspective",
          items: [
            {
              quote: `${input.name} organized our ${primaryUc} and core narrative clearly from day one.`,
              author: "Managing Partner",
              role: `${profession} · ${vertical}`,
            },
          ],
        });
      }
      if (!hasType("cta")) {
        sections.push({
          id: `${tpl.template_id}_flow_cta`,
          type: "cta",
          heading: `Ready to Launch ${primaryUc}?`,
          subtext: `Start immediately with curated ${input.name} sections tailored to ${profession} teams.`,
          buttonLabel: primaryUc,
        });
      }
      return { ...tpl, sections };
    }

    if (sections.length < 2) {
      const isPricing = ["pricing", "editions", "service", "catalog", "classes", "offers", "shop"].includes(slugLow);
      const isContact = ["contact", "booking", "appointments", "visit", "subscribe", "stockists", "join", "support"].includes(slugLow);
      const isWork = ["work", "builds", "works", "gallery", "projects", "menu", "recipes", "pantry", "collection"].includes(slugLow);

      if (isPricing && !hasType("pricing_tiers")) {
        const unit = input.category === "independent_storefront" ? "$140" : "$490";
        sections.push({
          id: `${tpl.template_id}_flow_tiers`,
          type: "pricing_tiers",
          heading: tpl.title,
          items: [
            {
              name: `Core ${primaryUc}`,
              price: unit,
              description: `Essential engagement for ${profession} teams.`,
              features: ["Direct onboarding", "Transparent deliverable scope", "Dedicated support"],
              ctaLabel: primaryUc,
            },
            {
              name: `Complete ${secondUc}`,
              price: "Custom",
              description: `Full-scope partnership across ${vertical}.`,
              features: ["Priority turnaround", "Quarterly strategy review", "Custom integrations"],
              ctaLabel: "Request Scope",
            },
          ],
        });
      } else if (isWork && !hasType("gallery")) {
        sections.push({
          id: `${tpl.template_id}_flow_gallery`,
          type: "gallery",
          heading: tpl.title,
          items: [
            { title: `${primaryUc} Showcase`, caption: `${profession} · Featured Plate`, aspect: "16:10" },
            { title: `${secondUc} Edition`, caption: `${vertical} · Highlight`, aspect: "16:10" },
          ],
        });
      } else if (isContact && !hasType("faq")) {
        sections.push({
          id: `${tpl.template_id}_flow_faq`,
          type: "faq",
          heading: "Common Questions & Intake",
          items: [
            {
              question: `How quickly do ${profession} inquiries receive a response?`,
              answer: "All inquiries submitted through direct channels are reviewed within one business day.",
            },
            {
              question: "What details help prepare an initial scope?",
              answer: `Share your timeline, goals around ${primaryUc}, and preferred format.`,
            },
          ],
        });
      } else if (!hasType("timeline")) {
        sections.push({
          id: `${tpl.template_id}_flow_timeline`,
          type: "timeline",
          heading: tpl.title,
          items: [
            { phase: "Phase 01", title: primaryUc, description: tpl.summary },
            { phase: "Phase 02", title: secondUc, description: `Structured delivery aligned with ${vertical} standards.` },
          ],
        });
      }

      if (!hasType("cta")) {
        sections.push({
          id: `${tpl.template_id}_flow_cta`,
          type: "cta",
          heading: `Continue with ${input.name}`,
          subtext: `Explore ${primaryUc} or connect directly with our ${profession} desk.`,
          buttonLabel: primaryUc,
        });
      }
    }

    return { ...tpl, sections };
  });
}

export function makeTheme(input: {
  id: string;
  name: string;
  tagline: string;
  description: string;
  category: ThemeCategory;
  version?: string;
  tags: string[];
  style_traits: string[];
  genre: string;
  professions: string[];
  industry_verticals: string[];
  collection_badges: string[];
  use_cases: string[];
  featured_highlights?: string[];
  ideal_team_size?: string;
  release_notes?: string;
  palette: ThemeColorPalette;
  typography: Partial<ThemeTypography> & {
    font_preset: MicroFont;
    heading_font: string;
    body_font: string;
  };
  visual: Partial<ThemeVisualTokens> & {
    layout_mode: MicroLayout;
    header_style: string;
    footer_style: string;
    hero_style: string;
    density: MicroDensity;
    radius_preset: MicroRadius;
  };
  templates: ThemePageTemplate[];
  components: ThemeComponentSpec[];
}): CmsThemeManifest {
  const version = input.version ?? "1.0.0";
  const contrastRatioMilli = computeHexContrastMilli(input.palette.text, input.palette.bg);
  const badges = [...input.collection_badges];
  const pushBadge = (b: string) => {
    if (!badges.includes(b)) badges.push(b);
  };
  if (contrastRatioMilli >= 10000) pushBadge("highest_wcag_contrast");
  if (input.palette.surface_mode === "dark") pushBadge("dark_mode_flagships");
  if (
    input.palette.surface_mode === "paper" ||
    input.style_traits.some((t) => t === "minimal" || t === "archival" || t === "paper")
  ) {
    pushBadge("minimalist_paper_craft");
  }
  if (
    input.category === "community_org" ||
    ["academic_cv", "cohort_academy", "civic_collective", "nonprofit_philanthropy"].includes(
      input.genre,
    )
  ) {
    pushBadge("community_civic_impact");
  }

  const featuredHighlights = input.featured_highlights ?? [
    `${input.templates.length} starter pages & ${input.components.length} modular section blueprints ready to publish`,
    `WCAG verified ${(contrastRatioMilli / 1000).toFixed(1)}:1 foreground contrast on ${input.palette.surface_mode} surface`,
    `${input.visual.layout_mode.replaceAll("_", " ")} layout with ${input.visual.header_style.replaceAll("_", " ")} header & ${input.visual.radius_preset} radius system`,
    ...(input.professions[0] ? [`Tuned specifically for ${input.professions[0]} workflows`] : []),
  ];

  return {
    theme_id: input.id,
    name: input.name,
    tagline: input.tagline,
    description: input.description,
    category: input.category,
    schema_version: 1,
    version,
    min_engine_version: "1.0.0",
    author: "HEAV3NS Design System",
    is_builtin: true,
    tags: input.tags,
    style_traits: input.style_traits,
    marketplace: {
      genre: input.genre,
      professions: input.professions,
      industry_verticals: input.industry_verticals,
      collection_badges: badges,
      use_cases: input.use_cases,
      featured_highlights: featuredHighlights,
      ideal_team_size: input.ideal_team_size ?? IDEAL_TEAM_BY_CATEGORY[input.category],
      release_notes:
        input.release_notes ??
        `v${version} — Includes responsive ${input.templates.length} starter pages, dark/light alternate tokens, and full WCAG contrast verification.`,
      contrast_ratio_milli: contrastRatioMilli,
    },
    palette: input.palette,
    typography: {
      mono_font: MONO,
      base_size_px: 16,
      scale_ratio_milli: 1250,
      heading_weight: 700,
      line_height_milli: 1600,
      ...input.typography,
    },
    visual: {
      radius_card_px: 14,
      radius_hero_px: 18,
      radius_button_px: 10,
      border_width_px: 1,
      shadow_style: "soft",
      max_width_px: 1080,
      grid_min_col_px: 290,
      mobile_bp_px: 520,
      tablet_bp_px: 780,
      desktop_bp_px: 1120,
      ...input.visual,
    },
    templates: enrichTemplateFlows({
      name: input.name,
      category: input.category,
      professions: input.professions,
      industry_verticals: input.industry_verticals,
      use_cases: input.use_cases,
      contrastRatioMilli,
      templates: input.templates,
    }),
    components: input.components,
    overridable_fields: OVERRIDABLE,
  };
}
