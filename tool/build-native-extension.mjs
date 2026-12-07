#!/usr/bin/env node
// Build an independently installed native NSH component as one ES module.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const app = join(repo, "apps/nsh-client");

/** The public native exports required by the declared capabilities. */
export function nativeExports(manifest) {
  const exports = [];
  if (manifest.slots.includes("extension-page")) exports.push("Page");
  if (manifest.slots.some(slot => ["today-cards","review-sections","account-details","holding-details","record-details","settings"].includes(slot))) exports.push("Contribution");
  if (manifest.importer) exports.push("parseStatement");
  if (manifest.statement_enricher) exports.push("enrichStatement");
  if ((manifest.permissions ?? []).includes("publish-facts") && manifest.slots.some(slot=>["today-cards","review-sections"].includes(slot))) exports.push("readFacts");
  if (manifest.slots.includes("today-suggestions")) exports.push("readSuggestions");
  if (manifest.import_committed) exports.push("onImportCommitted");
  if (manifest.tools?.length) exports.push("assistantTool");
  if (manifest.subscriptions?.length) exports.push("onForegroundEvent");
  if (manifest.services?.length) exports.push("callService");
  return exports;
}

export function buildNativeExtension(directory) {
  const manifest = JSON.parse(readFileSync(join(directory, "manifest.json"), "utf8"));
  const entries = ["src/page.tsx", "src/contribution.tsx", "src/handlers.ts", "src/index.ts", "src/index.tsx"].filter((entry) => existsSync(join(directory, entry)));
  if (entries.length !== 1) throw new Error("Declare exactly one native source entry");
  const scratch = join(app, ".nsh");
  mkdirSync(scratch, { recursive: true });
  const work = mkdtempSync(join(scratch, "native-extension-"));
  try {
    // NSH's own split compiler emits the component module without app bootstrap,
    // theme setup or mount(). All its runtime imports stay native imports.
    const specifier = relative(work, join(directory, entries[0])).replaceAll("\\", "/");
    const exports = nativeExports(manifest);
    if (!exports.length) throw new Error("Native package needs a component or handler export");
    writeFileSync(join(work, "Page.ts"), `export { ${exports.join(", ")} } from ${JSON.stringify(specifier.startsWith(".") ? specifier : `./${specifier}`)};\n`);
    writeFileSync(join(work, "Entry.ts"), 'export const load = () => import("./Page");\n');
    const out = join(work, "out");
    execFileSync("nsh", ["build", join(work, "Entry.ts"), "--split", "--release", "--out", out], { cwd: app, stdio: "inherit" });
    const chunks = readdirSync(out).filter((name) => name.endsWith(".js") && name !== "bundle.js");
    if (chunks.length !== 1 || chunks[0] !== "Page.js") throw new Error("Native component package must compile to a single Page.js module");
    const script = readFileSync(join(out, "Page.js"), "utf8");
    if (!script.trim() || Buffer.byteLength(script) > 128 * 1024) throw new Error("Native module must contain 1–128 KB of source");
    const body = `${JSON.stringify({ format: 2, manifest, script, contracts: [] })}\n`;
    if (Buffer.byteLength(body) > 256 * 1024) throw new Error("Native package over 256 KB");
    return body;
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const check = args.includes("--check");
  const [directory, output] = args.filter((arg) => arg !== "--check");
  if (!directory || !output) throw new Error("Usage: node tool/build-native-extension.mjs <package-directory> <output.nwx> [--check]");
  const body = buildNativeExtension(resolve(directory));
  const destination = resolve(output);
  if (check) {
    if (!existsSync(destination) || readFileSync(destination, "utf8") !== body) throw new Error(`Stale native extension: ${output}`);
  } else {
    writeFileSync(destination, body);
  }
  console.log(`${check ? "Checked" : "Built"} ${output}`);
}
