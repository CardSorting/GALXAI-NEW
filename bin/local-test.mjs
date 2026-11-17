#!/usr/bin/env node
// [LAYER: UI]
import { spawn, spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import fs from "node:fs";
import http from "node:http";
import net from "node:net";
import os from "node:os";
import path from "node:path";

const args = process.argv.slice(2);
const urlFlagIdx = args.indexOf("--url");
const externalUrl = urlFlagIdx >= 0 ? args[urlFlagIdx + 1] : null;
const withWorker = args.includes("--with-worker");
const token = process.env.GALXAI_TEST_TOKEN || "tok_tenant_a_secret";

const activeChildren = new Set();
function trackChild(proc) {
  activeChildren.add(proc);
  proc.once("exit", () => activeChildren.delete(proc));
  return proc;
}

async function stopProc(proc, timeoutMs = 4000) {
  if (!proc || proc.exitCode !== null || proc.signalCode !== null) {
    return;
  }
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

async function waitForReady(baseUrl, timeoutMs = 20000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(`${baseUrl}/healthz`);
      if (res.ok) return;
    } catch {
      // retry until ready
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`Timed out waiting for ${baseUrl}/healthz`);
}

async function api(baseUrl, pathname, init = {}) {
  const res = await fetch(`${baseUrl}${pathname}`, {
    ...init,
    headers: {
      "content-type": "application/json",
      authorization: `Bearer ${token}`,
      ...(init.headers || {}),
    },
  });
  const text = await res.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {
    json = text;
  }
  return { status: res.status, json };
}

async function readSseUntilCompleted(baseUrl, runId) {
  const res = await fetch(`${baseUrl}/v1/runs/${runId}/events`, {
    headers: { authorization: `Bearer ${token}` },
  });
  assert.equal(res.status, 200, "SSE stream should return 200");
  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let buf = "";
  const events = [];
  const deadline = Date.now() + 10000;

  while (Date.now() < deadline) {
    const { value, done } = await reader.read();
    if (done) break;
    buf += decoder.decode(value, { stream: true });
    const chunks = buf.split("\n\n");
    buf = chunks.pop() || "";
    for (const chunk of chunks) {
      const eventLine = chunk.split("\n").find((l) => l.startsWith("event:"));
      const evName = eventLine ? eventLine.slice(6).trim() : "";
      if (evName) events.push(evName);
      if (evName === "run.completed" || evName === "run.failed") {
        await reader.cancel();
        return events;
      }
    }
  }
  throw new Error(`SSE stream did not reach terminal event; saw: ${events.join(", ")}`);
}

function startLocalOpenAiSseServer() {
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
              id: "chatcmpl-local",
              object: "chat.completion.chunk",
              choices: [{ index: 0, delta: { content: "Local " } }],
            })}\n\n`
          );
          res.write(
            `data: ${JSON.stringify({
              id: "chatcmpl-local",
              object: "chat.completion.chunk",
              choices: [{ index: 0, delta: { content: "heav3ns-micro OK" } }],
              usage: { prompt_tokens: 8, completion_tokens: 4, total_tokens: 12 },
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

async function runPlatformAuthSuite(baseUrl, { label = "default" } = {}) {
  const email = `e2e.${Date.now()}.${Math.floor(Math.random() * 10000)}@galx.local`;
  const password = "LocalE2ePassword!99";

  const signupRes = await fetch(`${baseUrl}/v1/auth/signup`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      email,
      display_name: "Local E2E Owner",
      password,
      workspace_name: `Local Lab ${label}`,
      plan_tier: "pro",
    }),
  });
  assert.equal(signupRes.status, 201, `[${label}] /v1/auth/signup should return 201`);
  const signupJson = await signupRes.json();
  assert.ok(signupJson.bearer_token, "signup must return bearer_token");
  assert.equal(signupJson.role_id, "tenant_owner");

  const loginRes = await fetch(`${baseUrl}/v1/auth/login`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, password }),
  });
  assert.equal(loginRes.status, 200, `[${label}] /v1/auth/login should return 200`);
  const loginJson = await loginRes.json();
  assert.equal(loginJson.tenant_id, signupJson.tenant_id);

  const meRes = await fetch(`${baseUrl}/v1/auth/me`, {
    headers: { authorization: `Bearer ${loginJson.bearer_token}` },
  });
  assert.equal(meRes.status, 200, `[${label}] /v1/auth/me should return 200`);

  const mintRes = await fetch(`${baseUrl}/v1/auth/tokens`, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      authorization: `Bearer ${signupJson.bearer_token}`,
    },
    body: JSON.stringify({ label: "local-auditor", role_id: "auditor_readonly" }),
  });
  assert.equal(mintRes.status, 201, `[${label}] /v1/auth/tokens should return 201`);
  const mintJson = await mintRes.json();

  const audRead = await fetch(`${baseUrl}/v1/shards`, {
    headers: { authorization: `Bearer ${mintJson.bearer_token}` },
  });
  assert.equal(audRead.status, 200, `[${label}] auditor_readonly GET /v1/shards should return 200`);

  const audWrite = await fetch(`${baseUrl}/v1/shards`, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      authorization: `Bearer ${mintJson.bearer_token}`,
    },
    body: JSON.stringify({ shard_id: "denied-aud", provider: "openai", api_key: "sk-denied" }),
  });
  assert.equal(audWrite.status, 403, `[${label}] auditor_readonly POST /v1/shards must return 403`);

  const logoutRes = await fetch(`${baseUrl}/v1/auth/logout`, {
    method: "POST",
    headers: { authorization: `Bearer ${loginJson.bearer_token}` },
  });
  assert.equal(logoutRes.status, 204, `[${label}] /v1/auth/logout should return 204`);

  const afterLogout = await fetch(`${baseUrl}/v1/auth/me`, {
    headers: { authorization: `Bearer ${loginJson.bearer_token}` },
  });
  assert.equal(afterLogout.status, 401, `[${label}] logged-out token must return 401`);

  return { email, password, tenantId: signupJson.tenant_id };
}

async function runCoreApiSuite(baseUrl, { endpointUrl = null, label = "default" } = {}) {
  console.log(`[local-test:${label}] Running E2E suite against ${baseUrl}`);

  const health = await fetch(`${baseUrl}/healthz`);
  assert.equal(health.status, 200, "/healthz should return 200");

  const cors = await fetch(`${baseUrl}/v1/shards`, {
    method: "OPTIONS",
    headers: {
      origin: "http://127.0.0.1:5173",
      "access-control-request-method": "GET",
      "access-control-request-headers": "Authorization, Content-Type",
    },
  });
  assert.equal(cors.status, 204, "CORS preflight OPTIONS should return 204");
  assert.equal(
    cors.headers.get("access-control-allow-origin"),
    "http://127.0.0.1:5173",
    "CORS allow-origin header must match Vite dev origin"
  );

  const unauth = await fetch(`${baseUrl}/v1/shards`);
  assert.equal(unauth.status, 401, "/v1/shards without token should return 401");

  const platformAuth = await runPlatformAuthSuite(baseUrl, { label });

  const shardId = `shard_local_${Date.now()}`;
  const shardRes = await api(baseUrl, "/v1/shards", {
    method: "POST",
    body: JSON.stringify({
      shard_id: shardId,
      provider: "openai",
      api_key: "sk-local-test-dummy-key",
      max_concurrency: 4,
      model_evidence: [
        {
          model_id: "gpt-4o",
          capabilities: ["reasoning", "streaming"],
          verified_at: "2026-01-01T00:00:00Z",
          expires_at: null,
        },
      ],
      provider_config: endpointUrl ? { endpoint: endpointUrl } : {},
    }),
  });
  assert.ok(shardRes.status === 200 || shardRes.status === 201, `register shard failed: ${JSON.stringify(shardRes)}`);

  const poolRes = await api(baseUrl, "/v1/pools", {
    method: "POST",
    body: JSON.stringify({
      pool_id: `pool_local_${Date.now()}`,
      name: "Local Test Pool",
      required_capabilities: ["reasoning"],
      supported_models: ["gpt-4o"],
      shard_ids: [shardId],
      policy: "LeastLoaded",
      max_pool_concurrency: 4,
    }),
  });
  assert.ok(poolRes.status === 200 || poolRes.status === 201, `register pool failed: ${JSON.stringify(poolRes)}`);

  const idemKey = `idem-local-${Date.now()}`;
  const runBody = JSON.stringify({
    model: "gpt-4o",
    provider: "openai",
    required_capabilities: ["reasoning"],
    input: [{ role: "user", content: "Ping local fabric test" }],
    stream: true,
  });
  const submitRes = await api(baseUrl, "/v1/runs", {
    method: "POST",
    headers: { "Idempotency-Key": idemKey },
    body: runBody,
  });
  assert.equal(submitRes.status, 202, `submit run failed: ${JSON.stringify(submitRes)}`);
  const runId = submitRes.json.run_id;
  assert.ok(runId, "run_id should be returned");

  const dupRes = await api(baseUrl, "/v1/runs", {
    method: "POST",
    headers: { "Idempotency-Key": idemKey },
    body: runBody,
  });
  assert.equal(dupRes.status, 202, "idempotent resubmission should return 202");
  assert.equal(dupRes.json.run_id, runId, "idempotent resubmission must return same run_id");

  const sseEvents = await readSseUntilCompleted(baseUrl, runId);
  assert.ok(sseEvents.includes("run.completed"), `expected run.completed in ${sseEvents}`);

  const resultRes = await api(baseUrl, `/v1/runs/${runId}/result`);
  assert.equal(resultRes.status, 200, "run result should return 200");
  assert.ok(resultRes.json.output_text, "result output_text should be non-empty");
  if (endpointUrl) {
    assert.equal(resultRes.json.output_text, "Local heav3ns-micro OK");
  }

  const manifestRes = await api(baseUrl, `/v1/runs/${runId}/manifest`);
  assert.equal(manifestRes.status, 200, "run manifest should return 200");
  assert.ok(manifestRes.json.result_checksum_sha256, "manifest checksum should be present");

  const cacheStats = await api(baseUrl, "/v1/cache/stats");
  assert.equal(cacheStats.status, 200, "cache stats should return 200");

  const compressRes = await api(baseUrl, "/v1/compress", {
    method: "POST",
    body: JSON.stringify([{ role: "user", content: "Hello    world\n\n\nfrom   local   test" }]),
  });
  assert.equal(compressRes.status, 200, `compress failed: ${JSON.stringify(compressRes)}`);

  const casPut = await api(baseUrl, "/v1/cas", {
    method: "POST",
    body: JSON.stringify({ payload: "local-cas-payload" }),
  });
  assert.ok(casPut.status === 200 || casPut.status === 201, `cas put failed: ${JSON.stringify(casPut)}`);
  const casHash = casPut.json.sha256 || casPut.json.hash;
  assert.ok(casHash, `cas put should return hash: ${JSON.stringify(casPut.json)}`);
  const casGet = await api(baseUrl, `/v1/cas/${casHash}`);
  assert.equal(casGet.status, 200, "cas get should return 200");

  const cmsSlug = `local-app-${Date.now()}`;
  const cmsCreate = await api(baseUrl, "/v1/cms/apps", {
    method: "POST",
    body: JSON.stringify({
      name: "Local Test App",
      description: "Internal local test CMS app",
      model: "gpt-4o",
      files: [{ path: "index.html", content: "<h1>Local CMS v1</h1>", language: "html" }],
      pages: [
        {
          slug: "home",
          title: "Local Home",
          badge: "v1",
          summary: "Initial CMS page",
          body: ["Welcome to local CMS"],
        },
      ],
    }),
  });
  assert.equal(cmsCreate.status, 201, `cms create failed: ${JSON.stringify(cmsCreate)}`);
  const appId = cmsCreate.json.app_id;
  assert.ok(appId, `cms create should return app_id: ${JSON.stringify(cmsCreate.json)}`);

  const cmsList = await api(baseUrl, "/v1/cms/apps");
  assert.equal(cmsList.status, 200, "cms list should return 200");
  assert.ok(
    Array.isArray(cmsList.json) && cmsList.json.some((a) => a.app_id === appId),
    "created CMS app must appear in list"
  );

  const cmsGet = await api(baseUrl, `/v1/cms/apps/${appId}`);
  assert.equal(cmsGet.status, 200, "cms get should return 200");
  assert.equal(cmsGet.json.name, "Local Test App");

  const cmsMicro = await api(baseUrl, `/v1/cms/apps/${appId}/micro`, {
    method: "POST",
    body: JSON.stringify({
      summary: "Micro update v2",
      files: [{ path: "index.html", content: "<h1>Local CMS v2</h1>", language: "html" }],
      pages: [
        {
          slug: "home",
          title: "Local Home Updated",
          badge: "v2",
          summary: "Updated CMS page",
          body: ["Updated via HEAV3NS-MICRO"],
        },
      ],
    }),
  });
  assert.equal(cmsMicro.status, 200, `cms micro update failed: ${JSON.stringify(cmsMicro)}`);

  const cmsPublish = await api(baseUrl, `/v1/cms/apps/${appId}/publish`, {
    method: "POST",
    body: JSON.stringify({
      publish_target: "heav3ns-press",
      slug: cmsSlug,
      visibility: "public",
    }),
  });
  assert.equal(cmsPublish.status, 200, `cms publish failed: ${JSON.stringify(cmsPublish)}`);
  assert.equal(cmsPublish.json.published?.domain, `${cmsSlug}.galx.ai`);

  const siteRes = await api(baseUrl, `/v1/cms/sites/${cmsSlug}`);
  assert.equal(siteRes.status, 200, `cms site fetch failed: ${JSON.stringify(siteRes)}`);
  assert.equal(siteRes.json.app_id, appId);

  const feedRes = await api(baseUrl, `/v1/cms/sites/${cmsSlug}/feed.json`);
  assert.equal(feedRes.status, 200, `cms feed fetch failed: ${JSON.stringify(feedRes)}`);

  const resolveRes = await api(baseUrl, `/v1/cms/resolve/${cmsSlug}.galx.ai`);
  assert.equal(resolveRes.status, 200, `cms resolve host failed: ${JSON.stringify(resolveRes)}`);
  assert.equal(resolveRes.json.app_id, appId);

  const hostHtmlRes = await fetch(`${baseUrl}/`, {
    headers: { "x-forwarded-host": `${cmsSlug}.galx.ai` },
  });
  assert.equal(hostHtmlRes.status, 200, "host-based published HTML serving should return 200");
  const hostHtml = await hostHtmlRes.text();
  assert.ok(hostHtml.includes("Local Test App"), "rendered site HTML should include app name");

  // Keep one published app when persistence restart check is requested; otherwise test full unpublish + delete lifecycle
  if (!endpointUrl) {
    const unpubRes = await api(baseUrl, `/v1/cms/apps/${appId}/publish`, { method: "DELETE" });
    assert.equal(unpubRes.status, 200, `cms unpublish failed: ${JSON.stringify(unpubRes)}`);
    const siteAfterUnpub = await api(baseUrl, `/v1/cms/sites/${cmsSlug}`);
    assert.equal(siteAfterUnpub.status, 404, "unpublished site should return 404");

    const delRes = await api(baseUrl, `/v1/cms/apps/${appId}`, { method: "DELETE" });
    assert.ok(delRes.status === 200 || delRes.status === 204, `cms delete failed: ${JSON.stringify(delRes)}`);
    const getAfterDel = await api(baseUrl, `/v1/cms/apps/${appId}`);
    assert.equal(getAfterDel.status, 404, "deleted CMS app should return 404");
  }

  console.log(`[local-test:${label}] PASS`);
  return { shardId, runId, appId, cmsSlug, platformAuth };
}

async function main() {
  if (externalUrl) {
    await waitForReady(externalUrl);
    await runCoreApiSuite(externalUrl, { label: "external" });
    return;
  }

  const rootDir = process.cwd();
  const build = spawnSync("cargo", ["build", "--bin", "galxai"], {
    cwd: rootDir,
    stdio: "inherit",
  });
  if (build.status !== 0) {
    process.exit(build.status || 1);
  }
  const binPath = path.join(rootDir, "target", "debug", "galxai");

  if (withWorker) {
    const cfDir = path.join(rootDir, "cloudflare");
    const devVars = path.join(cfDir, ".dev.vars");
    const devVarsExample = path.join(cfDir, ".dev.vars.example");
    if (!fs.existsSync(devVars) && fs.existsSync(devVarsExample)) {
      fs.copyFileSync(devVarsExample, devVars);
    }
    let devVarsSecret = null;
    try {
      const m = fs.readFileSync(devVars, "utf8").match(/^GALXAI_INTERNAL_SECRET=(.+)$/m);
      if (m) devVarsSecret = m[1].trim();
    } catch {
      // ignore missing .dev.vars
    }
    const persistDir = fs.mkdtempSync(path.join(os.tmpdir(), "galxai-wrangler-test-"));
    const mig = spawnSync(
      "sh",
      [
        "-c",
        `yes | npx wrangler d1 migrations apply galxai-ledger-local --local --config wrangler.local.toml --persist-to "${persistDir}" && npx wrangler d1 execute galxai-ledger-local --local --config wrangler.local.toml --persist-to "${persistDir}" --file=local-seed.sql`,
      ],
      { cwd: cfDir, stdio: "inherit" }
    );
    if (mig.status !== 0) {
      fs.rmSync(persistDir, { recursive: true, force: true });
      throw new Error("Failed to initialize local D1 migrations/seed for worker E2E");
    }

    const rustPort = await getFreePort();
    const workerPort = await getFreePort();
    const rustUrl = `http://127.0.0.1:${rustPort}`;
    const workerUrl = `http://127.0.0.1:${workerPort}`;

    const rustProc = trackChild(
      spawn(
        binPath,
        ["serve", "--local", "--runtime", "mock", "--bind", `127.0.0.1:${rustPort}`],
        {
          cwd: rootDir,
          env: {
            ...process.env,
            GALXAI_TRUST_FORWARDED_HOST: "1",
            GALXAI_INTERNAL_SECRET:
              process.env.GALXAI_INTERNAL_SECRET ||
              devVarsSecret ||
              "galxai-local-dev-internal-secret-0000000000000000000000000000",
          },
          stdio: ["ignore", "pipe", "pipe"],
        }
      )
    );
    const workerProc = trackChild(
      spawn(
        "npx",
        [
          "wrangler",
          "dev",
          "--local",
          "--config",
          "wrangler.local.toml",
          "--persist-to",
          persistDir,
          "--port",
          String(workerPort),
          "--var",
          `LOCAL_CONTAINER_URL:${rustUrl}`,
        ],
        { cwd: cfDir, stdio: ["ignore", "pipe", "pipe"] }
      )
    );

    try {
      await waitForReady(rustUrl);
      await waitForReady(workerUrl);

      const authMe = await api(workerUrl, "/v1/auth/me");
      assert.equal(authMe.status, 200, `/v1/auth/me failed: ${JSON.stringify(authMe)}`);
      assert.equal(authMe.json.tenant_id, "tenant_A");
      assert.equal(authMe.json.role_id, "tenant_owner");

      const authRoles = await api(workerUrl, "/v1/auth/roles");
      assert.equal(authRoles.status, 200, "/v1/auth/roles should return 200");
      assert.ok(Array.isArray(authRoles.json) && authRoles.json.length >= 6);

      const badAuth = await fetch(`${workerUrl}/v1/auth/me`, {
        headers: { authorization: "Bearer invalid_token_value" },
      });
      assert.equal(badAuth.status, 401, "invalid bearer token must return 401");

      await runCoreApiSuite(workerUrl, { label: "wrangler-worker+local-rust" });
    } finally {
      await Promise.all([stopProc(workerProc), stopProc(rustProc)]);
      fs.rmSync(persistDir, { recursive: true, force: true });
    }
    return;
  }

  // 1. Mock runtime suite
  const mockPort = await getFreePort();
  const mockUrl = `http://127.0.0.1:${mockPort}`;
  const mockProc = trackChild(
    spawn(
      binPath,
      ["serve", "--local", "--runtime", "mock", "--bind", `127.0.0.1:${mockPort}`],
      {
        cwd: rootDir,
        env: { ...process.env, GALXAI_TRUST_FORWARDED_HOST: "1" },
        stdio: ["ignore", "pipe", "pipe"],
      }
    )
  );
  try {
    await waitForReady(mockUrl);
    await runCoreApiSuite(mockUrl, { label: "mock" });
  } finally {
    await stopProc(mockProc);
  }

  // 2. Real heav3ns-micro + loopback LLM + persistent disk restart recovery suite
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), "galxai-local-test-"));
  const { server: llmServer, url: llmUrl } = await startLocalOpenAiSseServer();
  const port1 = await getFreePort();
  const baseUrl1 = `http://127.0.0.1:${port1}`;
  const proc1 = trackChild(
    spawn(
      binPath,
      ["serve", "--local", "--data-dir", dataDir, "--bind", `127.0.0.1:${port1}`],
      {
        cwd: rootDir,
        env: { ...process.env, GALXAI_TRUST_FORWARDED_HOST: "1" },
        stdio: ["ignore", "pipe", "pipe"],
      }
    )
  );

  let persisted;
  try {
    await waitForReady(baseUrl1);
    persisted = await runCoreApiSuite(baseUrl1, {
      endpointUrl: llmUrl,
      label: "heav3ns-micro+persistence",
    });
  } finally {
    await stopProc(proc1);
    llmServer.close();
  }

  // Restart with same dataDir and verify persisted shard + run result + manifest survive restart
  const port2 = await getFreePort();
  const baseUrl2 = `http://127.0.0.1:${port2}`;
  const proc2 = trackChild(
    spawn(
      binPath,
      ["serve", "--local", "--data-dir", dataDir, "--bind", `127.0.0.1:${port2}`],
      {
        cwd: rootDir,
        env: { ...process.env, GALXAI_TRUST_FORWARDED_HOST: "1" },
        stdio: ["ignore", "pipe", "pipe"],
      }
    )
  );
  try {
    await waitForReady(baseUrl2);
    const shardsAfter = await api(baseUrl2, "/v1/shards");
    assert.equal(shardsAfter.status, 200);
    assert.ok(
      Array.isArray(shardsAfter.json) && shardsAfter.json.some((s) => s.shard_id === persisted.shardId),
      "Persisted shard must survive server restart"
    );
    const resultAfter = await api(baseUrl2, `/v1/runs/${persisted.runId}/result`);
    assert.equal(resultAfter.status, 200);
    assert.equal(resultAfter.json.output_text, "Local heav3ns-micro OK");
    const cmsAfter = await api(baseUrl2, `/v1/cms/apps/${persisted.appId}`);
    assert.equal(cmsAfter.status, 200, "Persisted CMS app must survive server restart");
    const siteAfter = await api(baseUrl2, `/v1/cms/sites/${persisted.cmsSlug}`);
    assert.equal(siteAfter.status, 200, "Published CMS site must survive server restart");
    const relogin = await fetch(`${baseUrl2}/v1/auth/login`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        email: persisted.platformAuth.email,
        password: persisted.platformAuth.password,
      }),
    });
    assert.equal(relogin.status, 200, "Persisted platform account must login after cold restart");
    const reloginJson = await relogin.json();
    assert.equal(reloginJson.tenant_id, persisted.platformAuth.tenantId);
    console.log("[local-test:restart-recovery] PASS: shards, run results, CMS app, and platform auth survived cold restart.");
  } finally {
    await stopProc(proc2);
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
}

main().catch((err) => {
  console.error("[local-test] FAIL:", err);
  process.exit(1);
});
