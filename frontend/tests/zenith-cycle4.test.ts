// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import {
  PREVIEW_IFRAME_SANDBOX,
  escapeInlineScriptTag,
  sanitizeExternalHttpUrl,
  validatePreviewBridgeMessage,
} from "../src/lib/preview-sandbox.ts";
import { stripTypeScriptSyntax } from "../src/lib/tsx-strip.ts";

test("preview sandbox excludes allow-same-origin/allow-modals and strictly binds postMessage source + previewId", () => {
  assert.equal(PREVIEW_IFRAME_SANDBOX, "allow-scripts allow-forms");
  assert.ok(!PREVIEW_IFRAME_SANDBOX.includes("allow-same-origin"));
  assert.ok(!PREVIEW_IFRAME_SANDBOX.includes("allow-modals"));

  const expectedWin = { frameTag: "preview-1" };
  const otherWin = { frameTag: "rogue" };

  assert.equal(
    validatePreviewBridgeMessage(
      { source: otherWin, data: { source: "galxai-preview", previewId: "app_1", level: "log", message: "hi" } },
      expectedWin,
      "app_1",
    ),
    null,
  );
  assert.equal(
    validatePreviewBridgeMessage(
      { source: null, data: { source: "galxai-preview", previewId: "app_1", level: "log", message: "hi" } },
      expectedWin,
      "app_1",
    ),
    null,
  );
  assert.equal(
    validatePreviewBridgeMessage(
      { source: expectedWin, data: { source: "galxai-preview", previewId: "wrong_app", level: "log", message: "hi" } },
      expectedWin,
      "app_1",
    ),
    null,
  );

  const selected = validatePreviewBridgeMessage(
    {
      source: expectedWin,
      data: {
        source: "galxai-preview",
        previewId: "app_1",
        type: "element-selected",
        target: { tag: "h1", text: "Hello".repeat(100), classes: "hero", selector: "h1.hero" },
      },
    },
    expectedWin,
    "app_1",
  );
  assert.ok(selected && selected.kind === "element");
  assert.equal(selected.target.tag, "h1");
  assert.equal(selected.target.text.length, 240);
});

test("escapeInlineScriptTag and sanitizeExternalHttpUrl neutralize inline script breakouts and dangerous URL schemes", () => {
  assert.equal(
    escapeInlineScriptTag("const x = '</script><script>alert(1)</SCRIPT><!--';"),
    "const x = '<\\/script><script>alert(1)<\\/SCRIPT><\\!--';",
  );
  assert.equal(sanitizeExternalHttpUrl("javascript:alert(1)"), "#");
  assert.equal(sanitizeExternalHttpUrl("data:text/html,<script>"), "#");
  assert.equal(sanitizeExternalHttpUrl("/relative/path"), "#");
  assert.equal(sanitizeExternalHttpUrl("https://galx.ai/path?a=1"), "https://galx.ai/path?a=1");
  assert.equal(sanitizeExternalHttpUrl("http://localhost:8080/ok"), "http://localhost:8080/ok");
});

test("stripTypeScriptSyntax cleanly strips multiline extends interfaces and as const while keeping strings intact", () => {
  const src = [
    "export interface ExtendedCfg",
    "  extends BaseCfg, ExtraCfg {",
    "  label: string;",
    "}",
    "const MODES = ['a', 'b'] as const;",
    "const literal = 'interface Fake\\n extends KeepMe { } as const';",
  ].join("\n");

  const out = stripTypeScriptSyntax(src);
  assert.ok(!out.includes("ExtendedCfg"));
  assert.ok(!out.includes("extends BaseCfg"));
  assert.ok(!out.includes("as const;"));
  assert.ok(out.includes("['a', 'b'];"));
  assert.ok(out.includes("interface Fake"));
});
