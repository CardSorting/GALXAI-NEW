// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";
import { buildPreviewHtml, transpileTsxToJs } from "../src/lib/tsx-preview.ts";
import { parseSseFrames, readSseStream, toWireCapabilities } from "../src/lib/galxai-wire.ts";
import {
  expireReservations,
  resolveException,
  type PublishState,
} from "../src/lib/admin-ops-client.ts";

test("transpileTsxToJs masks literals/comments/regex, handles nested generics, arrows, and </style", () => {
  const source = `
    import React, { useState } from "react";
    import type { AppFile } from "./types";

    export interface Item {
      id: string;
      nested?: Record<string, string[]>;
    }
    export type MapAlias<K, V extends Record<string, Item[]>> = Record<string, V>;

    // Comment with colon : and <FakeTag> and => arrow
    export function Demo(): React.ReactElement {
      const [items, setItems] = useState<Record<string, Array<Item>>>({});
      const url: string = "https://example.com/a:b?x=<T>(y) => z";
      const cls: string = "hover:opacity-90 focus:ring-2";
      const tpl = \`prefix: \${((x: number): string => String(x))(42)} suffix: <Tag>\`;
      const fn: (a: string, b?: number) => void = (a: string, b = 1) => {
        console.log(a, b);
      };
      const pattern = /foo:bar\\/baz\\/<T>/gi;
      const format = (x: number, map: Record<string, number>): string => \`\${x}:\${Object.keys(map).length}\`;
      const isLt = 1 < 2;
      return (
        <div className={cls} data-url={url} onClick={() => fn("ok", 2)}>
          <span>{format(3, { k: 1 })}</span>
          <span>{tpl}</span>
          <span>{String(pattern.test("foo:bar/baz/<T>"))}</span>
          <span>{String(isLt)}</span>
          <span>{String(Object.keys(items).length)}</span>
          <button type="button" onClick={() => setItems({})}>Save as Draft</button>
        </div>
      );
    }
  `;
  const js = transpileTsxToJs(source);
  assert.doesNotMatch(js, /\binterface\b|\btype\s+MapAlias/);
  assert.ok(js.includes("https://example.com/a:b?x=<T>(y) => z"), "must preserve string literal intact");
  assert.ok(js.includes("hover:opacity-90 focus:ring-2"), "must preserve tailwind classes");
  assert.ok(js.includes("Save as Draft"), "must preserve JSX prose 'Save as Draft'");
  assert.ok(!js.includes(": string"), "must strip var and arrow parameter types");
  assert.ok(!js.includes("useState<"), "must strip nested hook generics");

  // Compiles cleanly under JS parser without eval/Function
  assert.doesNotThrow(() => new vm.Script(js));

  const html = buildPreviewHtml([
    { path: "index.html", content: '<div id="root"></div>', language: "html" },
    { path: "src/styles.css", content: "body{color:red}</style><script>alert(1)</script>", language: "css" },
    { path: "src/App.tsx", content: source, language: "tsx" },
  ]);
  assert.ok(!html.includes("}</style><script>alert(1)"), "must escape </style inside inline CSS");
  assert.ok(html.includes("<\\/style"), "must emit escaped <\\/style");
});

test("galxai-wire maps LongContext and streams multi-chunk SSE incrementally", async () => {
  const wired = toWireCapabilities(["Reasoning", "LongContext", "Streaming"]);
  assert.deepEqual(wired, ["reasoning", "long_context", "streaming"]);

  const encoder = new TextEncoder();
  const chunks = [
    "id: 1\nevent: run.dispatched\ndata: {\"run_id\":\"run_c3\"",
    "}\n\nid: 2\nevent: response.delta\ndata: {\"text\":\"hello \"}\n\n",
    "id: 3\nevent: run.settled\ndata: {\"status\":\"SUCCEEDED\"}\n\n",
  ];
  let idx = 0;
  const stream = new ReadableStream<Uint8Array>({
    pull(controller) {
      if (idx < chunks.length) {
        controller.enqueue(encoder.encode(chunks[idx++]));
      } else {
        controller.close();
      }
    },
  });
  const res = new Response(stream, {
    status: 200,
    headers: { "content-type": "text/event-stream" },
  });
  const received: { id: number; event: string; data: Record<string, unknown> }[] = [];
  await readSseStream(res, (ev) => received.push(ev));
  assert.equal(received.length, 3);
  assert.equal(received[1]?.data.text, "hello ");
  assert.equal(received[2]?.event, "run.settled");

  // Multi-frame sequence fallback without explicit id: lines never collides at id=1
  const noIdFrames = parseSseFrames("event: a\ndata: {}\n\nevent: b\ndata: {}\n\n", 10);
  assert.deepEqual(
    noIdFrames.map((f) => f.id),
    [11, 12],
  );
});

test("admin-ops-client uses aligned PublishState, expireReservations, and resolveException contracts", async () => {
  const validStates: PublishState[] = [
    "draft",
    "validated",
    "approved",
    "scheduled",
    "published",
    "unpublished",
    "retired",
  ];
  assert.equal(validStates.length, 7);

  const calls: { url: string; body: unknown }[] = [];
  const origFetch = globalThis.fetch;
  globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const body = init?.body ? JSON.parse(String(init.body)) : undefined;
    calls.push({ url: String(input), body });
    if (String(input).endsWith("/expire-reservations")) {
      return new Response(JSON.stringify({ released: 4 }), {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }
    return new Response(
      JSON.stringify({ exception_id: "exc_1", status: "resolved", resolution_note: "fixed" }),
      { status: 200, headers: { "content-type": "application/json" } },
    );
  }) as typeof fetch;

  try {
    const exp = await expireReservations("https://example.invalid", "demo", "cadm_tok");
    assert.equal(exp.released, 4);
    const resExc = await resolveException(
      "https://example.invalid",
      "demo",
      "cadm_tok",
      "exc_1",
      "Verified POD",
    );
    assert.equal(resExc.status, "resolved");
    assert.deepEqual(calls[1]?.body, {
      status: "resolved",
      resolution_note: "Verified POD",
    });
  } finally {
    globalThis.fetch = origFetch;
  }
});
