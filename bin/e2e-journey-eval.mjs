#!/usr/bin/env node
// [LAYER: UI]
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import { createRequire } from "node:module";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  runStage10ColdRestartDurability,
  runStage1LandingAndConnection,
  runStage2AuthAndRbac,
  runStage3ShardsPoolsQuota,
  runStage4InferenceCacheCas,
  runStage5CmsRtlPublish,
  runStage6FeedsBioQrAnalytics,
  runStage7MessengerInboxCsat,
  runStage8AdminAndProductIntegrity,
  runStage9StorefrontCartWebhookReturn,
} from "./e2e-journey-stages.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT_DIR = path.resolve(__dirname, "..");
const FRONTEND_DIR = path.join(ROOT_DIR, "frontend");
const CHROME_PATH = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const WEBHOOK_SECRET = "whsec_e2e_journey_secret";

const require = createRequire(new URL("../frontend/package.json", import.meta.url));
const { chromium } = require("playwright-core");

const args = process.argv.slice(2);
const reportFlagIdx = args.indexOf("--report-json");
const reportJsonPath = reportFlagIdx >= 0 ? args[reportFlagIdx + 1] : null;

const activeChildren = new Set();
function trackChild(proc) {
  activeChildren.add(proc);
  proc.once("exit", () => activeChildren.delete(proc));
  return proc;
}

async function stopProc(proc, timeoutMs = 5000) {
  if (!proc || proc.exitCode !== null || proc.signalCode !== null) return;
  await new Promise((resolve) => {
    const timer = setTimeout(() => {
      try {
        proc.kill("SIGKILL");
      } catch {
        // already exited
      }
      resolve();
    }, timeoutMs);
    proc.once("exit", () => {
      clearTimeout(timer);
      resolve();
    });
    try {
      proc.kill("SIGTERM");
    } catch {
      clearTimeout(timer);
      resolve();
    }
  });
}

for (const sig of ["SIGINT", "SIGTERM"]) {
  process.on(sig, () => {
    for (const proc of activeChildren) {
      try {
        proc.kill("SIGTERM");
      } catch {
        // ignore
      }
    }
    process.exit(1);
  });
}

function getFreePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on("error", reject);
    srv.listen(0, "127.0.0.1", () => {
      const addr = srv.address();
      const port = typeof addr === "object" && addr ? addr.port : 0;
      srv.close(() => resolve(port));
    });
  });
}

async function waitForOk(url, timeoutMs = 20000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url);
      if (res.ok) return;
    } catch {
      // retry until ready
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`Timed out waiting for ${url}`);
}

function startLoopbackOpenAiServer() {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      if (req.method === "POST" && req.url?.includes("/v1/chat/completions")) {
        let body = "";
        req.on("data", (c) => (body += c));
        req.on("end", () => {
          res.writeHead(200, {
            "content-type": "text/event-stream",
            "cache-control": "no-cache",
          });
          res.write(
            `data: ${JSON.stringify({
              id: "chatcmpl-journey",
              object: "chat.completion.chunk",
              choices: [{ index: 0, delta: { content: "GALXAI Journey " } }],
            })}\n\n`
          );
          res.write(
            `data: ${JSON.stringify({
              id: "chatcmpl-journey",
              object: "chat.completion.chunk",
              choices: [{ index: 0, delta: { content: "SSE Stream OK" } }],
              usage: { prompt_tokens: 14, completion_tokens: 6, total_tokens: 20 },
            })}\n\n`
          );
          res.write("data: [DONE]\n\n");
          res.end();
        });
        return;
      }
      res.writeHead(404);
      res.end();
    });
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      const port = typeof addr === "object" && addr ? addr.port : 0;
      resolve({ server, url: `http://127.0.0.1:${port}/v1/chat/completions` });
    });
  });
}

function spawnGalxaiLocal(binPath, dataDir, apiPort) {
  const logs = [];
  const proc = trackChild(
    spawn(binPath, ["serve", "--local", "--data-dir", dataDir, "--bind", `127.0.0.1:${apiPort}`], {
      cwd: ROOT_DIR,
      env: {
        ...process.env,
        GALXAI_TRUST_FORWARDED_HOST: "1",
        GALXAI_STRIPE_WEBHOOK_SECRET: WEBHOOK_SECRET,
        GALXAI_REQUIRE_WEBHOOK_SIGNATURE: "1",
      },
      stdio: ["ignore", "pipe", "pipe"],
    })
  );
  proc.stdout.on("data", (d) => logs.push(d.toString()));
  proc.stderr.on("data", (d) => logs.push(d.toString()));
  return { proc, logs };
}

async function runStage(results, stageNum, name, fn) {
  const started = Date.now();
  try {
    const assertions = await fn();
    const durationMs = Date.now() - started;
    results.push({ stage: stageNum, name, status: "PASS", duration_ms: durationMs, assertions });
    console.log(`[journey] Stage ${String(stageNum).padStart(2, "0")} PASS (${durationMs}ms, ${assertions} assertions) — ${name}`);
  } catch (err) {
    const durationMs = Date.now() - started;
    results.push({ stage: stageNum, name, status: "FAIL", duration_ms: durationMs, assertions: 0, error: String(err?.message || err) });
    console.error(`[journey] Stage ${String(stageNum).padStart(2, "0")} FAIL (${durationMs}ms) — ${name}:`, err);
    throw err;
  }
}

async function main() {
  const buildRust = spawnSync("cargo", ["build", "--bin", "galxai"], { cwd: ROOT_DIR, stdio: "inherit" });
  if (buildRust.status !== 0) process.exit(buildRust.status || 1);
  const binPath = path.join(ROOT_DIR, "target", "debug", "galxai");

  if (!args.includes("--skip-frontend-build")) {
    const buildFe = spawnSync("npm", ["run", "build"], { cwd: FRONTEND_DIR, stdio: "inherit" });
    if (buildFe.status !== 0) process.exit(buildFe.status || 1);
  }

  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), "galxai-journey-eval-"));
  const { server: llmServer, url: llmUrl } = await startLoopbackOpenAiServer();
  const apiPort = await getFreePort();
  const uiPort = await getFreePort();
  const apiUrl = `http://127.0.0.1:${apiPort}`;
  const uiUrl = `http://127.0.0.1:${uiPort}`;

  let backend = spawnGalxaiLocal(binPath, dataDir, apiPort);
  const previewProc = trackChild(
    spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", String(uiPort), "--strictPort"], {
      cwd: FRONTEND_DIR,
      stdio: ["ignore", "pipe", "pipe"],
    })
  );

  let browser;
  const pageErrors = [];
  const results = [];
  const overallStart = Date.now();

  try {
    await Promise.all([waitForOk(`${apiUrl}/healthz`), waitForOk(`${uiUrl}/`)]);

    const launchOpts = fs.existsSync(CHROME_PATH)
      ? { executablePath: CHROME_PATH, headless: true }
      : { headless: true };
    browser = await chromium.launch(launchOpts);
    const context = await browser.newContext({ viewport: { width: 1280, height: 860 } });
    const page = await context.newPage();
    page.on("pageerror", (err) => pageErrors.push(err.message));

    const ctx = {
      browser,
      context,
      page,
      uiUrl,
      apiUrl,
      llmUrl,
      webhookSecret: WEBHOOK_SECRET,
    };

    const stages = [
      [1, "Landing & Live API Connection", () => runStage1LandingAndConnection(ctx)],
      [2, "Self-Service Sign-Up, RBAC Tokens, Audit & Tenant Isolation", () => runStage2AuthAndRbac(ctx)],
      [3, "Shards, Workload Pools & Pro Tier Quotas", () => runStage3ShardsPoolsQuota(ctx)],
      [4, "Studio Live SSE Inference, Compression & CAS", () => runStage4InferenceCacheCas(ctx)],
      [5, "CMS Authoring, Arabic RTL Localization & Publishing", () => runStage5CmsRtlPublish(ctx)],
      [6, "Discovery Feeds, Link-in-Bio, QR SVG, vCard & Analytics", () => runStage6FeedsBioQrAnalytics(ctx)],
      [7, "Live Messenger Chat, Owner Inbox, Internal Notes & CSAT", () => runStage7MessengerInboxCsat(ctx)],
      [8, "Enterprise Admin Panel, RBAC Directory & Commission 18 Integrity", () => runStage8AdminAndProductIntegrity(ctx)],
      [9, "Storefront Guest Cart Merge, Promo, Signed Webhook, Fulfillment & Return", () => runStage9StorefrontCartWebhookReturn(ctx)],
    ];

    for (const [num, label, fn] of stages) {
      await runStage(results, num, label, fn);
    }

    await runStage(results, 10, "Cold-Restart Full-State Durability", async () => {
      await stopProc(backend.proc);
      backend = spawnGalxaiLocal(binPath, dataDir, apiPort);
      await waitForOk(`${apiUrl}/healthz`);
      return runStage10ColdRestartDurability(ctx);
    });

    assert.equal(pageErrors.length, 0, `Uncaught browser page errors: ${pageErrors.join(" | ")}`);
  } finally {
    const totalDuration = Date.now() - overallStart;
    if (reportJsonPath) {
      fs.mkdirSync(path.dirname(reportJsonPath), { recursive: true });
      fs.writeFileSync(
        reportJsonPath,
        JSON.stringify(
          {
            generated_at: new Date().toISOString(),
            total_stages: 10,
            passed_stages: results.filter((r) => r.status === "PASS").length,
            page_errors: pageErrors,
            total_duration_ms: totalDuration,
            stages: results,
          },
          null,
          2
        )
      );
    }
    if (browser) await browser.close();
    await Promise.all([stopProc(backend.proc), stopProc(previewProc)]);
    llmServer.close();
    fs.rmSync(dataDir, { recursive: true, force: true });
  }

  console.log(`\n[journey] ALL ${results.length}/10 STAGES PASSED (0 browser page errors) in ${Date.now() - overallStart}ms`);
}

main().catch((err) => {
  console.error("[journey] EVALUATION FAILED:", err);
  process.exit(1);
});
