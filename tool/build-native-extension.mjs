#!/usr/bin/env node
// Compile a native NSH named module and sign it with the standard nsh-package crate.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const app = join(repo, "apps/nsh-client");
const manifestPath = join(repo, "crates/navi-extensions/Cargo.toml");
const binaryName = "navi-extension-package";
let packer;

/** Use Cargo's own artifact path, including an explicitly configured target directory. */
function packageCommand(...args) {
  if (!packer) {
    const messages = execFileSync("cargo", ["build", "--manifest-path", manifestPath, "--locked", "--bin", binaryName, "--message-format=json-render-diagnostics"], {
      cwd: repo,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "inherit"],
      maxBuffer: 16 * 1024 * 1024,
    });
    packer = messages.trim().split("\n").map(line => JSON.parse(line)).find(message =>
      message.reason === "compiler-artifact" && message.target.name === binaryName && message.executable,
    )?.executable;
    if (!packer) throw new Error(`Cargo did not produce ${binaryName}`);
  }
  return execFileSync(packer, args, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], maxBuffer: 1024 * 1024 });
}

function withScratch(callback) {
  const work = mkdtempSync(join(tmpdir(), "navi-extension-sign-"));
  try {
    return callback(work);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

/** The public native exports required by the declared capabilities. */
export function nativeExports(manifest) {
  const exports = [];
  if (manifest.slots.includes("extension-page")) exports.push("Page");
  if (manifest.slots.some(slot => ["today-cards", "review-sections", "account-details", "holding-details", "record-details", "settings"].includes(slot))) exports.push("Contribution");
  if (manifest.importer) exports.push("parseStatement");
  if (manifest.statement_enricher) exports.push("enrichStatement");
  if ((manifest.permissions ?? []).includes("publish-facts") && manifest.slots.some(slot => ["today-cards", "review-sections"].includes(slot))) exports.push("readFacts");
  if (manifest.slots.includes("today-suggestions")) exports.push("readSuggestions");
  if (manifest.import_committed) exports.push("onImportCommitted");
  if (manifest.tools?.length) exports.push("assistantTool");
  if (manifest.subscriptions?.length) exports.push("onForegroundEvent");
  if (manifest.services?.length) exports.push("callService");
  if (manifest.integration) exports.push("integrationTask");
  return exports;
}

/** A compiled named module, not an installer or a root app. */
export function buildNativeExtension(directory) {
  const manifest = JSON.parse(readFileSync(join(directory, "manifest.json"), "utf8"));
  const entries = ["src/page.tsx", "src/contribution.tsx", "src/handlers.ts", "src/index.ts", "src/index.tsx"].filter(entry => existsSync(join(directory, entry)));
  const exports = nativeExports(manifest);
  if (!exports.length && !entries.length) return { manifest, script: "" };
  if (entries.length !== 1) throw new Error("Declare exactly one native source entry");
  if (!exports.length) throw new Error("Native package needs a component or handler export");

  const scratch = join(app, ".nsh");
  mkdirSync(scratch, { recursive: true });
  const work = mkdtempSync(join(scratch, "native-extension-"));
  try {
    // NSH's split compiler emits the named component module without an app
    // bootstrap or mount(). Runtime imports are resolved by the installed host.
    const specifier = relative(work, join(directory, entries[0])).replaceAll("\\", "/");
    writeFileSync(join(work, "Page.ts"), `export { ${exports.join(", ")} } from ${JSON.stringify(specifier.startsWith(".") ? specifier : `./${specifier}`)};\n`);
    writeFileSync(join(work, "Entry.ts"), 'export const load = () => import("./Page");\n');
    const out = join(work, "out");
    execFileSync("nsh", ["build", join(work, "Entry.ts"), "--split", "--release", "--out", out], { cwd: app, stdio: "inherit" });
    const chunks = readdirSync(out).filter(name => name.endsWith(".js") && name !== "bundle.js");
    if (chunks.length !== 1 || chunks[0] !== "Page.js") throw new Error("Native component package must compile to a single Page.js module");
    const script = readFileSync(join(out, "Page.js"), "utf8");
    if (!script.trim() || Buffer.byteLength(script) > 128 * 1024) throw new Error(`Native module must contain 1–128 KB of source (${directory}: ${(Buffer.byteLength(script) / 1024).toFixed(1)} KB)`);
    return { manifest, script };
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

/** Inspect only bytes verified by the standard NSH package trust implementation. */
export function inspectPackage(bytes, root) {
  return inspectSigned(bytes, root, "inspect");
}

function inspectSigned(bytes, root, command) {
  return withScratch(work => {
    const file = join(work, "module.nshpkg");
    const publicKey = join(work, "root.pub");
    writeFileSync(file, bytes);
    writeFileSync(publicKey, root);
    return JSON.parse(packageCommand(command, file, publicKey));
  });
}

/** Compare signed content, retaining unchanged installer and root verbatim. */
export function checkPackage(expected, bytes, root, label, check, immutableRevision = true) {
  if (bytes && root) {
    // A prior revision may contain retired capability declarations. Inspect
    // its authenticated identity/contents for version immutability without
    // granting runtime compatibility. Unchanged packages still require the
    // full current host contract.
    const actual = inspectSigned(bytes, root, "inspect-revision");
    if (isDeepStrictEqual(actual, expected)) {
      inspectPackage(bytes, root);
      return true;
    }
    // Signing time and ephemeral keys are not build inputs. A changed released
    // revision, however, must have a new version before it can be signed again.
    if (!check && immutableRevision && actual.manifest.version === expected.manifest.version) {
      throw new Error(`${label}: module or manifest changed; bump the extension version before signing`);
    }
  } else if (bytes || root) {
    throw new Error(`${label}: installer and its public root must both exist`);
  }
  if (check) throw new Error(`${label}: generated signed package is missing or stale`);
  return false;
}

/** Sign one exact compiled module using freshly generated, temporary private keys. */
export function signPackage(module) {
  return withScratch(work => {
    const keys = join(work, "keys");
    const manifest = join(work, "manifest.json");
    const script = join(work, "module.js");
    const output = join(work, "module.nshpkg");
    writeFileSync(manifest, JSON.stringify(module.manifest));
    writeFileSync(script, module.script);
    packageCommand("keygen", keys);
    packageCommand("pack", manifest, script, keys, output);
    return { bytes: readFileSync(output), root: readFileSync(join(keys, "root.pub"), "utf8").trim() };
  });
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const check = args.includes("--check");
  const [directory, output] = args.filter(arg => arg !== "--check");
  if (!directory || !output?.endsWith(".nshpkg")) throw new Error("Usage: node tool/build-native-extension.mjs <package-directory> <output.nshpkg> [--check]");
  const expected = buildNativeExtension(resolve(directory));
  const destination = resolve(output);
  const publicKey = `${destination}.pub`;
  const existing = existsSync(destination) ? readFileSync(destination) : null;
  const root = existsSync(publicKey) ? readFileSync(publicKey, "utf8").trim() : null;
  const fresh = checkPackage(expected, existing, root, output, check);
  if (!fresh) {
    const signed = signPackage(expected);
    writeFileSync(destination, signed.bytes);
    writeFileSync(publicKey, `${signed.root}\n`);
  }
  console.log(`${fresh ? "Checked" : "Built"} ${output}`);
}
