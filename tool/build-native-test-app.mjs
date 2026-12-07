#!/usr/bin/env node
// Rust flow tests mount the same mixed application as Android. Compile it
// with the pinned NSH CLI, not a second renderer or test-only page tree.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const app = join(repo, "apps/nsh-client");
const destination = join(app, "tests/fixtures/mixed-app.json");
const scratch = join(app, ".nsh");
mkdirSync(scratch, { recursive: true });
const out = mkdtempSync(join(scratch, "native-test-app-"));
try {
  execFileSync("nsh", ["build", "App.tsx", "--release", "--out", out], { cwd: app, stdio: "inherit" });
  const body = `${JSON.stringify({ code: readFileSync(join(out, "bundle.js"), "utf8"), capabilities: JSON.parse(readFileSync(join(out, "capabilities.json"), "utf8")) })}\n`;
  if (process.argv.includes("--check")) {
    if (!existsSync(destination) || readFileSync(destination, "utf8") !== body) throw new Error("Rust mixed-app fixture is stale; run node tool/build-native-test-app.mjs");
  } else {
    writeFileSync(destination, body);
  }
} finally {
  rmSync(out, { recursive: true, force: true });
}
