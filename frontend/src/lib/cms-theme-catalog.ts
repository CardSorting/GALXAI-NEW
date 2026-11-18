// [LAYER: UI]
import type { CmsPageOverlay, ThemeUserOverrides } from "@/types/galxai";
import { BUILTIN_THEMES_PART_1 } from "./cms-theme-catalog-data.ts";
import { BUILTIN_THEMES_PART_2 } from "./cms-theme-catalog-extra.ts";
import { BUILTIN_THEMES_PART_3 } from "./cms-theme-catalog-extra2.ts";
import {
  THEME_CATEGORY_LABELS,
  type CmsThemeManifest,
  type ThemeCatalogFilterParams,
  type ThemeCommunitySummary,
  type ThemeFacetBucket,
  type ThemeMarketplaceCollection,
  type ThemeMarketplaceOverview,
  type ThemePaginationMeta,
  type ThemeRecommendation,
} from "./cms-theme-catalog-types.ts";
import {
  normalizeAccentKey,
  type MicroDensity,
  type MicroFont,
  type MicroLayout,
  type MicroRadius,
  type MicroSurface,
  type MicroThemeConfig,
} from "./micro-cms-presets.ts";

export * from "./cms-theme-catalog-types.ts";

export const BUILTIN_CMS_THEMES: CmsThemeManifest[] = [
  ...BUILTIN_THEMES_PART_1,
  ...BUILTIN_THEMES_PART_2,
  ...BUILTIN_THEMES_PART_3,
];

const COLLECTION_DEFS: Array<Omit<ThemeMarketplaceCollection, "theme_ids">> = [
  {
    collection_id: "staff_picks",
    title: "Staff Picks & Flagship Systems",
    subtitle: "Editorially vetted, highest-contrast starting points across core genres",
    description:
      "Signature visual architectures balancing distinctive typography, responsive grids, and accessibility.",
    badge: "Staff Pick",
  },
  {
    collection_id: "commerce_and_saas",
    title: "High-Conversion Storefronts & SaaS",
    subtitle: "Pricing tiers, product lookbooks, and fintech launchpads",
    description:
      "Built for digital products, developer tools, luxury goods, and independent D2C storefronts.",
    badge: "Conversion",
  },
  {
    collection_id: "editorial_and_newsletters",
    title: "Editorial, Newsletters & Long-Form Press",
    subtitle: "Print-inspired typography tuned for deep reading and archives",
    description:
      "Distinguished serif hierarchies, magazine issues, cultural zines, and newsletter hubs.",
    badge: "Editorial",
  },
  {
    collection_id: "hospitality_clinics_firms",
    title: "Hospitality, Wellness, Legal & Advisory",
    subtitle: "Trust-first templates for local establishments, firms, and practices",
    description:
      "Service menus, reservations, practice credentials, capital portfolios, and real estate showcases.",
    badge: "Pro & Local",
  },
  {
    collection_id: "portfolios_creators_studios",
    title: "Portfolios, Creators, Architecture & Film",
    subtitle: "Expressive showcases for studios, academics, filmmakers, and artists",
    description:
      "Asymmetric splits, exhibitions, monographs, reels, and creator bio channels.",
    badge: "Showcase",
  },
  {
    collection_id: "docs_events_academies",
    title: "Developer Docs, Conferences & Academies",
    subtitle: "Structured knowledge bases, schedules, speakers, and cohorts",
    description:
      "Outline navigation, API quickstarts, summit agendas, civic collectives, and curricula.",
    badge: "Structured",
  },
  {
    collection_id: "minimalist_paper_craft",
    title: "Minimalist Paper & Archival Craft",
    subtitle: "Warm stationery surfaces, crisp hairline rules, and tactile print craft",
    description:
      "Calm warm-paper canvases engineered for long-form essays, resumes, monographs, and ceramics.",
    badge: "Archival",
  },
  {
    collection_id: "dark_mode_flagships",
    title: "Dark-Mode Flagship Canvases",
    subtitle: "OLED-ready obsidian surfaces paired with crisp luminous accents",
    description:
      "High-contrast dark visual systems engineered for tech launches, audio hardware, film, and studios.",
    badge: "Dark Mode",
  },
  {
    collection_id: "community_civic_impact",
    title: "Civic, Academic & Nonprofit Impact",
    subtitle: "Accessible public-interest layouts for foundations, guilds, and scholarly labs",
    description:
      "Inclusive structured templates with open research indexes, grant cycles, and community calendars.",
    badge: "Civic & Edu",
  },
  {
    collection_id: "highest_wcag_contrast",
    title: "Highest WCAG Contrast (AAA / 10:1+)",
    subtitle: "Ultra-legible typography exceeding AAA 10:1 foreground-to-background clarity",
    description:
      "Vetted ultra-high-contrast color systems prioritizing eye comfort across clinical, editorial, and docs sites.",
    badge: "10:1+ AAA",
  },
];

export const MARKETPLACE_COLLECTIONS = COLLECTION_DEFS;

export function themeBelongsToCollection(
  theme: CmsThemeManifest,
  collectionId: string,
  badge?: string,
): boolean {
  const cLower = collectionId.toLowerCase();
  if (
    theme.marketplace.collection_badges.some(
      (b) => b.toLowerCase() === cLower || (badge && b.toLowerCase() === badge.toLowerCase()),
    )
  ) {
    return true;
  }
  switch (cLower) {
    case "minimalist_paper_craft":
      return (
        theme.palette.surface_mode === "paper" ||
        theme.style_traits.some((s) => s === "paper" || s === "minimal" || s === "archival")
      );
    case "dark_mode_flagships":
      return theme.palette.surface_mode === "dark";
    case "community_civic_impact":
      return (
        theme.category === "community_org" ||
        ["academic_cv", "cohort_academy", "civic_collective", "nonprofit_philanthropy"].includes(
          theme.marketplace.genre,
        )
      );
    case "highest_wcag_contrast":
      return theme.marketplace.contrast_ratio_milli >= 10000;
    default:
      return false;
  }
}

function humanizeFacetKey(raw: string): string {
  return raw
    .split(/[_-]+/)
    .filter(Boolean)
    .map((p) => p.charAt(0).toUpperCase() + p.slice(1))
    .join(" ");
}

export function buildLocalMarketplaceOverview(
  themes: CmsThemeManifest[] = BUILTIN_CMS_THEMES,
): ThemeMarketplaceOverview {
  const collections: ThemeMarketplaceCollection[] = COLLECTION_DEFS.map((def) => ({
    ...def,
    theme_ids: themes
      .filter((t) => themeBelongsToCollection(t, def.collection_id, def.badge))
      .map((t) => t.theme_id),
  }));

  const featured_theme_ids = themes
    .filter((t) => t.marketplace.collection_badges.includes("staff_picks"))
    .slice(0, 6)
    .map((t) => t.theme_id);

  const countMap = (items: string[]): ThemeFacetBucket[] => {
    const counts = new Map<string, number>();
    for (const item of items) {
      if (!item) continue;
      counts.set(item, (counts.get(item) ?? 0) + 1);
    }
    return [...counts.entries()].map(([key, count]) => ({
      key,
      label: humanizeFacetKey(key),
      count,
    }));
  };

  const professionCounts = new Map<string, number>();
  for (const theme of themes) {
    for (const prof of theme.marketplace.professions) {
      professionCounts.set(prof, (professionCounts.get(prof) ?? 0) + 1);
    }
  }
  const profession_facets = [...professionCounts.entries()]
    .map(([label, count]) => ({ key: label, label, count }))
    .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));

  const compKinds: string[] = [];
  for (const theme of themes) {
    const seen = new Set(theme.components.map((c) => c.kind));
    for (const kind of seen) compKinds.push(kind);
  }

  return {
    total_themes: themes.length,
    featured_theme_ids,
    collections,
    category_facets: (Object.keys(THEME_CATEGORY_LABELS) as Array<keyof typeof THEME_CATEGORY_LABELS>)
      .map((key) => ({
        key,
        label: THEME_CATEGORY_LABELS[key],
        count: themes.filter((t) => t.category === key).length,
      }))
      .filter((b) => b.count > 0),
    genre_facets: countMap(themes.map((t) => t.marketplace.genre)),
    profession_facets,
    surface_facets: countMap(themes.map((t) => t.palette.surface_mode)),
    layout_facets: countMap(themes.map((t) => t.visual.layout_mode)),
    component_facets: countMap(compKinds).sort((a, b) => b.count - a.count || a.label.localeCompare(b.label)),
  };
}

export function paginateThemes(
  themes: CmsThemeManifest[],
  page?: number,
  perPage?: number,
  defaultPaginate = false,
): { themes: CmsThemeManifest[]; pagination: ThemePaginationMeta } {
  const total_items = themes.length;
  const usePaging = page !== undefined || perPage !== undefined || defaultPaginate;
  const per_page = usePaging ? Math.min(64, Math.max(1, perPage ?? 12)) : Math.max(1, total_items);
  const total_pages = total_items === 0 ? 1 : Math.ceil(total_items / per_page);
  const resolvedPage = Math.min(total_pages, Math.max(1, page ?? 1));
  const start = (resolvedPage - 1) * per_page;
  const slice = themes.slice(start, start + per_page);
  return {
    themes: slice,
    pagination: {
      page: resolvedPage,
      per_page,
      total_items,
      total_pages,
      has_next: resolvedPage < total_pages,
      has_prev: resolvedPage > 1,
    },
  };
}

export function filterSortAndPaginateThemes(
  themes: CmsThemeManifest[],
  params: ThemeCatalogFilterParams,
  communityMap: Record<string, ThemeCommunitySummary> = {},
  favoriteIds?: Set<string>,
  defaultPaginate = false,
): { themes: CmsThemeManifest[]; pagination: ThemePaginationMeta } {
  const base = params.favorites_only
    ? themes.filter(
        (t) =>
          (favoriteIds ? favoriteIds.has(t.theme_id) : false) ||
          communityMap[t.theme_id]?.viewer_favorited === true,
      )
    : themes;
  const filtered = filterAndSortThemes(base, params, communityMap);
  return paginateThemes(filtered, params.page, params.per_page, defaultPaginate);
}

export function filterAndSortThemes(
  themes: CmsThemeManifest[],
  params: ThemeCatalogFilterParams,
  communityMap: Record<string, ThemeCommunitySummary> = {},
): CmsThemeManifest[] {
  const filtered = themes.filter((t) => {
    if (params.category && params.category !== "all" && t.category !== params.category) {
      return false;
    }
    if (params.surface && params.surface !== "all" && t.palette.surface_mode !== params.surface) {
      return false;
    }
    if (params.layout && params.layout !== "all" && t.visual.layout_mode !== params.layout) {
      return false;
    }
    if (params.font && params.font !== "all" && t.typography.font_preset !== params.font) {
      return false;
    }
    if (params.genre && params.genre !== "all") {
      const g = params.genre.trim().toLowerCase();
      if (!t.marketplace.genre.toLowerCase().includes(g) && !t.tags.includes(g)) return false;
    }
    if (params.profession && params.profession !== "all") {
      const p = params.profession.trim().toLowerCase();
      const hit =
        t.marketplace.professions.some((item) => item.toLowerCase().includes(p)) ||
        t.marketplace.industry_verticals.some((item) => item.toLowerCase().includes(p)) ||
        t.marketplace.use_cases.some((item) => item.toLowerCase().includes(p));
      if (!hit) return false;
    }
    if (params.collection && params.collection !== "all") {
      const c = params.collection.trim().toLowerCase();
      const def = COLLECTION_DEFS.find((d) => d.collection_id === c);
      if (!themeBelongsToCollection(t, c, def?.badge)) return false;
    }
    if (params.component && params.component !== "all") {
      const k = params.component.trim().toLowerCase();
      if (!t.components.some((comp) => comp.kind.toLowerCase() === k)) return false;
    }
    if (params.q?.trim()) {
      const needle = params.q.trim().toLowerCase();
      const tplText = t.templates.map((tpl) => `${tpl.slug} ${tpl.title}`).join(" ");
      const hay = [
        t.theme_id,
        t.name,
        t.tagline,
        t.description,
        THEME_CATEGORY_LABELS[t.category],
        t.tags.join(" "),
        t.style_traits.join(" "),
        t.marketplace.genre,
        t.marketplace.professions.join(" "),
        t.marketplace.industry_verticals.join(" "),
        tplText,
      ]
        .join(" ")
        .toLowerCase();
      if (!hay.includes(needle)) return false;
    }
    return true;
  });

  const sorted = [...filtered];
  switch (params.sort) {
    case "top_rated":
      sorted.sort((a, b) => {
        const ca = communityMap[a.theme_id];
        const cb = communityMap[b.theme_id];
        const diff = (cb?.avg_rating_milli ?? 0) - (ca?.avg_rating_milli ?? 0);
        if (diff !== 0) return diff;
        const rDiff = (cb?.review_count ?? 0) - (ca?.review_count ?? 0);
        if (rDiff !== 0) return rDiff;
        return b.marketplace.contrast_ratio_milli - a.marketplace.contrast_ratio_milli;
      });
      break;
    case "most_liked":
      sorted.sort((a, b) => {
        const ca = communityMap[a.theme_id];
        const cb = communityMap[b.theme_id];
        const netA = (ca?.likes ?? 0) - (ca?.dislikes ?? 0);
        const netB = (cb?.likes ?? 0) - (cb?.dislikes ?? 0);
        if (netB !== netA) return netB - netA;
        const fDiff = (cb?.favorites_count ?? 0) - (ca?.favorites_count ?? 0);
        if (fDiff !== 0) return fDiff;
        return b.marketplace.contrast_ratio_milli - a.marketplace.contrast_ratio_milli;
      });
      break;
    case "contrast_desc":
      sorted.sort((a, b) => b.marketplace.contrast_ratio_milli - a.marketplace.contrast_ratio_milli);
      break;
    case "templates_desc":
      sorted.sort(
        (a, b) =>
          b.templates.length - a.templates.length ||
          b.marketplace.contrast_ratio_milli - a.marketplace.contrast_ratio_milli,
      );
      break;
    case "name_asc":
      sorted.sort((a, b) => a.name.localeCompare(b.name));
      break;
    case "newest":
      sorted.sort(
        (a, b) =>
          b.version.localeCompare(a.version, undefined, { numeric: true }) ||
          a.name.localeCompare(b.name),
      );
      break;
    case "popular":
    case "featured":
    default:
      sorted.sort((a, b) => {
        const fa = a.marketplace.collection_badges.includes("staff_picks") ? 1 : 0;
        const fb = b.marketplace.collection_badges.includes("staff_picks") ? 1 : 0;
        if (fb !== fa) return fb - fa;
        return b.marketplace.contrast_ratio_milli - a.marketplace.contrast_ratio_milli;
      });
      break;
  }
  return sorted;
}

export function manifestToMicroThemeConfig(
  manifest: CmsThemeManifest,
  currentTheme?: MicroThemeConfig,
  overrides?: ThemeUserOverrides,
): MicroThemeConfig {
  const siteTitle = overrides?.site_title || currentTheme?.siteTitle || manifest.name;
  const subtitle = overrides?.subtitle || currentTheme?.subtitle || manifest.tagline;
  const surface = (overrides?.surface_mode as MicroSurface) || manifest.palette.surface_mode;
  const font = (overrides?.font_preset as MicroFont) || manifest.typography.font_preset;
  const radius = (overrides?.radius_preset as MicroRadius) || manifest.visual.radius_preset;
  const layout = (overrides?.layout_mode as MicroLayout) || manifest.visual.layout_mode;
  const density = (overrides?.density as MicroDensity) || manifest.visual.density;
  const accentKey = normalizeAccentKey(overrides?.accent_key || manifest.palette.accent_key);

  return {
    siteTitle,
    subtitle,
    accentClass: accentKey,
    surface,
    font,
    radius,
    layout,
    density,
    defaultLocale: overrides?.default_locale || currentTheme?.defaultLocale,
    enabledLocales: overrides?.enabled_locales || currentTheme?.enabledLocales,
    themeId: manifest.theme_id,
    themeVersion: manifest.version,
    headerStyle: overrides?.header_style || manifest.visual.header_style,
    footerStyle: overrides?.footer_style || manifest.visual.footer_style,
    heroStyle: manifest.visual.hero_style,
    shadowStyle: manifest.visual.shadow_style,
    headingFont: manifest.typography.heading_font,
    bodyFont: manifest.typography.body_font,
    maxWidthPx: manifest.visual.max_width_px,
    gridMinColPx: manifest.visual.grid_min_col_px,
    radiusCardPx: manifest.visual.radius_card_px,
    radiusHeroPx: manifest.visual.radius_hero_px,
    radiusButtonPx: manifest.visual.radius_button_px,
    mobileBpPx: manifest.visual.mobile_bp_px,
    tabletBpPx: manifest.visual.tablet_bp_px,
    customPalette: {
      bg: overrides?.bg || manifest.palette.bg,
      surface: overrides?.surface || manifest.palette.surface,
      surface2: manifest.palette.surface_2,
      border: manifest.palette.border,
      text: overrides?.text || manifest.palette.text,
      muted: overrides?.muted || manifest.palette.muted,
      accent: overrides?.accent_solid || manifest.palette.accent_solid,
      accentPrimary: overrides?.accent || manifest.palette.accent,
      accentSecondary: overrides?.accent_secondary || manifest.palette.accent_secondary,
      accentSoft: manifest.palette.surface_2,
      accentText: overrides?.accent_solid || manifest.palette.accent_solid,
      heroTitleStart: manifest.palette.hero_title_start,
      heroTitleEnd: manifest.palette.hero_title_end,
    },
  };
}

/**
 * Converts missing template pages from `manifest` into `CmsPageOverlay[]` WITHOUT overwriting
 * any slug that already exists in `existingPages`.
 */
export function templatePagesForManifest(
  manifest: CmsThemeManifest,
  existingPages: CmsPageOverlay[],
): CmsPageOverlay[] {
  const seen = new Set(existingPages.map((p) => p.slug));
  return manifest.templates
    .filter((t) => !seen.has(t.slug))
    .map((t) => ({
      slug: t.slug,
      title: t.title,
      badge: t.badge,
      summary: t.summary,
      body: [...t.body],
      sections: t.sections as CmsPageOverlay["sections"],
      nav_placement: t.nav_placement,
      nav_group: t.nav_group,
    }));
}

export function recommendBuiltinThemesLocal(
  pages: CmsPageOverlay[],
  similarToThemeId?: string,
  preferredCategory?: string,
  preferredProfession?: string,
  preferredGenre?: string,
): ThemeRecommendation[] {
  const textBlob = pages
    .map((p) => `${p.slug} ${p.title} ${p.summary} ${p.body.join(" ")}`.toLowerCase())
    .join(" ");
  const hasShop = /shop|price|pricing|store|cart|merch|product|skincare|watch/.test(textBlob);
  const hasDocs = /doc|api|guide|reference|protocol|architecture|cli|sdk/.test(textBlob);
  const hasPortfolio = /work|portfolio|case|studio|design|gallery|film|architecture/.test(textBlob);
  const hasHospitality = /menu|dining|reservation|bistro|clinic|wellness|yoga/.test(textBlob);
  const anchor = similarToThemeId
    ? BUILTIN_CMS_THEMES.find((t) => t.theme_id === similarToThemeId)
    : undefined;

  return BUILTIN_CMS_THEMES.map((t) => {
    let score = 380;
    const reasons: string[] = [];
    if (preferredCategory && preferredCategory !== "all" && t.category === preferredCategory) {
      score += 240;
      reasons.push(`Matches ${THEME_CATEGORY_LABELS[t.category]}`);
    }
    if (
      preferredProfession &&
      preferredProfession !== "all" &&
      t.marketplace.professions.some((p) =>
        p.toLowerCase().includes(preferredProfession.toLowerCase()),
      )
    ) {
      score += 260;
      reasons.push(`Tailored for ${preferredProfession}`);
    }
    if (
      preferredGenre &&
      preferredGenre !== "all" &&
      t.marketplace.genre.toLowerCase().includes(preferredGenre.toLowerCase())
    ) {
      score += 220;
      reasons.push(`Designed for ${t.marketplace.genre.replaceAll("_", " ")}`);
    }
    if (hasShop && (t.category === "independent_storefront" || t.category === "product_landing")) {
      score += 170;
      reasons.push("Suited to storefront & pricing blocks");
    }
    if (hasDocs && (t.visual.layout_mode === "docs" || t.visual.layout_mode === "garden")) {
      score += 170;
      reasons.push("Structured outline fits technical & curriculum pages");
    }
    if (hasPortfolio && (t.category === "personal_portfolio" || t.category === "creative_studio")) {
      score += 160;
      reasons.push("Showcase & gallery layout fits visual work");
    }
    if (
      hasHospitality &&
      (t.marketplace.genre === "restaurant_hospitality" || t.marketplace.genre === "wellness_clinic")
    ) {
      score += 180;
      reasons.push("Built for menus, schedules & booking flows");
    }
    let sim = 500;
    if (anchor) {
      const sameSurface = anchor.palette.surface_mode === t.palette.surface_mode ? 240 : 0;
      const sameFont = anchor.typography.font_preset === t.typography.font_preset ? 180 : 0;
      const sameCategory = anchor.category === t.category ? 120 : 0;
      sim = Math.min(980, 420 + sameSurface + sameFont + sameCategory);
      if (t.theme_id === anchor.theme_id) score = Math.round(score * 0.35);
      else if (sim >= 700) {
        reasons.push(`Visual similarity ${Math.round(sim / 10)}% to ${anchor.name}`);
      }
    }
    if (reasons.length === 0) {
      reasons.push(`${t.marketplace.professions[0] ?? t.visual.layout_mode} · ${THEME_CATEGORY_LABELS[t.category]}`);
    }
    return {
      theme_id: t.theme_id,
      name: t.name,
      category: t.category,
      score_milli: Math.min(999, score),
      content_affinity_milli: Math.min(999, score),
      similarity_milli: sim,
      empirical_bayes_rate_milli: 333,
      style_cluster:
        t.palette.surface_mode === "dark"
          ? "Noir & High-Contrast"
          : t.palette.surface_mode === "paper"
            ? "Warm Archival & Tactile"
            : "Crisp Light & Structured",
      reasons,
    };
  }).sort((a, b) => b.score_milli - a.score_milli);
}
