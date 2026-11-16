// [LAYER: UI]
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_DIR = path.resolve(__dirname, "..");
const CHROME_PATH = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

function waitForServer(url, timeoutMs = 15000) {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    const check = () => {
      fetch(url)
        .then((res) => {
          if (res.ok) resolve();
          else retry();
        })
        .catch(retry);
    };
    const retry = () => {
      if (Date.now() - start > timeoutMs) {
        reject(new Error(`Timed out waiting for ${url}`));
      } else {
        setTimeout(check, 200);
      }
    };
    check();
  });
}

function startMockAxumSseServer() {
  const server = http.createServer((req, res) => {
    res.setHeader("Access-Control-Allow-Origin", "*");
    res.setHeader("Access-Control-Allow-Headers", "Content-Type, Authorization, Last-Event-ID");
    res.setHeader("Access-Control-Allow-Methods", "GET, POST, OPTIONS");
    if (req.method === "OPTIONS") {
      res.writeHead(204);
      res.end();
      return;
    }

    const url = req.url ?? "";
    if (url === "/v1/shards") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify([
          {
            shard_id: "shard_axum_live",
            tenant_id: "tenant_A",
            provider: "OpenAI",
            max_concurrency: 4,
            active_leases: 0,
            healthy: true,
            model_evidence: [
              {
                model_id: "gpt-4o",
                capabilities: ["Reasoning", "Streaming"],
                verified_at: new Date().toISOString(),
              },
            ],
            created_at: new Date().toISOString(),
          },
        ]),
      );
      return;
    }
    if (url === "/v1/pools") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify([
          {
            pool_id: "pool_reasoning",
            tenant_id: "tenant_A",
            name: "Reasoning Pool",
            required_capabilities: ["Reasoning"],
            supported_models: ["gpt-4o"],
            shard_ids: ["shard_axum_live"],
            policy: "LeastLoaded",
            max_pool_concurrency: 8,
          },
        ]),
      );
      return;
    }
    if (url === "/v1/cache/stats") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          cache: { hits: 5, misses: 1, entries: 3, tokens_saved: 1200 },
          efficiency: { single_flight_coalesced: 1, compression_ratio_avg: 0.3, cas_dedup_bytes: 4096 },
        }),
      );
      return;
    }
    if (url === "/v1/usage") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(JSON.stringify([]));
      return;
    }
    if (req.method === "POST" && url === "/v1/runs") {
      res.writeHead(202, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ run_id: "run_browser_live_1", status: "queued" }));
      return;
    }
    if (url === "/v1/runs/run_browser_live_1/events") {
      res.writeHead(200, { "Content-Type": "text/event-stream" });
      res.end(
        [
          'id: 1\nevent: run.queued\ndata: {"run_id":"run_browser_live_1"}\n\n',
          'id: 2\nevent: token.delta\ndata: {"delta":"Live Axum SSE verified!"}\n\n',
          'id: 3\nevent: run.settled\ndata: {"status":"Succeeded"}\n\n',
        ].join(""),
      );
      return;
    }
    if (url === "/v1/runs/run_browser_live_1/result") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          run_id: "run_browser_live_1",
          model: "gpt-4o",
          provider: "OpenAI",
          shard_id: "shard_axum_live",
          pool_id: "pool_reasoning",
          output_text: "Live Axum SSE verified!",
          usage: { prompt_tokens: 8, completion_tokens: 5, total_tokens: 13 },
          latency_ms: 28,
          cache_hit: false,
        }),
      );
      return;
    }
    if (url === "/v1/runs/run_browser_live_1/manifest") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          run_id: "run_browser_live_1",
          tenant_id: "tenant_A",
          model: "gpt-4o",
          provider: "OpenAI",
          shard_id: "shard_axum_live",
          pool_id: "pool_reasoning",
          result_checksum_sha256: "b".repeat(64),
          usage: { prompt_tokens: 8, completion_tokens: 5, total_tokens: 13 },
          created_at: new Date().toISOString(),
        }),
      );
      return;
    }
    res.writeHead(404);
    res.end();
  });

  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, port: addr.port });
    });
  });
}

async function run() {
  const previewProc = spawn("npx", ["vite", "preview", "--port", "4173", "--host", "127.0.0.1"], {
    cwd: FRONTEND_DIR,
    stdio: "ignore",
  });
  const { server: sseServer, port: ssePort } = await startMockAxumSseServer();

  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: ["--no-sandbox"],
  });

  try {
    await waitForServer("http://127.0.0.1:4173");
    const pageErrors = [];
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const page = await context.newPage();
    page.on("pageerror", (err) => pageErrors.push(err.message));

    // 0. Formal Home Landing Page (/) & Footer -> navigate to App Studio (/studio)
    await page.goto("http://127.0.0.1:4173/", { waitUntil: "networkidle" });
    await page
      .getByRole("heading", {
        name: "Publish your CMS app on HEAV3NS-PRESS.",
      })
      .waitFor();
    const footer = page.getByRole("contentinfo", { name: "Site footer" });
    await footer.getByRole("navigation", { name: "Fabric & Infra" }).waitFor();
    await footer.getByRole("button", { name: "Back to top" }).click();
    await page.getByRole("banner").getByRole("link", { name: "Open Studio" }).click();
    assert.ok(page.url().endsWith("/studio"), `Expected /studio URL, got ${page.url()}`);

    // 1. Desktop HomeView + File.text() + binary image upload flow
    await page.getByRole("heading", { name: "What do you want to build?" }).waitFor();

    const fileInput = page.locator('input[type="file"]');
    await fileInput.setInputFiles([
      {
        name: "spec.json",
        mimeType: "application/json",
        buffer: Buffer.from('{"accent":"emerald"}'),
      },
      {
        name: "wireframe.png",
        mimeType: "image/png",
        buffer: Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
      },
    ]);
    await page.getByText("spec.json").waitFor();
    await page.getByText("wireframe.png").waitFor();

    // 2. Build an app & verify live iframe DOM rendering
    await page.getByLabel("App prompt").fill("Publish an editorial journal CMS");
    await page.getByRole("button", { name: "Submit prompt" }).click();

    await page.getByRole("button", { name: "History" }).waitFor();
    assert.match(page.url(), /\/workspace\/app_/);
    const iframe = page.frameLocator('iframe[title*="Live Preview"]');
    await iframe.getByRole("heading", { name: "HEAV3NS Editorial" }).waitFor({ timeout: 10000 });
    assert.equal(
      await page.locator('iframe[title*="Live Preview"]').count(),
      1,
      "Desktop must mount exactly one preview iframe in the DOM",
    );
    const offlinePreviewAudit = {
      cdnScripts: await iframe.locator('script[src*="tailwindcss"]').count(),
      headerPosition: await iframe
        .locator("header")
        .evaluate((el) => window.getComputedStyle(el).position),
      navDisplay: await iframe
        .locator("header nav")
        .evaluate((el) => window.getComputedStyle(el).display),
    };
    assert.deepEqual(offlinePreviewAudit, {
      cdnScripts: 0,
      headerPosition: "sticky",
      navDisplay: "flex",
    });

    // 3. Visual Edit Select mode: click element inside iframe -> target chip appears in chat
    const iframeEl = page.locator('iframe[title*="Live Preview"]');
    const iframeReloaded = iframeEl.evaluate(
      (el) => new Promise((resolve) => el.addEventListener("load", () => resolve(true), { once: true })),
    );
    await page.getByRole("button", { name: /Select/i }).click();
    await iframeReloaded;
    await iframe.getByRole("button", { name: /Sovereign Publishing Without Plugins/i }).first().click();
    await page.getByRole("button", { name: "Clear selected element" }).waitFor();
    await page.getByRole("button", { name: "Clear selected element" }).click();

    // 3b. CMS Studio tab: add pricing blueprint + drag-and-drop reorder + CTA section, filter pages, edit CTA button, & Framer-style design tokens
    await page.getByRole("tab", { name: /^CMS$/i }).click();
    await page.getByText("Site Pages").waitFor();
    await page.getByRole("button", { name: "+ pricing" }).click();
    const pageRows = page.locator("aside [draggable='true']");
    const countBefore = await pageRows.count();
    if (countBefore >= 2) {
      const lastSlugBefore = await pageRows.nth(countBefore - 1).innerText();
      await pageRows.nth(countBefore - 1).dragTo(pageRows.nth(0));
      const firstSlugAfter = await pageRows.nth(0).innerText();
      assert.equal(firstSlugAfter, lastSlugBefore, "Dragged page should reorder to first position");
    }
    await page.getByLabel("Filter site pages").fill("pricing");
    await page.getByLabel("Filter site pages").fill("");
    await page.getByRole("button", { name: "+ cta" }).click();
    await page.getByRole("button", { name: "Toggle cta items" }).click();
    await page.getByLabel("CTA button label").fill("Launch Now");
    await page.getByRole("button", { name: "Duplicate cta section" }).click();
    await page.getByText("Page Sections (4)").waitFor();
    await page.locator("aside").getByRole("button", { name: "+ faq" }).click();
    await page.getByRole("button", { name: "+ changelog" }).click();
    await page.getByRole("tab", { name: "Design" }).click();
    await page.getByText("Curated CMS Design Presets").waitFor();
    assert.equal(
      await page.getByText("Curated CMS Design Presets").count(),
      1,
      "Desktop must mount exactly one CmsStudioPane Design panel",
    );
    await page.getByRole("button", { name: /Technical Docs/i }).click();
    await page.getByRole("button", { name: /Technical Docs/i, pressed: true }).waitFor();
    await page.getByRole("button", { name: "Midnight", exact: true }).click();
    await page.getByRole("button", { name: "Midnight", exact: true, pressed: true }).waitFor();
    await page.getByRole("button", { name: "Open Canvas" }).click();
    await page.getByRole("tab", { name: /^Preview$/i, selected: true }).waitFor();
    // Verify scalable header overflow ("More"), legal compliance pages in Footer, & structured footer
    await iframe.locator("footer").getByRole("button", { name: "Privacy Policy" }).waitFor();
    await iframe.locator("footer").getByRole("button", { name: "Cookie Policy" }).waitFor();
    await iframe.getByRole("button", { name: /More \(3\)/i }).click();
    await iframe.getByRole("menu", { name: "More pages" }).waitFor();
    await iframe.getByRole("menu", { name: "More pages" }).getByRole("menuitem").first().click();
    await iframe.getByRole("navigation", { name: "Breadcrumb" }).waitFor();
    await iframe.locator("footer").getByText("Discovery & Feeds").waitFor();

    // 4. Open History, Knowledge, Publish dialogs and close with Escape / button
    await page.getByRole("button", { name: "History" }).click();
    await page.getByRole("dialog", { name: "Version History" }).waitFor();
    await page.getByRole("button", { name: "Close version history" }).click();

    await page.getByRole("button", { name: "Knowledge" }).click();
    await page.getByRole("dialog").waitFor();
    await page.keyboard.press("Escape");

    await page.getByRole("button", { name: "Publish" }).click();
    await page.getByRole("dialog").waitFor();
    await page.getByText(".galx.ai").first().waitFor();
    await page.getByRole("button", { name: "Publish to HEAV3NS-PRESS" }).click();
    await page.getByRole("link", { name: "Open Local Preview" }).waitFor();
    await page.getByRole("button", { name: "Close", exact: true }).click();

    // 5. Code tab & Word Wrap toggle
    await page.getByRole("tab", { name: "Code", exact: true }).click();
    await page.getByRole("button", { name: /Wrap/i }).click();

    // 6. Mobile < md viewport (375x812) preview toolbar + single DOM mount + code tabs
    await page.setViewportSize({ width: 375, height: 812 });
    await page.getByRole("tab", { name: "Preview", exact: true }).click();
    assert.equal(
      await page.locator('iframe[title*="Live Preview"]').count(),
      1,
      "Mobile must mount exactly one preview iframe in the DOM",
    );
    await page.getByRole("button", { name: "Refresh preview" }).waitFor();
    await page.getByRole("button", { name: "Select", exact: true }).waitFor();
    await page.getByRole("tab", { name: "Code", exact: true }).click();
    await page.getByRole("button", { name: "src/App.tsx" }).waitFor();

    // 7. Live Axum-protocol SSE streaming in browser
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.getByRole("button", { name: "Settings" }).click();
    await page.getByLabel("Connection Mode").selectOption("live");
    await page.getByPlaceholder("http://127.0.0.1:8080").fill(`http://127.0.0.1:${ssePort}`);
    await page.getByRole("button", { name: "Test Connection" }).click();
    await page.getByText("Connected to live GALXAI HTTP API.").first().waitFor();

    await page.getByRole("button", { name: "Apps & Studio", exact: true }).click();
    await page.getByLabel("App prompt").fill("Test live SSE stream");
    await page.getByRole("button", { name: "Submit prompt" }).click();
    await page.getByRole("tab", { name: "Trace" }).click();
    await page.getByText("shard_axum_live", { exact: true }).waitFor({ timeout: 10000 });
    await page.getByText("run.settled").first().waitFor();

    // 8. Direct route & 404 fallback verification
    await page.goto("http://127.0.0.1:4173/does-not-exist", { waitUntil: "networkidle" });
    await page.getByRole("heading", { name: "Page not found" }).waitFor();
    await page.getByRole("link", { name: "Back to Home" }).click();
    await page
      .getByRole("heading", {
        name: "Publish your CMS app on HEAV3NS-PRESS.",
      })
      .waitFor();

    assert.equal(pageErrors.length, 0, `Unexpected page errors: ${pageErrors.join("; ")}`);
    console.log("Browser E2E passed: desktop, mobile < md, File.text()+image, Visual Edit, dialogs, Code Wrap, and live SSE.");
  } finally {
    await browser.close();
    sseServer.close();
    previewProc.kill("SIGTERM");
  }
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});

