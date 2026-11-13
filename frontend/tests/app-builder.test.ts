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
  createBlueprintPage,
  extractMicroThemeFromFiles,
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
  assert.equal(scriptCloseCount, 2);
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
