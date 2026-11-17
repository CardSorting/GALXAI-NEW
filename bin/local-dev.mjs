#!/usr/bin/env node
// [LAYER: UI]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const args = new Set(process.argv.slice(2));
const withWorker = args.has("--with-worker");
const skipFrontend = args.has("--no-frontend");
const useMock = args.has("--mock");

const rootDir = process.cwd();
const children = [];

function shutdown(code = 0) {
  for (const child of children) {
    if (!child.killed) {
      child.kill("SIGTERM");
    }
  }
  setTimeout(() => process.exit(code), 300);
}

process.on("SIGINT", () => shutdown(0));
process.on("SIGTERM", () => shutdown(0));

function launch(label, cmd, cmdArgs, cwd, extraEnv = {}) {
  const proc = spawn(cmd, cmdArgs, {
    cwd,
    env: { ...process.env, ...extraEnv },
    stdio: "inherit",
  });
  proc.on("exit", (code, signal) => {
    if (signal !== "SIGTERM" && code !== 0 && code !== null) {
      console.error(`[${label}] exited with code ${code}`);
      shutdown(code);
    }
  });
  children.push(proc);
  return proc;
}

if (withWorker) {
  const cfDir = path.join(rootDir, "cloudflare");
  const devVars = path.join(cfDir, ".dev.vars");
  const devVarsExample = path.join(cfDir, ".dev.vars.example");
  if (!fs.existsSync(devVars) && fs.existsSync(devVarsExample)) {
    fs.copyFileSync(devVarsExample, devVars);
    console.log("[local-dev] Created cloudflare/.dev.vars from .dev.vars.example");
  }
  console.log("[local-dev] Applying local D1 migrations & seed...");
  const mig = spawnSync(
    "sh",
    [
      "-c",
      "yes | npx wrangler d1 migrations apply galxai-ledger-local --local --config wrangler.local.toml && npx wrangler d1 execute galxai-ledger-local --local --config wrangler.local.toml --file=local-seed.sql",
    ],
    { cwd: cfDir, stdio: "inherit" }
  );
  if (mig.status !== 0) {
    console.error("[local-dev] Failed to initialize local Cloudflare D1 database");
    process.exit(mig.status || 1);
  }
}

const rustArgs = ["run", "--", "serve", "--local", "--bind", "127.0.0.1:8080"];
if (useMock) {
  rustArgs.push("--runtime", "mock");
}

function readInternalSecretFromDevVars(cfDir) {
  try {
    const raw = fs.readFileSync(path.join(cfDir, ".dev.vars"), "utf8");
    const match = raw.match(/^GALXAI_INTERNAL_SECRET=(.+)$/m);
    return match ? match[1].trim() : null;
  } catch {
    return null;
  }
}

const devVarsSecret = readInternalSecretFromDevVars(path.join(rootDir, "cloudflare"));
const internalSecret =
  process.env.GALXAI_INTERNAL_SECRET ||
  devVarsSecret ||
  "galxai-local-dev-internal-secret-0000000000000000000000000000";

console.log("[local-dev] Starting GALXAI local Rust server on http://127.0.0.1:8080 ...");
launch("galxai-local", "cargo", rustArgs, rootDir, {
  GALXAI_TRUST_FORWARDED_HOST: "1",
  GALXAI_INTERNAL_SECRET: internalSecret,
});

if (withWorker) {
  console.log("[local-dev] Starting local Cloudflare Worker on http://127.0.0.1:8787 ...");
  launch(
    "wrangler-local",
    "npx",
    ["wrangler", "dev", "--local", "--config", "wrangler.local.toml", "--port", "8787"],
    path.join(rootDir, "cloudflare")
  );
}

if (!skipFrontend) {
  const targetApi = withWorker ? "http://127.0.0.1:8787" : "http://127.0.0.1:8080";
  console.log(`[local-dev] Starting frontend Vite dev server (proxying /v1 -> ${targetApi}) ...`);
  launch("frontend", "npm", ["run", "dev"], path.join(rootDir, "frontend"), {
    VITE_GALXAI_API_URL: targetApi,
  });
}
