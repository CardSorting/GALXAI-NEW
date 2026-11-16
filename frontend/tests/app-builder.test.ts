// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";
import {
  buildPreviewHtml,
  deriveAppName,
  extractMicroPagesFromFiles,
  generateAppFromPrompt,
  transpileTsxToJs,
} from "../src/lib/app-builder.ts";
import {
  describePageNavLocation,
  resolveSiteNavigation,
} from "../src/lib/cms-nav.ts";
import {
  buildBrandCmsApp,
  buildDocsCmsApp,
  buildEditorialCmsApp,
  buildKnowledgeCmsApp,
} from "../src/lib/cms-templates.ts";
import {
  cmsRecordToBuilderApp,
  mergeRemoteCmsApps,
} from "../src/lib/cms-hydration.ts";
import {
  createBlueprintPage,
  DESIGN_PRESETS,
  ensureStandardSitePages,
  extractMicroThemeFromFiles,
  findMissingStandardBlueprints,
  normalizeAccentKey,
  serializeMicroPagesFile,
} from "../src/lib/micro-cms-sync.ts";

test("deriveAppName strips common prompt prefixes and capitalizes", () => {
  assert.equal(deriveAppName("Publish an editorial journal CMS"), "Editorial journal CMS");
  assert.equal(deriveAppName("create me a docs portal"), "Docs portal");
  assert.equal(deriveAppName("   "), "Untitled CMS App");
});

test("generateAppFromPrompt creates HEAV3NS-PRESS CMS bundle with locked core and React+TS client", () => {
  const initial = generateAppFromPrompt("Publish an editorial journal CMS", "build");
  assert.ok(initial.files.length >= 4);

  const coreFile = initial.files.find((f) => f.path === "press.runtime.json");
  assert.ok(coreFile, "Expected press.runtime.json");
  assert.equal(coreFile.readOnly, true);
  assert.equal(coreFile.layer, "press-core");
  const coreJson = JSON.parse(coreFile.content);
  assert.equal(coreJson.runtime, "HEAV3NS-PRESS");
  assert.equal(coreJson.customizationEngine, "HEAV3NS-MICRO");
  assert.equal(coreJson.coreImmutable, true);

  const pagesFile = initial.files.find((f) => f.path === "src/micro/pages.ts");
  assert.ok(pagesFile?.content.includes("export interface CmsPage"));

  const appFile = initial.files.find((f) => f.path === "src/App.tsx");
  assert.ok(appFile?.content.includes("useState<string>"));
  assert.ok(appFile?.content.includes("React.ReactElement"));

  // Mutate via HEAV3NS-MICRO: dark mode + page update must NOT touch press.runtime.json
  const mutated = generateAppFromPrompt("Add dark mode", "build", initial.files);
  const css = mutated.files.find((f) => f.path === "src/styles.css");
  assert.ok(css?.content.includes("#09090b"));
  assert.equal(mutated.fileActions[0]?.action, "updated");

  const coreAfter = mutated.files.find((f) => f.path === "press.runtime.json");
  assert.equal(coreAfter?.content, coreFile.content);

  const pageUpdate = generateAppFromPrompt("Add a Release Notes page", "build", mutated.files);
  const pagesAfter = pageUpdate.files.find((f) => f.path === "src/micro/pages.ts");
  assert.ok(pagesAfter?.content.includes("Release Notes"));
  assert.equal(
    pageUpdate.files.find((f) => f.path === "press.runtime.json")?.content,
    coreFile.content,
  );
});

test("transpileTsxToJs strips TS types and transforms JSX to __h calls", () => {
  const js = transpileTsxToJs(`
    import React, { useState } from "react";
    export interface Item { title: string; }
    export function App(): React.ReactElement {
      const [count, setCount] = useState<number>(0);
      return <div className="box"><span>{count}</span></div>;
    }
  `);
  assert.ok(!js.includes("import React"));
  assert.ok(!js.includes("interface Item"));
  assert.ok(!js.includes("useState<number>"));
  assert.ok(js.includes('__h("div", { "className": "box" }, __h("span", null, count))'));
});

test("buildPreviewHtml injects postMessage console bridge with previewId", () => {
  const bundle = generateAppFromPrompt("Build a developer docs CMS", "build");
  const html = buildPreviewHtml(bundle.files, "app_test_123");
  assert.ok(html.includes('source: "galxai-preview"'));
  assert.ok(html.includes('"app_test_123"'));
  assert.ok(html.includes("<!doctype html>"));
  assert.ok(html.includes("__ReactRuntime") || html.includes("function __mountNode"));
});

test("buildPreviewHtml escapes closing script tags in user code", () => {
  const html = buildPreviewHtml(
    [
      { path: "index.html", language: "html", content: '<div id="root"></div>' },
      { path: "src/styles.css", language: "css", content: "" },
      {
        path: "src/App.tsx",
        language: "tsx",
        content: 'const x = "</script><script>alert(1)</script>";',
      },
    ],
    "app_xss",
  );
  const scriptCloseCount = (html.match(/<\/script>/gi) ?? []).length;
  assert.equal(scriptCloseCount, 1);
  assert.ok(html.includes("<\\/script>"));
});

test("buildPreviewHtml injects visual edit inspector when visualEditMode is enabled", () => {
  const bundle = generateAppFromPrompt("Publish an editorial journal CMS", "build");
  const html = buildPreviewHtml(bundle.files, "app_visual_1", true);
  assert.ok(html.includes('type: "element-selected"'));
});

test("generateAppFromPrompt applies targeted visual edit to selected element", () => {
  const initial = generateAppFromPrompt("Publish an editorial journal CMS", "build");
  const mutated = generateAppFromPrompt("Make this button pill shaped", "build", initial.files, {
    tag: "button",
    text: "HEAV3NS-PRESS",
    classes: "accent-btn",
    selector: "button.accent-btn",
  });
  const css = mutated.files.find((f) => f.path === "src/styles.css");
  assert.ok(css?.content.includes("button.accent-btn"));
  assert.ok(css?.content.includes("border-radius: 9999px"));
});

test("generateAppFromPrompt applies Project Knowledge and attachment context", () => {
  const initial = generateAppFromPrompt("Publish an editorial journal CMS", "build", undefined, null, {
    knowledge: "Always use dark mode surfaces",
    attachments: [
      {
        id: "att_1",
        name: "tokens.json",
        kind: "file",
        sizeLabel: "2 KB",
        textPreview: '{"accent":"#059669"}',
      },
    ],
  });
  assert.ok(initial.summary.includes("Project Knowledge"));
  assert.ok(initial.summary.includes("tokens.json"));

  const iterated = generateAppFromPrompt("Refine layout", "build", initial.files, null, {
    knowledge: "Always use dark mode surfaces",
  });
  const css = iterated.files.find((f) => f.path === "src/styles.css");
  assert.ok(css?.content.includes("#09090b"));

  const extractedPages = extractMicroPagesFromFiles(initial.files);
  assert.ok(extractedPages.length >= 2);
  assert.equal(extractedPages[0]?.slug, "sovereign-publishing");
});

test("generateAppFromPrompt adds valid JSON CMS pages and updates Framer-style theme tokens", () => {
  const initial = generateAppFromPrompt("Publish an editorial journal CMS", "build");
  const coreBefore = initial.files.find((f) => f.path === "press.runtime.json")?.content;

  const withNewPage = generateAppFromPrompt("Add a Pricing page", "build", initial.files);
  const pagesAfterAdd = extractMicroPagesFromFiles(withNewPage.files);
  assert.equal(pagesAfterAdd.length, extractMicroPagesFromFiles(initial.files).length + 1);
  assert.equal(pagesAfterAdd[0]?.title, "Add a Pricing page");
  assert.equal(
    withNewPage.files.find((f) => f.path === "press.runtime.json")?.content,
    coreBefore,
  );

  const withTheme = generateAppFromPrompt(
    "Switch to warm paper surface and editorial serif font",
    "build",
    withNewPage.files,
  );
  const theme = extractMicroThemeFromFiles(withTheme.files);
  assert.equal(theme.surface, "paper");
  assert.equal(theme.font, "serif");
  assert.equal(extractMicroPagesFromFiles(withTheme.files).length, pagesAfterAdd.length);

  // Add a structured FAQ section via agentic prompt
  const withFaq = generateAppFromPrompt("Add a FAQ section", "build", withTheme.files);
  const pagesWithFaq = extractMicroPagesFromFiles(withFaq.files);
  assert.ok(pagesWithFaq[0]?.sections?.some((s) => s.type === "faq"));
});

test("micro-cms-sync balanced JSON extractor handles ]; and }; inside page copy", () => {
  const bp = createBlueprintPage("pricing", []);
  bp.summary = "Handles tricky tokens like ]; and }; inside copy safely.";
  const theme = {
    siteTitle: "Tricky }; Site",
    subtitle: "Subtitle with ]; and };",
    accentClass: "violet",
    surface: "dark" as const,
    font: "mono" as const,
    radius: "pill" as const,
  };
  const files = [
    {
      path: "src/micro/pages.ts",
      language: "tsx" as const,
      content: serializeMicroPagesFile(theme, [bp]),
    },
  ];
  const parsedPages = extractMicroPagesFromFiles(files);
  const parsedTheme = extractMicroThemeFromFiles(files);
  assert.equal(parsedPages.length, 1);
  assert.equal(parsedPages[0]?.summary, bp.summary);
  assert.equal(parsedPages[0]?.sections?.length, 2);
  assert.equal(parsedTheme.siteTitle, "Tricky }; Site");
  assert.equal(parsedTheme.subtitle, "Subtitle with ]; and };");
});

test("transpileTsxToJs produces valid JS for all generated TS/TSX files including multi-line union types", () => {
  const bundle = generateAppFromPrompt("Publish an editorial journal CMS", "build");
  for (const file of bundle.files) {
    if (file.path.endsWith(".ts") || file.path.endsWith(".tsx")) {
      const js = transpileTsxToJs(file.content);
      assert.doesNotThrow(() => new vm.Script(js), file.path);
    }
  }
});

test("buildPreviewHtml falls back to root styles.css when src/styles.css is absent", () => {
  const html = buildPreviewHtml([
    { path: "index.html", language: "html", content: "<h1>Root CSS Test</h1>" },
    { path: "styles.css", language: "css", content: "h1 { color: rgb(16, 185, 129); }" },
  ]);
  assert.ok(html.includes("rgb(16, 185, 129)"), "Root styles.css should be injected into preview HTML");
});

test("serializeMicroPagesFile and extractMicroThemeFromFiles round-trip theme tokens and section blocks", () => {
  const page = createBlueprintPage("pricing", []);
  const theme = {
    siteTitle: "Zenith Press",
    subtitle: "World-class CMS ergonomics",
    accentClass: "emerald",
    surface: "paper" as const,
    font: "serif" as const,
    radius: "pill" as const,
  };
  const serialized = serializeMicroPagesFile(theme, [page]);
  const files = [{ path: "src/micro/pages.ts", language: "tsx" as const, content: serialized }];
  const parsedTheme = extractMicroThemeFromFiles(files);
  const parsedPages = extractMicroPagesFromFiles(files);
  assert.deepEqual(parsedTheme, theme);
  assert.equal(parsedPages.length, 1);
  assert.equal(parsedPages[0].slug, "pricing");
  assert.ok((parsedPages[0].sections?.length ?? 0) > 0);
});

test("buildPreviewHtml includes MICRO_THEME runtime fallback when src/App.tsx is absent", () => {
  const page = createBlueprintPage("pricing", []);
  const serialized = serializeMicroPagesFile(
    {
      siteTitle: "API Hydrated Site",
      subtitle: "Live overlay",
      accentClass: "emerald",
      surface: "paper",
      font: "serif",
      radius: "pill",
    },
    [page],
  );
  const html = buildPreviewHtml([
    { path: "index.html", language: "html", content: "<h1>Static Fallback</h1>" },
    { path: "src/micro/pages.ts", language: "tsx", content: serialized },
  ]);
  assert.ok(html.includes("API Hydrated Site"));
  assert.ok(html.includes("typeof MICRO_THEME"));
});

test("starter CMS templates pair valid accent tokens with authentic layout strategies", () => {
  const editorial = extractMicroThemeFromFiles(buildEditorialCmsApp("Journal").files);
  assert.equal(editorial.accentClass, "indigo");
  assert.equal(editorial.surface, "paper");
  assert.equal(editorial.font, "serif");
  assert.equal(editorial.layout, "editorial");
  assert.equal(editorial.density, "airy");

  const docs = extractMicroThemeFromFiles(buildDocsCmsApp("SDK Docs").files);
  assert.equal(docs.accentClass, "emerald");
  assert.equal(docs.layout, "docs");
  assert.equal(docs.density, "compact");

  const brand = extractMicroThemeFromFiles(buildBrandCmsApp("Product Launch").files);
  assert.equal(brand.accentClass, "violet");
  assert.equal(brand.surface, "dark");
  assert.equal(brand.radius, "pill");
  assert.equal(brand.layout, "showcase");

  const garden = extractMicroThemeFromFiles(buildKnowledgeCmsApp("Research Notes").files);
  assert.equal(garden.accentClass, "amber");
  assert.equal(garden.layout, "garden");

  assert.equal(normalizeAccentKey("bg-indigo-600"), "indigo");
  assert.ok(DESIGN_PRESETS.length >= 5);
});

test("buildPreviewHtml unwraps full HTML index.html and renders headless CMS section items", () => {
  const page = createBlueprintPage("pricing", []);
  const serialized = serializeMicroPagesFile(
    {
      siteTitle: "Headless Aura",
      subtitle: "Server-first preview",
      accentClass: "emerald",
      surface: "dark",
      font: "mono",
      radius: "sharp",
      layout: "docs",
      density: "compact",
    },
    [page],
  );
  const html = buildPreviewHtml([
    {
      path: "index.html",
      language: "html",
      content: "<!doctype html><html><head><title>x</title></head><body><main><h1>Headless</h1></main></body></html>",
    },
    { path: "src/micro/pages.ts", language: "tsx", content: serialized },
  ]);
  assert.equal((html.match(/<!doctype html>/gi) ?? []).length, 1);
  assert.ok(html.includes("Starter Tier"), "Should render cards items in headless fallback");
  assert.ok(html.includes("Do visual edits touch HEAV3NS-PRESS core?"), "Should render faq items in headless fallback");
});

test("mergeRemoteCmsApps updates stale local apps when backend updated_at advances without losing chat messages", () => {
  const remoteBase = {
    app_id: "cms_sync_1",
    tenant_id: "tenant_A",
    name: "Synced Site v1",
    description: "Initial",
    model: "gpt-4o",
    pool_id: null,
    files: [{ path: "index.html", language: "html" as const, content: "<h1>v1</h1>" }],
    pages: [{ slug: "home", title: "Home", badge: "v1", summary: "s1", body: ["b1"] }],
    micro_revision: 1,
    published: null,
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  };
  const localApp = {
    ...cmsRecordToBuilderApp(remoteBase),
    messages: [
      {
        id: "m1",
        role: "user" as const,
        mode: "build" as const,
        content: "Keep my chat history",
        created_at: "2026-11-15T00:01:00Z",
      },
    ],
  };
  const newerRemote = {
    ...remoteBase,
    name: "Synced Site v2",
    updated_at: "2026-11-15T01:00:00Z",
    pages: [{ slug: "home", title: "Updated Home", badge: "v2", summary: "s2", body: ["b2"] }],
  };
  const merged = mergeRemoteCmsApps([localApp], [newerRemote]);
  assert.equal(merged.length, 1);
  assert.equal(merged[0].name, "Synced Site v2");
  assert.equal(merged[0].messages.length, 1);
  assert.equal(merged[0].messages[0].content, "Keep my chat history");
});

test("buildPreviewHtml embeds self-contained offline utility CSS with zero Tailwind CDN script dependency", () => {
  const bundle = buildBrandCmsApp("Offline resilient preview check");
  const html = buildPreviewHtml(bundle.files, "app_offline_css");
  assert.equal(
    html.includes("cdn.tailwindcss.com"),
    false,
    "Preview HTML must not require external Tailwind CDN script",
  );
  assert.ok(html.includes("@layer base"), "Includes offline Preflight reset layer");
  assert.ok(html.includes("@layer utilities"), "Includes offline utility classes layer");
  assert.ok(html.includes(".sm\\:grid-cols-3"), "Includes responsive sm:grid-cols-3 rule");
  assert.ok(html.includes(".lg\\:grid-cols-3"), "Includes responsive lg:grid-cols-3 rule");
  assert.ok(html.includes(".text-\\[11px\\]"), "Includes escaped arbitrary font-size rule");
  assert.ok(html.includes(".p-3\\.5"), "Includes escaped decimal padding rule");
  assert.ok(html.includes("--cms-bg:"), "Retains HEAV3NS-MICRO theme CSS variables");
});

test("resolveSiteNavigation scales cleanly past 5 pages and respects header/footer/hidden placement", () => {
  const sample = (slug: string, placement?: "auto" | "header" | "footer" | "hidden", group?: string) => ({
    slug,
    title: slug.toUpperCase(),
    badge: "v1",
    summary: slug,
    body: [slug],
    ...(placement ? { nav_placement: placement } : {}),
    ...(group ? { nav_group: group } : {}),
  });

  const smallPlan = resolveSiteNavigation([sample("home"), sample("docs"), sample("pricing")]);
  assert.equal(smallPlan.primaryPages.length, 3);
  assert.equal(smallPlan.overflowPages.length, 0);

  const largePages = [
    sample("home", "auto", "Product"),
    sample("features", "auto", "Product"),
    sample("pricing", "header", "Product"),
    sample("docs", "auto", "Resources"),
    sample("changelog", "auto", "Resources"),
    sample("security", "auto", "Resources"),
    sample("careers", "footer", "Company"),
    sample("draft-internal", "hidden"),
  ];
  const largePlan = resolveSiteNavigation(largePages);
  assert.equal(largePlan.primaryPages.length, 4);
  assert.equal(largePlan.primaryPages[0]?.slug, "pricing");
  assert.equal(largePlan.overflowPages.length, 2);
  assert.equal(largePlan.routablePages.some((p) => p.slug === "draft-internal"), false);
  assert.ok(largePlan.footerColumns.some((c) => c.label === "Company"));
  assert.equal(
    describePageNavLocation(largePages[7], largePlan),
    "Unlisted (direct #/slug route only)",
  );
  assert.equal(
    describePageNavLocation(largePages[6], largePlan),
    "Footer directory & mobile menu",
  );
});

test("buildPreviewHtml headless fallback renders header More dropdown and structured multi-column footer for growing sites", () => {
  const pages = Array.from({ length: 7 }, (_, i) => ({
    slug: `page-${i + 1}`,
    title: `Page ${i + 1}`,
    badge: "v1",
    summary: "Summary",
    body: ["Content"],
    nav_placement: i === 6 ? ("footer" as const) : ("auto" as const),
    nav_group: i < 3 ? "Core" : "More",
  }));
  const serialized = serializeMicroPagesFile(
    {
      siteTitle: "Large Fallback",
      subtitle: "Testing headless scaling",
      accentClass: "indigo",
      surface: "light",
      font: "sans",
      radius: "rounded",
    },
    pages,
  );
  const html = buildPreviewHtml([
    { path: "index.html", language: "html", content: '<div id="root"></div>' },
    { path: "src/micro/pages.ts", language: "tsx", content: serialized },
  ]);
  assert.ok(html.includes("More ("), "Headless fallback should include More overflow summary");
  assert.ok(html.includes("<footer"), "Headless fallback should render multi-column footer");
  assert.ok(html.includes("useEffect("), "Preview runtime includes useEffect for hash routing");
  assert.ok(
    transpileTsxToJs("export const x = <span>Discovery &amp; Feeds &ldquo;Live&rdquo;</span>;").includes(
      'Discovery & Feeds “Live”',
    ),
    "JSX entity decoder translates &amp; and smart quotes into clean text nodes",
  );
});

test("every CMS template includes About, Privacy Policy, Cookie Policy, and Terms cleanly without header bloat", () => {
  const bundles = [
    buildEditorialCmsApp("Journal"),
    buildDocsCmsApp("API Docs"),
    buildBrandCmsApp("Product Site"),
    buildKnowledgeCmsApp("Research Vault"),
    generateAppFromPrompt("Create a SaaS CMS", "build"),
  ];
  for (const bundle of bundles) {
    const pages = extractMicroPagesFromFiles(bundle.files);
    assert.deepEqual(
      findMissingStandardBlueprints(pages),
      [],
      `${bundle.appName} must include all standard About/Privacy/Cookies/Terms pages`,
    );
    const navPlan = resolveSiteNavigation(pages);
    assert.ok(
      navPlan.primaryPages.length <= 5,
      `${bundle.appName} header stays uncluttered (<= 5 links), got ${navPlan.primaryPages.length}`,
    );
    const privacy = pages.find((p) => p.slug === "privacy");
    const cookies = pages.find((p) => p.slug === "cookies");
    const terms = pages.find((p) => p.slug === "terms");
    assert.equal(privacy?.nav_placement, "footer");
    assert.equal(cookies?.nav_placement, "footer");
    assert.equal(terms?.nav_placement, "footer");
    assert.equal(privacy?.nav_group, "Legal");
  }

  // Idempotency when custom slug prefixes like privacy-policy already exist
  const customPages = [
    createBlueprintPage("blank", []),
    { slug: "about-team", title: "Team", badge: "Co", summary: "s", body: ["b"] },
    { slug: "privacy-policy", title: "Privacy", badge: "L", summary: "s", body: ["b"] },
    { slug: "cookie-notice", title: "Cookies", badge: "L", summary: "s", body: ["b"] },
    { slug: "terms-of-use", title: "Terms", badge: "L", summary: "s", body: ["b"] },
  ];
  assert.deepEqual(findMissingStandardBlueprints(customPages), []);
  assert.equal(ensureStandardSitePages(customPages).length, customPages.length);

  // Preview HTML embeds SEO meta + OpenGraph tags cleanly
  const previewHtml = buildPreviewHtml(bundles[0].files, "app_seo_check");
  assert.ok(previewHtml.includes('<meta name="description"'));
  assert.ok(previewHtml.includes('<meta property="og:title"'));
  assert.ok(previewHtml.includes('<meta property="og:description"'));
  assert.ok(previewHtml.includes('<meta name="twitter:card" content="summary"'));
});

test("Link in Bio template and dynamic chat updates for accounts and handle", () => {
  const bioBundle = generateAppFromPrompt(
    "Create a link in bio page with instagram @aurora and github aurora-ai",
    "build",
  );
  let pages = extractMicroPagesFromFiles(bioBundle.files);
  const bioPage = pages.find((p) => p.slug === "bio");
  assert.ok(bioPage, "bio page should be created");
  const linkSec = bioPage?.sections?.find((s) => s.type === "links");
  assert.ok(linkSec && linkSec.type === "links");
  assert.equal(linkSec.items.length, 2);
  assert.equal(linkSec.items[0].href, "https://instagram.com/aurora");
  assert.equal(linkSec.items[1].href, "https://github.com/aurora-ai");

  // Dynamically add YouTube, remove GitHub, and update handle via builder chat
  const added = generateAppFromPrompt(
    "add youtube @aurora_tv and set bio handle @aurora_studio",
    "build",
    bioBundle.files,
  );
  pages = extractMicroPagesFromFiles(added.files);
  const updatedSec = pages
    .find((p) => p.slug === "bio")
    ?.sections?.find((s) => s.type === "links");
  assert.ok(updatedSec && updatedSec.type === "links");
  assert.equal(updatedSec.handle, "@aurora_studio");
  assert.ok(
    updatedSec.items.some((i) => i.href === "https://youtube.com/@aurora_tv"),
    "youtube link should be added via chat",
  );

  const removed = generateAppFromPrompt(
    "remove github from bio",
    "build",
    added.files,
  );
  const afterRemove = extractMicroPagesFromFiles(removed.files)
    .find((p) => p.slug === "bio")
    ?.sections?.find((s) => s.type === "links");
  assert.ok(afterRemove && afterRemove.type === "links");
  assert.ok(
    !afterRemove.items.some((i) => i.platform === "github"),
    "github link should be removed via chat",
  );
});

import { encodeQrMatrix, renderQrSvgDataUri } from "../src/lib/qr-svg.ts";
import { CMS_LOCALES, normalizeCmsLocale, resolveLocalizedPageCopy } from "../src/lib/cms-i18n.ts";

test("Zero-dependency QR SVG encoder generates valid scannable matrices for external links", () => {
  const mat = encodeQrMatrix("https://instagram.com/aurora");
  assert.ok(mat);
  assert.equal(mat.size, 29);
  assert.equal(mat.modules[0], true);
  assert.equal(mat.modules[3 * mat.size + 3], true);

  const uri = renderQrSvgDataUri("https://github.com/aurora-ai", 220);
  assert.ok(uri.startsWith("data:image/svg+xml;charset=utf-8,"));

  // Version 11 ECC-M handles >213-byte tracked URLs
  const longMat = encodeQrMatrix(`https://example.com/${"a".repeat(220)}`);
  assert.ok(longMat);
  assert.equal(longMat.size, 61);
});

test("Contact page renders Facebook Messenger UI even when sections array is empty", () => {
  const base = generateAppFromPrompt("Create a docs site", "build");
  const appTsx = base.files.find((f) => f.path === "src/App.tsx");
  assert.ok(appTsx);
  assert.ok(
    appTsx.content.includes('activePage.slug === "contact"'),
    "Contact Messenger widget must render unconditionally outside sections.map()",
  );
  assert.ok(
    appTsx.content.includes('["General", "Pricing", "Sales", "Support"]') &&
      appTsx.content.includes("Send thumbs up"),
    "Contact Messenger includes topic pills and quick thumbs-up action",
  );
  assert.ok(!appTsx.content.includes("sec === (activePage.sections || [])[0]"));
});

test("Multilingual CMS supports all 19 locales including RTL Arabic, theme persistence, and chat prompts", () => {
  assert.equal(CMS_LOCALES.length, 19);
  const expectedCodes = [
    "en", "zh-CN", "ja-JP", "vi", "id", "ko-KR", "es-419", "pt-BR", "ru", "uk",
    "fr", "de", "zh-TW", "hi", "tr", "it", "pl", "ar", "ca",
  ];
  for (const code of expectedCodes) {
    assert.ok(CMS_LOCALES.some((l) => l.code === code), `Missing locale ${code}`);
  }
  assert.equal(CMS_LOCALES.find((l) => l.code === "ar")?.rtl, true);
  assert.equal(normalizeCmsLocale("zh_hans"), "zh-CN");
  assert.equal(normalizeCmsLocale("zh-Hant"), "zh-TW");
  assert.equal(normalizeCmsLocale("es-MX"), "es-419");

  const base = generateAppFromPrompt("Create a global showcase site", "build");
  const multi = generateAppFromPrompt("Enable all 19 languages", "build", base.files);
  const theme = extractMicroThemeFromFiles(multi.files);
  assert.equal(theme.enabledLocales?.length, 19);

  const subset = generateAppFromPrompt(
    "Add Japanese, Arabic, and French language support",
    "build",
    base.files,
  );
  const subsetTheme = extractMicroThemeFromFiles(subset.files);
  assert.ok(subsetTheme.enabledLocales?.includes("ja-JP"));
  assert.ok(subsetTheme.enabledLocales?.includes("ar"));
  assert.ok(subsetTheme.enabledLocales?.includes("fr"));

  const localized = resolveLocalizedPageCopy(
    {
      slug: "home",
      title: "Home",
      badge: "v1",
      summary: "Welcome",
      body: ["Hello"],
      translations: {
        "zh-CN": { title: "首页", badge: "新版", summary: "欢迎", body: ["你好世界"] },
      },
    },
    "zh-CN",
  );
  assert.equal(localized.title, "首页");
  assert.deepEqual(localized.body, ["你好世界"]);

  const appTsx = multi.files.find((f) => f.path === "src/App.tsx");
  assert.ok(appTsx && appTsx.content.includes("SITE_LOCALES"));
  const jsOut = transpileTsxToJs(appTsx.content);
  assert.ok(jsOut.includes("SITE_LOCALES"));

  const rtlPreview = buildPreviewHtml(multi.files, "app_rtl_preview", false, "ar");
  assert.ok(rtlPreview.includes('<html lang="ar" dir="rtl" data-galxai-preview-locale="ar">'));
  assert.ok(rtlPreview.includes('window.__GALXAI_PREVIEW_LOCALE__ = "ar"'));
  assert.ok(jsOut.includes("SPA_UI_LABELS"));
});

test("Every generated CMS bundle embeds separated Customer Auth & Staff Admin RBAC Portal", () => {
  for (const prompt of [
    "Build a SaaS brand site for Zenith",
    "Build a developer docs portal",
    "Create an editorial journal",
    "Create a link in bio page",
  ]) {
    const bundle = generateAppFromPrompt(prompt, "build");
    const appTsx = bundle.files.find((f) => f.path === "src/App.tsx");
    assert.ok(appTsx, `Expected src/App.tsx for prompt: ${prompt}`);
    assert.ok(appTsx.content.includes("Account &amp; RBAC Portal"));
    assert.ok(appTsx.content.includes("submitPortalAuth"));
    assert.ok(appTsx.content.includes("customer_standard"));
    assert.ok(appTsx.content.includes("ops_admin"));
  }
});

test("Cart portal supports guest browsing, quantity PATCH, variant DELETE, promo errors, and bound preview slug", () => {
  const bundle = generateAppFromPrompt("Create a storefront for clothing", "build");
  const appTsx = bundle.files.find((f) => f.path === "src/App.tsx");
  assert.ok(appTsx);
  assert.ok(appTsx.content.includes("Storefront Catalog"));
  assert.ok(appTsx.content.includes("updatePortalCartQty"));
  assert.ok(appTsx.content.includes("removeFromPortalCart"));
  assert.ok(appTsx.content.includes("Unrecognized promo code in preview mode"));
  assert.ok(appTsx.content.includes("guest_email:"));
  assert.ok(appTsx.content.includes('window.location.protocol !== "http:"'));

  const boundHtml = buildPreviewHtml(bundle.files, "app_bound_shop", false, "en", "beta-shop");
  assert.ok(boundHtml.includes('data-galxai-site-slug="beta-shop"'));
  assert.ok(boundHtml.includes('el.addEventListener("input", v)'));
  assert.ok(boundHtml.includes("__focusPlaceholder"));
  assert.ok(boundHtml.includes('vnode.tag === "select"'));
  assert.ok(boundHtml.includes("blocked-tag:"));
  assert.ok(boundHtml.includes('k === "dangerouslySetInnerHTML"'));
  assert.ok(boundHtml.includes("var __footerGroups = Object.create(null);"));
  assert.ok(boundHtml.includes("__errDiv.textContent = 'Preview Error:"));
  assert.ok(!boundHtml.includes("document.body.innerHTML = '<div style=\"padding:24px"));
});
