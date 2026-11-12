// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import {
  buildPreviewHtml,
  deriveAppName,
  generateAppFromPrompt,
} from "../src/lib/app-builder.ts";

test("deriveAppName strips common prompt prefixes and capitalizes", () => {
  assert.equal(deriveAppName("Build a Kanban sprint board"), "Kanban sprint board");
  assert.equal(deriveAppName("create me a habit tracker app"), "Habit tracker app");
  assert.equal(deriveAppName("   "), "Untitled App");
});

test("generateAppFromPrompt creates kanban bundle and mutates dark mode", () => {
  const initial = generateAppFromPrompt("Build a Kanban sprint board", "build");
  assert.ok(initial.files.length >= 3);
  assert.ok(initial.fileActions.some((a) => a.path === "index.html"));

  const mutated = generateAppFromPrompt("Add dark mode", "build", initial.files);
  const css = mutated.files.find((f) => f.path === "src/styles.css");
  assert.ok(css?.content.includes("#0f172a"));
  assert.equal(mutated.fileActions[0]?.action, "updated");
});

test("buildPreviewHtml injects postMessage console bridge with previewId", () => {
  const bundle = generateAppFromPrompt("Build an analytics dashboard", "build");
  const html = buildPreviewHtml(bundle.files, "app_test_123");
  assert.ok(html.includes('source: "galxai-preview"'));
  assert.ok(html.includes('"app_test_123"'));
  assert.ok(html.includes("<!doctype html>"));
});

test("buildPreviewHtml escapes closing script tags in user code", () => {
  const html = buildPreviewHtml(
    [
      { path: "index.html", language: "html", content: '<div id="app"></div>' },
      { path: "src/styles.css", language: "css", content: "" },
      {
        path: "src/App.tsx",
        language: "tsx",
        content: 'const x = "</script><script>alert(1)</script>";',
      },
    ],
    "app_xss",
  );
  // Only the outer closing </body></html> should follow the single closing </script>
  const scriptCloseCount = (html.match(/<\/script>/gi) ?? []).length;
  assert.equal(scriptCloseCount, 2); // Tailwind CDN tag + main preview script tag
});

test("buildPreviewHtml injects visual edit inspector when visualEditMode is enabled", () => {
  const bundle = generateAppFromPrompt("Build a Kanban sprint board", "build");
  const html = buildPreviewHtml(bundle.files, "app_visual_1", true);
  assert.ok(html.includes('type: "element-selected"'));
});

test("generateAppFromPrompt applies targeted visual edit to selected element", () => {
  const initial = generateAppFromPrompt("Build a Kanban sprint board", "build");
  const mutated = generateAppFromPrompt("Make this button pill shaped", "build", initial.files, {
    tag: "button",
    text: "Add Task",
    classes: "accent-btn",
    selector: "button.accent-btn",
  });
  const css = mutated.files.find((f) => f.path === "src/styles.css");
  assert.ok(css?.content.includes("button.accent-btn"));
  assert.ok(css?.content.includes("border-radius: 9999px"));
});

test("generateAppFromPrompt applies Project Knowledge and attachment context", () => {
  const initial = generateAppFromPrompt("Build a Kanban sprint board", "build", undefined, null, {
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
  assert.ok(css?.content.includes("#0f172a"));
});
