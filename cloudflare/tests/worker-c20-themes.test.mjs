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
  const outDir = fs.mkdtempSync(path.join(os.tmpdir(), "galxai-worker-c20-"));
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

test("Commission 20 Worker RBAC: public theme browse/preview/recommend vs authenticated theme write & app apply", async () => {
  const { default: worker } = await loadCompiledWorkerModule();
  const kvStore = new Map();
  const apiTokens = new Map();
  const forwarded = [];

  const tokOwner = "gx_tok_owner_c20";
  const tokAuditor = "gx_tok_auditor_c20";

  apiTokens.set(sha256Hex(tokOwner), {
    tenant_id: "ten_c20",
    account_id: "acct_owner",
    role_id: "tenant_owner",
    permissions: ["accounts:read", "accounts:write", "runs:read"],
  });
  apiTokens.set(sha256Hex(tokAuditor), {
    tenant_id: "ten_c20",
    account_id: "acct_aud",
    role_id: "auditor_readonly",
    permissions: ["accounts:read", "runs:read"],
  });

  const env = {
    GALXAI_MASTER_SECRET: "master-c20",
    GALXAI_INTERNAL_SECRET: "internal-c20",
    CF_AI_GATEWAY_ID: "gw-c20",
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
              return { status: "active", lifecycle_status: "active" };
            }
            if (s.includes("FROM api_tokens")) {
              const tok = apiTokens.get(String(st._args[0] ?? ""));
              return tok
                ? {
                    tenant_id: tok.tenant_id,
                    account_id: tok.account_id,
                    role_id: tok.role_id,
                    scopes_override_json: null,
                    expires_at: null,
                  }
                : null;
            }
            return null;
          },
          async all() {
            const s = sql.replace(/\s+/g, " ").trim();
            if (s.includes("FROM role_permissions")) {
              const role = String(st._args[0] ?? "");
              const perms =
                role === "auditor_readonly"
                  ? ["accounts:read", "runs:read"]
                  : ["accounts:read", "accounts:write", "runs:read"];
              return { results: perms.map((permission_id) => ({ permission_id })) };
            }
            return { results: [] };
          },
          async run() {
            return { meta: { changes: 1 } };
          },
        };
        return st;
      },
    },
    GALXAI_CONTAINER: {
      idFromName() {
        return "primary";
      },
      get() {
        return {
          async fetch(req) {
            const url = new URL(req.url);
            forwarded.push({
              method: req.method,
              path: url.pathname,
              tenant: req.headers.get("x-galxai-tenant-id"),
            });
            return Response.json({ ok: true, path: url.pathname });
          },
        };
      },
    },
  };

  // 1. Public unauthenticated theme gallery, preview, clusters, and recommend succeed (200)
  for (const [method, p] of [
    ["GET", "/v1/cms/themes"],
    ["GET", "/v1/cms/themes/clusters"],
    ["GET", "/v1/cms/themes/marketplace"],
    ["GET", "/v1/cms/themes/atelier-folio"],
    ["GET", "/v1/cms/themes/atelier-folio/community"],
    ["GET", "/v1/cms/themes/atelier-folio/preview"],
    ["POST", "/v1/cms/themes/recommend"],
  ]) {
    const res = await worker.fetch(
      new Request(`https://api.galx.ai${p}`, {
        method,
        ...(method === "POST" ? { body: JSON.stringify({}) } : {}),
      }),
      env,
    );
    assert.equal(res.status, 200, `expected 200 for public ${method} ${p}`);
  }

  // 2. Unauthenticated private favorites & community write routes are blocked (401)
  for (const [method, p, body] of [
    ["GET", "/v1/cms/themes/favorites", undefined],
    ["POST", "/v1/cms/themes", { theme_id: "custom-x" }],
    ["POST", "/v1/cms/themes/atelier-folio/reaction", { vote: "like" }],
    ["POST", "/v1/cms/themes/atelier-folio/favorite", { favorited: true }],
    ["POST", "/v1/cms/themes/atelier-folio/comments", { body: "Great!" }],
    ["POST", "/v1/cms/themes/atelier-folio/comments/cmt_1/helpful", {}],
    ["DELETE", "/v1/cms/themes/atelier-folio/comments/cmt_1", undefined],
    ["POST", "/v1/cms/apps/app_1/theme/apply", { theme_id: "atelier-folio" }],
    ["PATCH", "/v1/cms/apps/app_1/theme/overrides", { theme_id: "atelier-folio" }],
    ["POST", "/v1/cms/apps/app_1/theme/rollback", { theme_id: "atelier-folio" }],
  ]) {
    const res = await worker.fetch(
      new Request(`https://api.galx.ai${p}`, {
        method,
        ...(body ? { body: JSON.stringify(body) } : {}),
      }),
      env,
    );
    assert.equal(res.status, 401, `expected 401 for unauthenticated ${method} ${p}`);
  }

  // 3. auditor_readonly can read & preview app theme (200), AND receives tenant header on POST /recommend,
  //    but is denied (403) when trying to register custom theme or apply theme!
  const prevLen = forwarded.length;
  const audRec = await worker.fetch(
    new Request("https://api.galx.ai/v1/cms/themes/recommend", {
      method: "POST",
      headers: { Authorization: `Bearer ${tokAuditor}` },
      body: JSON.stringify({}),
    }),
    env,
  );
  assert.equal(audRec.status, 200);
  assert.equal(forwarded[prevLen].tenant, "ten_c20");

  const audPreview = await worker.fetch(
    new Request("https://api.galx.ai/v1/cms/apps/app_1/theme/preview", {
      method: "POST",
      headers: { Authorization: `Bearer ${tokAuditor}` },
      body: JSON.stringify({ theme_id: "atelier-folio" }),
    }),
    env,
  );
  assert.equal(audPreview.status, 200);

  const audApply = await worker.fetch(
    new Request("https://api.galx.ai/v1/cms/apps/app_1/theme/apply", {
      method: "POST",
      headers: { Authorization: `Bearer ${tokAuditor}` },
      body: JSON.stringify({ theme_id: "atelier-folio" }),
    }),
    env,
  );
  assert.equal(audApply.status, 403);

  const audReg = await worker.fetch(
    new Request("https://api.galx.ai/v1/cms/themes", {
      method: "POST",
      headers: { Authorization: `Bearer ${tokAuditor}` },
      body: JSON.stringify({ theme_id: "custom-aud" }),
    }),
    env,
  );
  assert.equal(audReg.status, 403);

  // 4. auditor_readonly CAN read /favorites (200) & cannot mutate reactions/favorites/comments (403)
  const audFavs = await worker.fetch(
    new Request("https://api.galx.ai/v1/cms/themes/favorites", {
      method: "GET",
      headers: { Authorization: `Bearer ${tokAuditor}` },
    }),
    env,
  );
  assert.equal(audFavs.status, 200);

  const audVote = await worker.fetch(
    new Request("https://api.galx.ai/v1/cms/themes/atelier-folio/reaction", {
      method: "POST",
      headers: { Authorization: `Bearer ${tokAuditor}` },
      body: JSON.stringify({ vote: "like" }),
    }),
    env,
  );
  assert.equal(audVote.status, 403);

  // 5. tenant_owner can apply theme, register custom theme, vote, favorite, comment & delete (200)
  for (const [method, p, body] of [
    ["POST", "/v1/cms/apps/app_1/theme/apply", { theme_id: "atelier-folio" }],
    ["POST", "/v1/cms/themes/atelier-folio/reaction", { vote: "like" }],
    ["POST", "/v1/cms/themes/atelier-folio/favorite", { favorited: true }],
    ["POST", "/v1/cms/themes/atelier-folio/comments", { rating: 5, body: "Clean serif spacing!" }],
    ["DELETE", "/v1/cms/themes/atelier-folio/comments/cmt_1", undefined],
  ]) {
    const res = await worker.fetch(
      new Request(`https://api.galx.ai${p}`, {
        method,
        headers: { Authorization: `Bearer ${tokOwner}` },
        ...(body ? { body: JSON.stringify(body) } : {}),
      }),
      env,
    );
    assert.equal(res.status, 200, `expected 200 for tenant_owner ${method} ${p}`);
  }
});
