// [LAYER: UI]
import http from "node:http";
import test from "node:test";
import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import { resolveBackendOrigin, resolveBackendPath } from "../src/lib/site-urls.ts";
import {
  createScopedToken,
  getPlatformMe,
  listAuthAudit,
  listPlatformRoles,
  listScopedTokens,
  loginPlatformAccount,
  logoutPlatformAccount,
  revokeScopedToken,
  signupPlatformAccount,
} from "../src/lib/platform-auth-client.ts";

test("resolveBackendPath and resolveBackendOrigin normalize slashes and fallbacks", () => {
  assert.equal(
    resolveBackendPath("/v1/cms/sites/demo/preview", "http://127.0.0.1:8080/"),
    "http://127.0.0.1:8080/v1/cms/sites/demo/preview",
  );
  assert.equal(
    resolveBackendPath("v1/cms/sites/demo/bio", "http://127.0.0.1:8080"),
    "http://127.0.0.1:8080/v1/cms/sites/demo/bio",
  );
  assert.equal(
    resolveBackendPath("v1/cms/sites/demo/qr.svg", ""),
    "/v1/cms/sites/demo/qr.svg",
  );
  assert.equal(
    resolveBackendOrigin("http://127.0.0.1:18080/"),
    "http://127.0.0.1:18080",
  );
  assert.equal(resolveBackendOrigin(""), "https://heav3ns.dev");
});

test("platform-auth-client executes full auth lifecycle and surfaces structured errors", async () => {
  const requests: { method: string; url: string; auth?: string; body?: unknown }[] = [];

  const server = http.createServer(async (req, res) => {
    const chunks: Buffer[] = [];
    for await (const chunk of req) {
      chunks.push(Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk));
    }
    const raw = Buffer.concat(chunks).toString("utf8");
    const parsedBody = raw ? JSON.parse(raw) : undefined;
    requests.push({
      method: req.method ?? "GET",
      url: req.url ?? "",
      auth: req.headers.authorization,
      body: parsedBody,
    });

    res.setHeader("content-type", "application/json");
    if (req.method === "POST" && req.url === "/v1/auth/signup") {
      res.writeHead(201);
      res.end(
        JSON.stringify({
          account_id: "acct_1",
          email: "jane@acme.dev",
          display_name: "Jane Operator",
          tenant_id: "ten_acme",
          tenant_name: "Acme Inference Lab",
          tenant_slug: "acme-inference-lab-ten",
          plan_tier: "pro",
          role_id: "tenant_owner",
          permissions: ["accounts:read", "accounts:write", "tokens:read", "tokens:write"],
          token_id: "tok_owner_1",
          bearer_token: "gx_tok_owner_secret",
          expires_at: null,
        }),
      );
      return;
    }

    if (req.method === "POST" && req.url === "/v1/auth/login") {
      if (parsedBody?.password === "wrong") {
        res.writeHead(401);
        res.end(JSON.stringify({ error: { code: "unauthorized", message: "invalid email or password" } }));
        return;
      }
      res.writeHead(200);
      res.end(
        JSON.stringify({
          account_id: "acct_1",
          email: "jane@acme.dev",
          display_name: "Jane Operator",
          tenant_id: "ten_acme",
          tenant_name: "Acme Inference Lab",
          tenant_slug: "acme-inference-lab-ten",
          plan_tier: "pro",
          role_id: "tenant_owner",
          permissions: ["accounts:read", "accounts:write", "tokens:read", "tokens:write"],
          token_id: "tok_login_2",
          bearer_token: "gx_tok_login_secret",
          expires_at: null,
        }),
      );
      return;
    }

    if (req.method === "GET" && req.url === "/v1/auth/me") {
      if (req.headers.authorization !== "Bearer gx_tok_login_secret") {
        res.writeHead(401);
        res.end(JSON.stringify({ error: { message: "bearer token invalid" } }));
        return;
      }
      res.writeHead(200);
      res.end(
        JSON.stringify({
          tenant_id: "ten_acme",
          account_id: "acct_1",
          email: "jane@acme.dev",
          display_name: "Jane Operator",
          role_id: "tenant_owner",
          permissions: ["accounts:read", "tokens:read", "tokens:write"],
          plan_tier: "pro",
          token_id: "tok_login_2",
        }),
      );
      return;
    }

    if (req.method === "GET" && req.url === "/v1/auth/roles") {
      res.writeHead(200);
      res.end(
        JSON.stringify([
          { role_id: "tenant_owner", description: "Owner", permissions: ["*"] },
          { role_id: "auditor_readonly", description: "Auditor", permissions: ["audit:read"] },
        ]),
      );
      return;
    }

    if (req.method === "POST" && req.url === "/v1/auth/tokens") {
      if (parsedBody?.role_id === "tenant_owner") {
        res.writeHead(403);
        res.end(JSON.stringify({ error: { code: "forbidden", message: "only tenant_owner may mint tenant_owner" } }));
        return;
      }
      res.writeHead(201);
      res.end(
        JSON.stringify({
          token_id: "tok_scoped_1",
          tenant_id: "ten_acme",
          account_id: "acct_1",
          role_id: "auditor_readonly",
          label: "ci-runner",
          permissions: ["audit:read"],
          bearer_token: "gx_tok_scoped_secret",
          expires_at: null,
          created_at: "2026-11-16T00:00:00Z",
        }),
      );
      return;
    }

    if (req.method === "GET" && req.url === "/v1/auth/tokens") {
      res.writeHead(200);
      res.end(
        JSON.stringify([
          {
            token_id: "tok_scoped_1",
            tenant_id: "ten_acme",
            account_id: "acct_1",
            role_id: "auditor_readonly",
            label: "ci-runner",
            permissions: ["audit:read"],
            expires_at: null,
            revoked_at: null,
            created_at: "2026-11-16T00:00:00Z",
          },
        ]),
      );
      return;
    }

    if (req.method === "POST" && req.url === "/v1/auth/tokens/revoke") {
      res.writeHead(200);
      res.end(JSON.stringify({ status: "revoked", token_id: parsedBody?.token_id }));
      return;
    }

    if (req.method === "GET" && req.url === "/v1/auth/audit") {
      res.writeHead(200);
      res.end(
        JSON.stringify([
          {
            event_id: "aud_1",
            tenant_id: "ten_acme",
            actor_account_id: "acct_1",
            actor_role_id: "auditor_readonly",
            action: "shards:write",
            target_type: "route",
            target_id: "POST /v1/shards",
            outcome: "denied",
            reason: "role lacks shards:write",
            created_at: "2026-11-16T00:00:01Z",
          },
        ]),
      );
      return;
    }

    if (req.method === "POST" && req.url === "/v1/auth/logout") {
      res.writeHead(204);
      res.end();
      return;
    }

    res.writeHead(404);
    res.end();
  });

  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const addr = server.address() as AddressInfo;
  const baseUrl = `http://127.0.0.1:${addr.port}`;

  try {
    const anon = { apiBaseUrl: baseUrl, bearerToken: "" };
    const signed = await signupPlatformAccount(anon, {
      email: "jane@acme.dev",
      display_name: "Jane Operator",
      password: "Password!99",
      workspace_name: "Acme Inference Lab",
      plan_tier: "pro",
    });
    assert.equal(signed.tenant_id, "ten_acme");
    assert.equal(signed.bearer_token, "gx_tok_owner_secret");

    await assert.rejects(
      () => loginPlatformAccount(anon, { email: "jane@acme.dev", password: "wrong" }),
      /invalid email or password/,
    );

    const logged = await loginPlatformAccount(anon, {
      email: "jane@acme.dev",
      password: "Password!99",
    });
    assert.equal(logged.bearer_token, "gx_tok_login_secret");

    const authed = { apiBaseUrl: baseUrl, bearerToken: logged.bearer_token };
    const me = await getPlatformMe(authed);
    assert.equal(me.role_id, "tenant_owner");

    const roles = await listPlatformRoles(authed);
    assert.equal(roles.length, 2);

    const scoped = await createScopedToken(authed, {
      label: "ci-runner",
      role_id: "auditor_readonly",
    });
    assert.equal(scoped.token_id, "tok_scoped_1");

    await assert.rejects(
      () => createScopedToken(authed, { label: "bad", role_id: "tenant_owner" }),
      /only tenant_owner may mint tenant_owner/,
    );

    const tokens = await listScopedTokens(authed);
    assert.equal(tokens.length, 1);

    const revoked = await revokeScopedToken(authed, "tok_scoped_1");
    assert.equal(revoked.status, "revoked");

    const audit = await listAuthAudit(authed);
    assert.equal(audit[0]?.outcome, "denied");

    await logoutPlatformAccount(authed);
    assert.equal(requests.at(-1)?.url, "/v1/auth/logout");
    assert.equal(requests.at(-1)?.auth, "Bearer gx_tok_login_secret");
  } finally {
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});
