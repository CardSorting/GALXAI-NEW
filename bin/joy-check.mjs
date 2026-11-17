#!/usr/bin/env node
/** [LAYER: UI] */
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const candidates = [
  process.env.HEAV3NS_JOY_CHECK,
  process.env.HEAV3NS_JOY_BIN_DIR ? path.join(process.env.HEAV3NS_JOY_BIN_DIR, "joy-check.mjs") : null,
  process.env.HEAV3NS_JOY_PATH ? path.join(process.env.HEAV3NS_JOY_PATH, "bin/joy-check.mjs") : null,
  path.resolve(__dirname, "../vendor/heav3ns-joy/bin/joy-check.mjs"),
  path.resolve(__dirname, "../../HEAV3NS-JOY/bin/joy-check.mjs"),
].filter(Boolean);

const target = candidates.find((c) => fs.existsSync(c));
if (!target) {
  console.error("[joy-check] Error: Could not locate heav3ns-joy checker binary.");
  process.exit(1);
}

const args = process.argv.slice(2);
const child = spawn(process.execPath, [target, ...args], {
  stdio: "inherit",
  env: process.env,
});
child.on("error", (err) => {
  console.error(`[joy-check] Spawn error: ${err.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => {
  if (signal) process.exit(1);
  process.exit(code ?? 1);
});
