#!/usr/bin/env node
// [LAYER: UI]
import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const rootDir = path.resolve(__dirname, "..");

const args = ["run", "--quiet", "--", "simulate", ...process.argv.slice(2)];
const child = spawn("cargo", args, {
  cwd: rootDir,
  stdio: "inherit",
  env: process.env,
});

child.on("error", (err) => {
  console.error(`[joy-sim] Spawn error: ${err.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => {
  if (signal) process.exit(1);
  process.exit(code ?? 1);
});

