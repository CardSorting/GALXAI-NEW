#!/usr/bin/env node
/** [LAYER: UI] */
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const candidates = [
  process.env.HEAV3NS_DOCS_CHECK,
  process.env.HEAV3NS_JOY_PATH ? path.join(process.env.HEAV3NS_JOY_PATH, "bin/docs-check.mjs") : null,
  path.resolve(__dirname, "../vendor/heav3ns-joy/bin/docs-check.mjs"),
  path.resolve(__dirname, "../../HEAV3NS-JOY/bin/docs-check.mjs"),
  "/Users/bozoegg/Desktop/HEAV3NS-JOY/bin/docs-check.mjs",
].filter(Boolean);

const target = candidates.find((c) => fs.existsSync(c));
if (!target) {
  console.error("[docs-check] Error: Could not locate heav3ns-joy docs-check binary.");
  process.exit(1);
}

const args = process.argv.slice(2);
const child = spawn(process.execPath, [target, ...args], {
  stdio: "inherit",
  env: process.env,
});
child.on("exit", (code) => {
  process.exit(code ?? 0);
});

