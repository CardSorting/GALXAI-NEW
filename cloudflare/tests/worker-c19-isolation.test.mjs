// [LAYER: INFRASTRUCTURE]
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import crypto from "node:crypto";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const hereDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(hereDir, "../..");
const frontendPkgUrl = pathToFileURL(path.join(repoRoot, "frontend", "package.json"));
const require = createRequire(frontendPkgUrl);
const ts = require("typescript");

function loadCompiledWorkerModule() {
  const srcDir = path.join(repoRoot, "cloudflare", "src");
  const outDir = fs.mkdtempSync(path.join(os.tmpdir(), "galxai-worker-c19-"));
  for (const name of fs.readdirSync(srcDir)) {
    if (!name.endsWith(".ts") || name.endsWith(".d.ts")) continue;
    const raw = fs.readFileSync(path.join(srcDir, name), "utf8");
    const rewritten = raw.replace(
      /(from\s+["'])(\.\/[^"']+)(["'])/g,
      (_m, prefix, spec, suffix) => `${prefix}${spec}.mjs${suffix}`,
    );
    const out = ts.transpileModule(rewritten, {
      compilerOptions: {
        module: ts.ModuleKind.ESNext,
        target: ts.ScriptTarget.ES2022,
      },
      fileName: name,
    });
    fs.writeFileSync(
      path.join(outDir, name.replace(/\.ts$/, ".mjs")),
      out.outputText,
      "utf8",
    );
  }
  return import(pathToFileURL(path.join(outDir, "worker.mjs")).href);
}

function sha256Hex(raw) {
  return crypto.createHash("sha256").update(raw).digest("hex");
}

test("Commission 19 Edge Isolation: cross-tenant order guard, cross-site portal session, unrouted email quarantine, KV suspension eviction, and queue UNKNOWN/FAILED safety", async () => {
  const { default: worker } = await loadCompiledWorkerModule();

  const kvStore = new Map();
  const tenantsTable = new Map([
    ["ten_owner", { status: "active", lifecycle_status: "active" }],
    ["ten_attacker", { status: "active", lifecycle_status: "active" }],
    ["ten_bad", { status: "suspended", lifecycle_status: "quarantined" }],
  ]);
  const apiTokens = new Map();
  const executionRuns = new Map();
  const orderCache = new Map();
  const emailMessages = [];
  const containerCalls = [];
  const sentEmails = [];

  const tokOwner = "gx_tok_owner_c19";
  const tokAttacker = "gx_tok_attacker_c19";
  const tokSuspended = "gx_tok_suspended_c19";
  const tokWorker = "gx_tok_worker_c19";

  apiTokens.set(sha256Hex(tokOwner), {
    tenant_id: "ten_owner",
    account_id: "acct_owner",
    role_id: "tenant_owner",
    permissions: ["accounts:read", "accounts:write", "runs:read"],
  });
  apiTokens.set(sha256Hex(tokAttacker), {
    tenant_id: "ten_attacker",
    account_id: "acct_attacker",
    role_id: "tenant_owner",
    permissions: ["accounts:read", "accounts:write", "runs:read"],
  });
  // Seed KV cache directly for suspended tenant token to prove immediate eviction on next request
  const suspendedKey = `principal:${sha256Hex(tokSuspended)}`;
  kvStore.set(
    suspendedKey,
    JSON.stringify({
      tenantId: "ten_bad",
      accountId: "acct_bad",
      roleId: "tenant_owner",
      permissions: ["accounts:read", "runs:read"],
    }),
  );
  apiTokens.set(sha256Hex(tokWorker), {
    tenant_id: "ten_owner",
    account_id: null,
    role_id: "service_worker",
    permissions: ["runs:read", "runs:execute", "artifacts:read"],
  });

  // Seed order in cms_order_tracking_cache belonging to ten_owner (site 'acme')
  orderCache.set("ord_c19_1", {
    order_id: "ord_c19_1",
    tenant_id: "ten_owner",
    site_slug: "acme",
    app_id: "acme",
    customer_id: "cust_shared",
    customer_user_id: "usr_shared",
    guest_uid: null,
    tracking_token_hash: sha256Hex("otk_owner_only"),
    customer_email_hash: sha256Hex("buyer@acme.example"),
    recipient_email: "buyer@acme.example",
    owner_view_json: JSON.stringify({ order_id: "ord_c19_1", secret: "owner_shipping_addr" }),
    public_view_json: JSON.stringify({ order_id: "ord_c19_1", secret: null }),
    order_items_json: "[]",
    updated_at: new Date().toISOString(),
  });
  // Seed cross-site order for site 'beta' sharing customer_id = cust_shared
  orderCache.set("ord_beta_1", {
    order_id: "ord_beta_1",
    tenant_id: "ten_attacker",
    site_slug: "beta",
    app_id: "beta",
    customer_id: "cust_shared",
    customer_user_id: "usr_shared",
    guest_uid: null,
    tracking_token_hash: sha256Hex("otk_beta_only"),
    customer_email_hash: sha256Hex("other@beta.example"),
    recipient_email: "other@beta.example",
    owner_view_json: JSON.stringify({ order_id: "ord_beta_1", secret: "beta_shipping_addr" }),
    public_view_json: JSON.stringify({ order_id: "ord_beta_1", secret: null }),
    order_items_json: "[]",
    updated_at: new Date().toISOString(),
  });

  executionRuns.set("ten_owner::run_unknown_1", {
    run_id: "run_unknown_1",
    tenant_id: "ten_owner",
    status: "DISPATCHED",
    attempt_id: null,
    error_message: null,
  });
  executionRuns.set("ten_owner::run_exhausted_1", {
    run_id: "run_exhausted_1",
    tenant_id: "ten_owner",
    status: "DISPATCHED",
    attempt_id: null,
    error_message: null,
  });

  const env = {
    GALXAI_MASTER_SECRET: "master-c19",
    GALXAI_INTERNAL_SECRET: "internal-c19",
    CF_AI_GATEWAY_ID: "gw-c19",
    GALXAI_EMAIL_FROM: "orders@orders.galx.ai",
    TOKEN_CACHE: {
      async get(k) {
        return kvStore.has(k) ? kvStore.get(k) : null;
      },
      async put(k, v) {
        kvStore.set(k, v);
      },
      async delete(k) {
        kvStore.delete(k);
      },
    },
    DB: {
      prepare(sql) {
        const st = {
          _args: [],
          bind(...args) {
            st._args = args;
            return st;
          },
          async first() {
            const s = sql.replace(/\s+/g, " ").trim();
            if (s === "SELECT 1") return { 1: 1 };
            if (s.includes("FROM tenants WHERE tenant_id")) {
              const row = tenantsTable.get(String(st._args[0] ?? ""));
              return row ? { ...row } : null;
            }
            if (s.includes("FROM api_tokens")) {
              const tok = apiTokens.get(String(st._args[0] ?? ""));
              if (!tok) return null;
              const tRow = tenantsTable.get(tok.tenant_id);
              if (tRow && tRow.status !== "active") return null;
              return {
                tenant_id: tok.tenant_id,
                account_id: tok.account_id,
                role_id: tok.role_id,
                scopes_override_json: null,
                expires_at: null,
              };
            }
            if (s.includes("FROM cms_order_tracking_cache")) {
              const orderId = String(st._args[0] ?? "");
              const siteRef = st._args.length >= 2 ? String(st._args[1] ?? "") : "";
              const row = orderCache.get(orderId);
              if (!row) return null;
              if (siteRef && row.site_slug !== siteRef && row.app_id !== siteRef) return null;
              return { ...row };
            }
            if (s.includes("FROM execution_runs")) {
              const runId = String(st._args[0] ?? "");
              const tenantId = String(st._args[1] ?? "");
              const row = executionRuns.get(`${tenantId}::${runId}`);
              return row ? { ...row } : null;
            }
            if (s.includes("FROM cms_email_messages")) {
              return null;
            }
            return null;
          },
          async all() {
            const s = sql.replace(/\s+/g, " ").trim();
            if (s.includes("FROM role_permissions")) {
              const role = String(st._args[0] ?? "");
              const perms =
                role === "service_worker"
                  ? ["runs:read", "runs:execute", "artifacts:read"]
                  : ["accounts:read", "accounts:write", "runs:read"];
              return { results: perms.map((permission_id) => ({ permission_id })) };
            }
            return { results: [] };
          },
          async run() {
            const s = sql.replace(/\s+/g, " ").trim();
            if (s.startsWith("UPDATE execution_runs SET status = 'STREAMING'")) {
              const [attemptId, runId, tenantId] = st._args;
              const row = executionRuns.get(`${tenantId}::${runId}`);
              if (row && ["RESERVED", "DISPATCHED"].includes(row.status) && !row.attempt_id) {
                row.status = "STREAMING";
                row.attempt_id = attemptId;
                return { meta: { changes: 1 } };
              }
              return { meta: { changes: 0 } };
            }
            if (s.startsWith("UPDATE execution_runs SET status = 'FAILED'")) {
              const [runId, tenantId, attemptId] = st._args;
              const row = executionRuns.get(`${tenantId}::${runId}`);
              if (
                row &&
                row.attempt_id === attemptId &&
                !["SUCCEEDED", "FAILED", "CANCELLED", "REJECTED", "UNKNOWN"].includes(row.status)
              ) {
                row.status = "FAILED";
                row.attempt_id = null;
              }
            }
            if (s.startsWith("UPDATE execution_runs SET status = 'DISPATCHED'")) {
              const [runId, tenantId, attemptId] = st._args;
              const row = executionRuns.get(`${tenantId}::${runId}`);
              if (row && row.attempt_id === attemptId && row.status === "STREAMING") {
                row.status = "DISPATCHED";
                row.attempt_id = null;
              }
            }
            if (s.includes("INTO cms_email_messages")) {
              emailMessages.push({
                message_id: st._args[0],
                site_slug: st._args[1],
                status: st._args[8],
              });
            }
            return { meta: { changes: 1 } };
          },
        };
        return st;
      },
    },
    GALXAI_CONTAINER: {
      idFromName: (n) => n,
      get: () => ({
        async fetch(input, init) {
          const reqUrl = typeof input === "string" ? input : input.url;
          const reqMethod = (init?.method ?? (typeof input === "string" ? "GET" : input.method)).toUpperCase();
          containerCalls.push({ url: reqUrl, method: reqMethod });
          if (reqUrl.includes("/internal/execute")) {
            const payload = JSON.parse(init.body);
            if (payload.run_id === "run_unknown_1") {
              // Simulate execution timing out after setting UNKNOWN in D1
              const r = executionRuns.get(`${payload.tenant_id}::run_unknown_1`);
              r.status = "UNKNOWN";
              return new Response("upstream timeout", { status: 502 });
            }
            return new Response("container crash", { status: 502 });
          }
          if (reqUrl.includes("/auth/login")) {
            return Response.json({
              token: "cusr_site_a_tok",
              user: {
                user_id: "usr_shared",
                customer_id: "cust_shared",
                account_kind: "customer",
                role: "customer",
              },
            });
          }
          return Response.json({ fallback: "origin" }, { status: 200 });
        },
      }),
    },
    DISPATCH_QUEUE: { async send() {} },
    STREAM_HUB: { idFromName: (n) => n, get: () => ({ async fetch() { return new Response("ok"); } }) },
    SINGLE_FLIGHT: { idFromName: (n) => n, get: () => ({ async fetch() { return Response.json({ role: "leader", run_id: "r1" }); } }) },
    CMS_COORDINATION: { idFromName: (n) => n, get: () => ({ async fetch() { return Response.json({ ok: true }); } }) },
    ARTIFACTS: { async get() { return null; } },
    EMAIL: {
      async send(msg) {
        sentEmails.push(msg);
        return { messageId: "eml_test_1" };
      },
    },
  };

  // 1. Attacker with accounts:read in ten_attacker MUST get 404 REJECT-D1 on ten_owner's cached order
  const containerBefore = containerCalls.length;
  const attackerTrack = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/acme/ops/orders/ord_c19_1/tracking", {
      headers: { authorization: `Bearer ${tokAttacker}` },
    }),
    env,
  );
  assert.equal(attackerTrack.status, 404);
  assert.equal(attackerTrack.headers.get("x-galxai-edge-cache"), "REJECT-D1");
  assert.equal(containerCalls.length, containerBefore);

  // 2. Owning tenant principal gets HIT-D1 with full owner view
  const ownerTrack = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/acme/ops/orders/ord_c19_1/tracking", {
      headers: { authorization: `Bearer ${tokOwner}` },
    }),
    env,
  );
  assert.equal(ownerTrack.status, 200);
  assert.equal(ownerTrack.headers.get("x-galxai-edge-cache"), "HIT-D1");

  // 3. Legacy row with null tenant_id must MISS to origin rather than granting owner access
  orderCache.set("ord_legacy_null", {
    ...orderCache.get("ord_c19_1"),
    order_id: "ord_legacy_null",
    tenant_id: null,
  });
  const legacyResp = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/acme/ops/orders/ord_legacy_null/tracking", {
      headers: { authorization: `Bearer ${tokAttacker}` },
    }),
    env,
  );
  assert.equal(legacyResp.headers.get("x-galxai-edge-cache"), "MISS");

  // 4. Cross-site portal session token (logged into 'acme', replayed on 'beta') must NOT authenticate on 'beta'
  const loginResp = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/acme/auth/login", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ email: "buyer@acme.example", password: "pw" }),
    }),
    env,
  );
  assert.equal(loginResp.status, 200);
  const callsBeforeCrossSite = containerCalls.length;
  const crossSiteOrder = await worker.fetch(
    new Request("https://edge.galx.ai/v1/cms/sites/beta/ops/orders/ord_beta_1/tracking", {
      headers: { "x-portal-token": "cusr_site_a_tok" },
    }),
    env,
  );
  // Site-a portal session rejected on site-b -> cannot return HIT-D1 for ord_beta_1
  assert.notEqual(crossSiteOrder.headers.get("x-galxai-edge-cache"), "HIT-D1");
  assert.ok(containerCalls.length > callsBeforeCrossSite);

  // 5. Unrouted inbound email must NOT default to "default" slug, auto-reply, or forward
  const unroutedRaw = "From: stranger@example.com\r\nTo: support@orders.galx.ai\r\nSubject: Question without order\r\n\r\nHi";
  const bg = [];
  await worker.email(
    {
      from: "stranger@example.com",
      to: "support@orders.galx.ai",
      headers: new Headers({ subject: "Question without order", "message-id": "<unrouted-1@test>" }),
      raw: new ReadableStream({
        start(c) {
          c.enqueue(new TextEncoder().encode(unroutedRaw));
          c.close();
        },
      }),
      rawSize: unroutedRaw.length,
    },
    env,
    { waitUntil: (p) => bg.push(Promise.resolve(p)) },
  );
  await Promise.all(bg);
  assert.ok(emailMessages.some((m) => m.site_slug === "__unrouted__" && m.status === "quarantined_unrouted"));
  assert.equal(emailMessages.some((m) => m.site_slug === "default"), false);
  assert.equal(sentEmails.length, 0);
  assert.equal(
    containerCalls.some((c) => c.url.includes("/internal/cms/ops/inbound-email")),
    false,
  );

  // 6. KV-cached suspended/quarantined tenant token is rejected 401 and evicted immediately
  assert.equal(kvStore.has(suspendedKey), true);
  const suspendedResp = await worker.fetch(
    new Request("https://edge.galx.ai/v1/runs", {
      headers: { authorization: `Bearer ${tokSuspended}` },
    }),
    env,
  );
  assert.equal(suspendedResp.status, 401);
  assert.equal(kvStore.has(suspendedKey), false);

  // 7. RBAC on /v1/isolation/* blocks service_worker without accounts:read
  const workerIsoResp = await worker.fetch(
    new Request("https://edge.galx.ai/v1/isolation/tenant/health", {
      headers: { authorization: `Bearer ${tokWorker}` },
    }),
    env,
  );
  assert.equal(workerIsoResp.status, 403);

  // 8. queue() never retries UNKNOWN runs and fails+acks exhausted attempts instead of infinite DISPATCHED loop
  const actions = [];
  await worker.queue(
    {
      messages: [
        {
          body: { tenant_id: "ten_owner", run_id: "run_unknown_1" },
          attempts: 1,
          ack: () => actions.push("unknown:ack"),
          retry: () => actions.push("unknown:retry"),
        },
        {
          body: { tenant_id: "ten_owner", run_id: "run_exhausted_1" },
          attempts: 4,
          ack: () => actions.push("exhausted:ack"),
          retry: () => actions.push("exhausted:retry"),
        },
      ],
    },
    env,
  );
  assert.deepEqual(actions, ["unknown:ack", "exhausted:ack"]);
  assert.equal(executionRuns.get("ten_owner::run_unknown_1").status, "UNKNOWN");
  assert.equal(executionRuns.get("ten_owner::run_exhausted_1").status, "FAILED");
});
