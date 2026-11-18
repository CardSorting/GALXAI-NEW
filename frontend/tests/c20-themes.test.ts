// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";
import { buildPreviewHtml, transpileTsxToJs } from "../src/lib/app-builder.ts";
import { GalxaiClient } from "../src/lib/galxai-client.ts";
import {
  BUILTIN_CMS_THEMES,
  THEME_CATEGORY_LABELS,
  buildLocalMarketplaceOverview,
  filterAndSortThemes,
  filterSortAndPaginateThemes,
  manifestToMicroThemeConfig,
  recommendBuiltinThemesLocal,
  templatePagesForManifest,
  themeBelongsToCollection,
} from "../src/lib/cms-theme-catalog.ts";
import { resetThemeCommunitySim } from "../src/lib/cms-theme-community-sim.ts";
import {
  renderThemeHeroSpecimenSvg,
  resolveArtworkArchetype,
} from "../src/lib/cms-theme-artwork.ts";
import { buildSimulatedThemePreviewHtml } from "../src/lib/cms-theme-preview-html.ts";
import {
  buildThemeCollectionsUrl,
  buildThemeDetailUrl,
  buildThemeDirectoryUrl,
  buildThemePreviewUrl,
  parseThemeRoute,
} from "../src/lib/routes.ts";
import {
  applyMicroThemePatch,
  buildMicroStylesCss,
  computeContrastRatioMilli,
  createDefaultSection,
  extractMicroPagesFromFiles,
  extractMicroThemeFromFiles,
  serializeMicroPagesFile,
} from "../src/lib/micro-cms-sync.ts";
import {
  applyThemeToBuilderAppLocally,
  buildBuilderAppFromTheme,
} from "../src/lib/workspace-theme-ops.ts";
import { DEFAULT_SETTINGS } from "../src/lib/workspace-storage.ts";
import type { AppFile, CmsPageOverlay } from "../src/types/galxai.ts";

test("Commission 20: builtin theme catalog covers 32 themes, 8 categories, 32 genres, and 10 marketplace collections", () => {
  assert.equal(BUILTIN_CMS_THEMES.length, 32);
  const categories = new Set(BUILTIN_CMS_THEMES.map((t) => t.category));
  assert.equal(categories.size, 8);
  for (const cat of Object.keys(THEME_CATEGORY_LABELS)) {
    assert.ok(categories.has(cat as keyof typeof THEME_CATEGORY_LABELS));
  }
  const genres = new Set(BUILTIN_CMS_THEMES.map((t) => t.marketplace.genre));
  assert.equal(genres.size, 32);
  const layouts = new Set(BUILTIN_CMS_THEMES.map((t) => t.visual.layout_mode));
  assert.ok(layouts.size >= 8);
  for (const theme of BUILTIN_CMS_THEMES) {
    assert.ok(theme.templates.length >= 2);
    assert.ok(theme.components.length >= 2);
    assert.ok(theme.marketplace.professions.length >= 3);
    assert.ok((theme.marketplace.featured_highlights?.length ?? 0) >= 3);
    assert.ok(Boolean(theme.marketplace.ideal_team_size));
    assert.ok(Boolean(theme.marketplace.release_notes));
    assert.ok(theme.marketplace.contrast_ratio_milli >= 4500);
    assert.equal(theme.schema_version, 1);
  }

  const overview = buildLocalMarketplaceOverview(BUILTIN_CMS_THEMES);
  assert.equal(overview.total_themes, 32);
  assert.equal(overview.collections.length, 10);
  for (const col of overview.collections) {
    assert.ok(col.theme_ids.length >= 1, `collection ${col.collection_id} should not be empty`);
  }
  assert.ok(overview.profession_facets.length >= 32);

  const scriptum = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "scriptum-resume")!;
  assert.ok(themeBelongsToCollection(scriptum, "minimalist_paper_craft"));
  assert.ok(themeBelongsToCollection(scriptum, "highest_wcag_contrast"));

  const paged = filterSortAndPaginateThemes(
    BUILTIN_CMS_THEMES,
    { page: 2, per_page: 10 },
    {},
    undefined,
    true,
  );
  assert.equal(paged.themes.length, 10);
  assert.equal(paged.pagination.total_items, 32);
  assert.equal(paged.pagination.total_pages, 4);
  assert.equal(paged.pagination.has_prev, true);
  assert.equal(paged.pagination.has_next, true);

  const bistro = filterAndSortThemes(BUILTIN_CMS_THEMES, { profession: "Fine Dining Restaurant" });
  assert.equal(bistro.length, 1);
  assert.equal(bistro[0].theme_id, "bistro-vermeil");

  const byContrast = filterAndSortThemes(BUILTIN_CMS_THEMES, { sort: "contrast_desc" });
  assert.ok(
    byContrast[0].marketplace.contrast_ratio_milli >=
      byContrast[byContrast.length - 1].marketplace.contrast_ratio_milli,
  );
});

test("Commission 20: theme serialization round-trips tokens and preserves 100% of user pages and core manifest", () => {
  const userPages: CmsPageOverlay[] = [
    {
      slug: "home",
      title: "My Independent Studio",
      badge: "Custom",
      summary: "User-owned headline that must survive theme switches",
      body: ["User body paragraph 1.", "User body paragraph 2."],
      sections: [
        createDefaultSection("testimonials"),
        createDefaultSection("timeline"),
        createDefaultSection("gallery"),
        createDefaultSection("pricing_tiers"),
        createDefaultSection("feature_split"),
      ],
      nav_placement: "header",
      nav_group: "Primary",
    },
    {
      slug: "research",
      title: "Field Notes",
      badge: "Essay",
      summary: "Original long-form research",
      body: ["Detailed field study."],
      sections: [],
    },
  ];

  const folio = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "atelier-folio")!;
  const monolith = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "kinetic-monolith")!;

  const microA = manifestToMicroThemeConfig(folio, {
    siteTitle: "My Independent Studio",
    subtitle: "User Subtitle",
    accentClass: "indigo",
    surface: "light",
    font: "sans",
    radius: "rounded",
  });
  const tsA = serializeMicroPagesFile(microA, userPages);
  const cssA = buildMicroStylesCss(microA);
  assert.ok(cssA.includes("--cms-font-heading"));
  assert.ok(cssA.includes(folio.palette.bg));

  const filesA: AppFile[] = [
    { path: "press.runtime.json", content: '{"locked":true}', language: "json", readOnly: true, layer: "press-core" },
    { path: "src/micro/pages.ts", content: tsA, language: "tsx", layer: "micro-overlay" },
    { path: "src/styles.css", content: cssA, language: "css", layer: "react-client" },
  ];

  const extractedMicroA = extractMicroThemeFromFiles(filesA);
  assert.equal(extractedMicroA.themeId, "atelier-folio");
  assert.equal(extractedMicroA.layout, "split_hero");
  assert.equal(extractedMicroA.siteTitle, "My Independent Studio");
  assert.equal(extractedMicroA.customPalette?.bg, folio.palette.bg);

  // Switch theme to kinetic-monolith without mutating userPages
  const microB = manifestToMicroThemeConfig(monolith, extractedMicroA);
  const tsB = serializeMicroPagesFile(microB, userPages);
  const filesB: AppFile[] = [
    filesA[0],
    { path: "src/micro/pages.ts", content: tsB, language: "tsx", layer: "micro-overlay" },
  ];
  const roundTripPages = extractMicroPagesFromFiles(filesB);
  assert.deepEqual(roundTripPages, userPages);
  assert.equal(extractMicroThemeFromFiles(filesB).themeId, "kinetic-monolith");
  assert.equal(extractMicroThemeFromFiles(filesB).layout, "studio_bento");

  // templatePagesForManifest only returns slugs not already owned by userPages (never overwrites "home")
  const extraFromFolio = templatePagesForManifest(folio, userPages);
  assert.ok(extraFromFolio.every((p) => p.slug !== "home"));
  assert.ok(extraFromFolio.some((p) => p.slug === "about"));
});

test("Commission 20: GalxaiClient theme browse, apply, override, rollback & local recommendation preserve content", async () => {
  const client = new GalxaiClient({
    ...DEFAULT_SETTINGS,
    tenantId: "ten_c20_fe",
    connectionMode: "simulation",
  });

  const allThemes = await client.themes.listThemes();
  assert.equal(allThemes.length, 32);

  const overview = await client.themes.getMarketplaceOverview();
  assert.equal(overview.total_themes, 32);
  assert.equal(overview.collections.length, 10);

  const paperThemes = await client.themes.listThemes({ surface: "paper" });
  assert.ok(paperThemes.length >= 2);
  assert.ok(paperThemes.every((t) => t.palette.surface_mode === "paper"));

  const created = await client.createCmsApp({
    app_id: "app_c20_sim",
    name: "C20 Sim Site",
    description: "Testing non-destructive theme switching",
    model: "gpt-4o",
    files: [
      { path: "press.runtime.json", content: '{"core":true}', language: "json", readOnly: true, layer: "press-core" },
      {
        path: "src/micro/pages.ts",
        content: serializeMicroPagesFile(
          {
            siteTitle: "C20 Sim Site",
            subtitle: "Original",
            accentClass: "indigo",
            surface: "dark",
            font: "sans",
            radius: "rounded",
          },
          [
            {
              slug: "home",
              title: "Original User Home",
              badge: "Live",
              summary: "Must never be overwritten",
              body: ["Exact user paragraph."],
              sections: [],
            },
          ],
        ),
        language: "tsx",
        layer: "micro-overlay",
      },
    ],
    pages: [
      {
        slug: "home",
        title: "Original User Home",
        badge: "Live",
        summary: "Must never be overwritten",
        body: ["Exact user paragraph."],
        sections: [],
      },
    ],
  });
  assert.equal(created.app_id, "app_c20_sim");

  const afterApply = await client.themes.applyAppTheme("app_c20_sim", {
    theme_id: "broadsheet-gazette",
    seed_missing_templates: true,
  });
  assert.equal(afterApply.theme_binding?.theme_id, "broadsheet-gazette");
  assert.equal(afterApply.pages[0].title, "Original User Home");
  assert.equal(afterApply.pages[0].body[0], "Exact user paragraph.");
  assert.equal(
    afterApply.files.find((f) => f.path === "press.runtime.json")?.content,
    '{"core":true}',
  );

  const afterOverride = await client.themes.patchAppThemeOverrides("app_c20_sim", {
    accent_solid: "#9f1239",
    site_title: "Gazette Custom Title",
  });
  assert.equal(afterOverride.theme_binding?.overrides.site_title, "Gazette Custom Title");

  const rolledBack = await client.themes.rollbackAppTheme("app_c20_sim");
  assert.equal(rolledBack.theme_binding?.theme_id, "broadsheet-gazette");
  assert.equal(rolledBack.pages[0].title, "Original User Home");

  const localRecs = recommendBuiltinThemesLocal([
    {
      slug: "shop",
      title: "Shop Catalog & Pricing",
      badge: "Store",
      summary: "Browse products and cart pricing",
      body: ["Direct storefront goods"],
      sections: [],
    },
  ]);
  assert.ok(localRecs[0].score_milli > 0);
});

test("Commission 20: marketplace community reactions, favorites, threaded reviews, preview HTML, and URL routes", async () => {
  resetThemeCommunitySim();
  const clientA = new GalxaiClient({
    ...DEFAULT_SETTINGS,
    connectionMode: "simulation",
    tenantId: "ten_alpha",
  });
  const clientB = new GalxaiClient({
    ...DEFAULT_SETTINGS,
    connectionMode: "simulation",
    tenantId: "ten_beta",
  });

  // Like / Dislike & Favorites
  const s1 = await clientA.themes.setThemeVote("scriptum-resume", "like");
  assert.equal(s1.likes, 1);
  assert.equal(s1.viewer_vote, "like");
  const s2 = await clientB.themes.setThemeVote("scriptum-resume", "dislike");
  assert.equal(s2.likes, 1);
  assert.equal(s2.dislikes, 1);
  await clientA.themes.setThemeFavorite("scriptum-resume", true);
  await clientA.themes.setThemeFavorite("kinto-ceramics", true);

  const favs = await clientA.themes.listFavoriteThemes();
  assert.deepEqual(favs.favorite_theme_ids, ["kinto-ceramics", "scriptum-resume"]);
  const filteredFavs = await clientA.themes.listThemesPaginated({
    favorites_only: true,
    sort: "top_rated",
  });
  assert.equal(filteredFavs.themes.length, 2);

  // Star reviews, threaded replies, helpful toggle & author-only delete
  const revA = await clientA.themes.addThemeReview("scriptum-resume", {
    rating: 5,
    headline: "Crisp archival type",
    body: "Worked out of the box for an executive board CV.",
  });
  await clientB.themes.addThemeReview("scriptum-resume", {
    rating: 3,
    body: "Nice grid, wanted darker amber borders.",
  });
  const replyB = await clientB.themes.addThemeReview("scriptum-resume", {
    body: "Does it support multilingual footer links?",
    parent_comment_id: revA.comment_id,
  });
  const helpfulOn = await clientB.themes.markCommentHelpful("scriptum-resume", revA.comment_id);
  assert.equal(helpfulOn.helpful_count, 1);
  const helpfulOff = await clientB.themes.markCommentHelpful("scriptum-resume", revA.comment_id);
  assert.equal(helpfulOff.helpful_count, 0);

  const detail = await clientA.themes.getThemeCommunity("scriptum-resume");
  assert.equal(detail.summary.avg_rating_milli, 4000);
  assert.equal(detail.summary.review_count, 2);
  assert.equal(detail.summary.comment_count, 3);
  assert.ok(detail.similar_theme_ids.length >= 3);

  await assert.rejects(() => clientB.themes.deleteThemeComment("scriptum-resume", revA.comment_id));
  await clientA.themes.deleteThemeComment("scriptum-resume", revA.comment_id);
  const afterDel = await clientA.themes.getThemeCommunity("scriptum-resume");
  assert.ok(!afterDel.reviews.some((r) => r.comment_id === revA.comment_id));
  assert.ok(!afterDel.reviews.some((r) => r.comment_id === replyB.comment_id));

  // Enriched multi-band starter page flow + distinct layout HTML architectures
  for (const theme of BUILTIN_CMS_THEMES) {
    assert.ok(
      theme.templates[0].sections.length >= 4,
      `${theme.theme_id} home page should include full multi-band section flow`,
    );
    for (const tpl of theme.templates) {
      assert.ok(
        tpl.sections.length >= 1,
        `${theme.theme_id}/${tpl.slug} should include starter sections`,
      );
    }
  }

  const kinto = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "kinto-ceramics")!;
  const html = buildSimulatedThemePreviewHtml(kinto, "catalog");
  assert.ok(html.includes("Kinto Ceramics"));
  assert.ok(html.includes("Tableware &amp; Objects"));
  assert.ok(html.includes("promo-bar"));
  assert.ok(html.includes("hero-split"));
  assert.ok(html.includes("cta-banner"));
  assert.ok(html.includes("page-flow-pager"));

  const scriptum = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "scriptum-resume")!;
  assert.ok(buildSimulatedThemePreviewHtml(scriptum).includes("hero-masthead"));

  const circuit = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "circuit-hardware")!;
  assert.ok(buildSimulatedThemePreviewHtml(circuit).includes("hero-spotlight"));

  const aegis = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "aegis-medical")!;
  assert.ok(buildSimulatedThemePreviewHtml(aegis).includes("docs-rail"));

  // URL Schema helpers round-trip
  const dirUrl = buildThemeDirectoryUrl({
    collection: "minimalist_paper_craft",
    favorites_only: true,
    sort: "top_rated",
    page: 2,
    per_page: 24,
  });
  const parsedDir = parseThemeRoute(dirUrl.split("?")[0], `?${dirUrl.split("?")[1]}`);
  assert.equal(parsedDir?.kind, "directory");
  if (parsedDir?.kind === "directory") {
    assert.equal(parsedDir.query.collection, "minimalist_paper_craft");
    assert.equal(parsedDir.query.favorites_only, true);
    assert.equal(parsedDir.query.page, 2);
    assert.equal(parsedDir.query.per_page, 24);
  }

  const colUrl = buildThemeCollectionsUrl("highest_wcag_contrast");
  assert.deepEqual(parseThemeRoute(colUrl), {
    kind: "collections",
    collectionId: "highest_wcag_contrast",
  });

  const detUrl = buildThemeDetailUrl("kinto-ceramics", "reviews");
  assert.deepEqual(parseThemeRoute(detUrl), {
    kind: "detail",
    themeId: "kinto-ceramics",
    tab: "reviews",
  });

  const prevUrl = buildThemePreviewUrl("kinto-ceramics", {
    page: "catalog",
    viewport: "mobile",
    mode: "site",
    appId: "app_1",
  });
  const [prevPath, prevSearch] = prevUrl.split("?");
  assert.deepEqual(parseThemeRoute(prevPath, `?${prevSearch}`), {
    kind: "preview",
    themeId: "kinto-ceramics",
    page: "catalog",
    viewport: "mobile",
    mode: "site",
    appId: "app_1",
    lang: undefined,
  });

  // Bespoke artwork archetypes + interactive preview controls (zero grey skeleton bars)
  const monolith = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "kinetic-monolith")!;
  assert.equal(resolveArtworkArchetype(monolith), "architecture");
  assert.equal(resolveArtworkArchetype(circuit), "hardware");
  assert.ok(renderThemeHeroSpecimenSvg(monolith).includes("<svg"));
  const monolithHtml = buildSimulatedThemePreviewHtml(monolith);
  assert.ok(!monolithHtml.includes("vf-bars"));
  assert.ok(monolithHtml.includes("spotlight-stage-art"));
  assert.ok(monolithHtml.includes("data-gal-filter=\"featured\""));
  assert.ok(monolithHtml.includes("preview-toast"));
  const pricingTheme = BUILTIN_CMS_THEMES.find((t) =>
    t.templates.some((tpl) =>
      tpl.sections.some((s) => (s as { type?: string })?.type === "pricing_tiers"),
    ),
  );
  assert.ok(pricingTheme, "catalog should include a theme with pricing_tiers");
  const pricingTpl = pricingTheme.templates.find((tpl) =>
    tpl.sections.some((s) => (s as { type?: string })?.type === "pricing_tiers"),
  )!;
  assert.ok(
    buildSimulatedThemePreviewHtml(pricingTheme, pricingTpl.slug).includes("data-bill-mode=\"annual\""),
  );
  const splitTheme = BUILTIN_CMS_THEMES.find(
    (t) =>
      t.visual.hero_style === "split_asymmetric" ||
      t.visual.layout_mode === "split_hero" ||
      t.visual.layout_mode === "storefront_grid",
  )!;
  assert.ok(buildSimulatedThemePreviewHtml(splitTheme).includes("data-spec-tab=\"visual\""));
});

test("Zenith UX end-to-end theme engine: patch isolation, WCAG math, cold-start creation & SVG SPA transpilation", () => {
  // 1. Contrast ratio calculation
  assert.equal(computeContrastRatioMilli("#000000", "#ffffff"), 21000);
  assert.ok(computeContrastRatioMilli("#777777", "#888888") < 4500);
  assert.ok(computeContrastRatioMilli("#0f172a", "#f8fafc") >= 4500);

  // 2. Patch isolation prevents customPalette/bodyFont/radiusCardPx shadowing
  const editorial = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "broadsheet-gazette")!;
  const initialConfig = manifestToMicroThemeConfig(editorial);
  assert.ok(initialConfig.customPalette, "Expected manifest customPalette");

  const afterSurface = applyMicroThemePatch(initialConfig, { surface: "dark" });
  assert.equal(afterSurface.surface, "dark");
  assert.equal(afterSurface.customPalette?.bg, "#09090b");

  const afterAccent = applyMicroThemePatch(afterSurface, { accentClass: "emerald" });
  assert.equal(afterAccent.accentClass, "emerald");
  assert.equal(afterAccent.customPalette?.accent, "#047857");

  const afterFontRadius = applyMicroThemePatch(afterAccent, { font: "mono", radius: "pill" });
  assert.equal(afterFontRadius.font, "mono");
  assert.equal(afterFontRadius.bodyFont, undefined);
  assert.equal(afterFontRadius.radius, "pill");
  assert.equal(afterFontRadius.radiusCardPx, undefined);

  const afterReset = applyMicroThemePatch(afterFontRadius, { surface: "paper" }, true);
  assert.equal(afterReset.themeId, undefined);
  assert.equal(afterReset.customPalette, undefined);

  // 3. Cold-start builder app creation + non-destructive local apply + transpiled SVG SPA
  const kinetic = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "kinetic-monolith")!;
  const { app: coldApp } = buildBuilderAppFromTheme(kinetic);
  assert.equal(coldApp.versions.length, 1);
  assert.ok(coldApp.versions[0].run_id.length > 0);
  assert.ok(coldApp.files.some((f) => f.path === "press.runtime.json" && f.readOnly));
  const pagesFile = coldApp.files.find((f) => f.path === "src/micro/pages.ts");
  assert.ok(pagesFile);
  assert.equal(extractMicroThemeFromFiles(coldApp.files).themeId, "kinetic-monolith");

  // Mutate a user page before applying another theme to ensure user copy survives
  const userEditedPages = extractMicroPagesFromFiles(coldApp.files).map((p, idx) =>
    idx === 0 ? { ...p, title: "Founder Preserved Title" } : p,
  );
  const editedApp = {
    ...coldApp,
    files: coldApp.files.map((f) =>
      f.path === "src/micro/pages.ts"
        ? { ...f, content: serializeMicroPagesFile(extractMicroThemeFromFiles(coldApp.files), userEditedPages) }
        : f,
    ),
  };

  const bistro = BUILTIN_CMS_THEMES.find((t) => t.theme_id === "bistro-vermeil")!;
  const { updatedApp, nextPages } = applyThemeToBuilderAppLocally(editedApp, bistro, {
    seedMissingTemplates: false,
  });
  assert.equal(updatedApp.versions.length, 2);
  assert.equal(updatedApp.activeVersion, 2);
  assert.ok(updatedApp.versions[1].run_id.length > 0);
  assert.equal(nextPages[0].title, "Founder Preserved Title");
  assert.equal(extractMicroThemeFromFiles(updatedApp.files).themeId, "bistro-vermeil");
  assert.ok(
    updatedApp.files.find((f) => f.path === "src/styles.css")?.content.includes(".cms-hero-spotlight"),
  );

  // Generated src/App.tsx transpiles cleanly and preview harness includes SVG createElementNS
  const appTsx = updatedApp.files.find((f) => f.path === "src/App.tsx")!;
  const transpiled = transpileTsxToJs(appTsx.content);
  assert.doesNotThrow(() => new vm.Script(transpiled));
  assert.ok(transpiled.includes("cms-hero-specimen"));

  const previewHtml = buildPreviewHtml(updatedApp.files, updatedApp.id, false);
  assert.ok(previewHtml.includes('createElementNS("http://www.w3.org/2000/svg"'));
  assert.ok(previewHtml.includes("cms-price-featured"));
});
