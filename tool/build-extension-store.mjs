#!/usr/bin/env node
// Build the offline listing and the independently signed official Store release.
import { createHash, createPrivateKey, createPublicKey, sign } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { inspectPackage } from "./build-native-extension.mjs";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const MAX_CATALOG_BYTES = 64 * 1024;
const MAX_PACKAGE_BYTES = 256 * 1024;
const VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/;
const icons = new Set(["calendar", "watch", "scale", "wallet", "heart", "receipt", "chart", "chip"]);
const categories = new Set(["finance", "health", "life", "import"]);
const core = new Set(["today-overview", "records-overview", "asset-overview", "review-overview", "valuation-maintenance", "statement-importers"]);

const json = (value) => `${JSON.stringify(value, null, 2)}\n`;
const readJson = (file) => JSON.parse(readFileSync(file, "utf8"));
const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const validVersion = (value) => typeof value === "string" && value.length <= 40 && VERSION.test(value);
const validId = (value) => typeof value === "string" && /^[a-z0-9-]{1,40}$/.test(value);
const validText = (value, limit) => typeof value === "string" && value.trim().length > 0 && [...value].length <= limit && !/[\u0000-\u001f\u007f-\u009f]/u.test(value);
export const packageName = (id, version, hash) => `${id}-${version.replaceAll("+", "_")}-${hash}.nshpkg`;

function validateDependencies(entries) {
  const visiting = new Set();
  const visited = new Set();
  const byId = new Map(entries.map((entry) => [entry.id, entry]));
  function visit(id) {
    if (core.has(id) || visited.has(id)) return;
    if (visiting.has(id)) throw new Error(`Store dependency cycle at ${id}`);
    const entry = byId.get(id);
    if (!entry) throw new Error(`Store dependency is not distributed: ${id}`);
    visiting.add(id);
    for (const dep of entry.dependencies) visit(dep);
    visiting.delete(id);
    visited.add(id);
  }
  for (const entry of entries) visit(entry.id);
}

export function buildCatalog(root = repo) {
  const source = join(root, "extensions");
  const artifacts = join(root, "crates/navi-extensions/examples");
  const roots = readJson(join(artifacts, "roots.json"));
  const metadata = readJson(join(source, "store-metadata.json"));
  const directories = readdirSync(source, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(source, entry.name, "manifest.json")))
    .map((entry) => entry.name)
    .sort();
  const entries = [];
  const packages = new Map();
  const ids = new Set();
  for (const dir of directories) {
    const manifest = readJson(join(source, dir, "manifest.json"));
    if (!validId(manifest.id) || ids.has(manifest.id)) throw new Error(`Invalid or duplicate package identity: ${dir}`);
    ids.add(manifest.id);
    const listing = metadata[dir];
    if (core.has(manifest.id)) {
      if (listing) throw new Error(`Core package belongs in the app, not the Store: ${dir}`);
      continue;
    }
    if (!listing) throw new Error(`Optional package needs Store metadata: ${dir}`);
    const { icon, keywords } = listing.display ?? {};
    if (!icons.has(icon) || !Array.isArray(keywords) || keywords.length > 16 ||
        !keywords.every(word => validText(word, 32)) ||
        !categories.has(listing.category) || !validText(listing.description_en, 240) ||
        !validText(listing.description_zh, 240) || !validVersion(listing.min_app_version) ||
        !validText(manifest.name, 40) || !validVersion(manifest.version) || !/^\d{1,5}$/.test(manifest.api)) {
      throw new Error(`Invalid Store metadata: ${dir}`);
    }
    const bytes = readFileSync(join(artifacts, `${dir}.nshpkg`));
    const publicKey = roots[dir];
    if (bytes.length > MAX_PACKAGE_BYTES || base64Bytes(publicKey, `${dir} root`).length !== 32) throw new Error(`Invalid Store package: ${dir}`);
    const installer = inspectPackage(bytes, publicKey);
    assert.deepEqual(installer.manifest, manifest, `Installer manifest is stale: ${dir}`);
    const sha256 = digest(bytes);
    const dependencies = (manifest.dependencies ?? []).map((dep) => dep.provider).sort();
    if (dependencies.length > 8 || dependencies.some((id) => !validId(id) || id === manifest.id) || new Set(dependencies).size !== dependencies.length) {
      throw new Error(`Invalid Store dependencies: ${dir}`);
    }
    const name = packageName(manifest.id, manifest.version, sha256);
    entries.push({
      id: manifest.id,
      name: manifest.name,
      category: listing.category,
      display: { icon, keywords },
      description_en: listing.description_en,
      description_zh: listing.description_zh,
      version: manifest.version,
      api: manifest.api,
      min_app_version: listing.min_app_version,
      dependencies,
      package: name,
      root: publicKey,
      bytes: bytes.length,
      sha256,
    });
    packages.set(name, bytes);
  }
  for (const dir of Object.keys(metadata)) {
    if (!directories.includes(dir)) throw new Error(`Store metadata has no source package: ${dir}`);
  }
  if (entries.length === 0 || entries.length > 64) throw new Error("Store catalog must contain 1–64 entries");
  validateDependencies(entries);
  const catalog = { format: 3, issued_at: 0, entries };
  if (Buffer.byteLength(json(catalog)) > MAX_CATALOG_BYTES) throw new Error("Store catalog over 64 KiB");
  return { catalog, packages };
}

function base64Bytes(value, field) {
  if (typeof value !== "string" || !value || !/^[A-Za-z0-9+/]+={0,2}$/.test(value)) {
    throw new Error(`${field} is required as standard base64`);
  }
  const bytes = Buffer.from(value, "base64");
  if (bytes.toString("base64") !== value) throw new Error(`${field} must be canonical base64`);
  return bytes;
}

export function releaseCatalog(catalog, privateDer, publicPin, issuedAt) {
  if (!Number.isSafeInteger(issuedAt) || issuedAt <= 0) throw new Error("Invalid Store publication timestamp");
  const pin = base64Bytes(publicPin, "EXTENSION_STORE_PUBLIC_KEY");
  if (pin.length !== 32) throw new Error("Store public key must contain 32 Ed25519 bytes");
  let key;
  try {
    key = createPrivateKey({ key: base64Bytes(privateDer, "EXTENSION_STORE_SIGNING_KEY"), format: "der", type: "pkcs8" });
  } catch {
    // Never print the private input or underlying parser diagnostics.
    throw new Error("EXTENSION_STORE_SIGNING_KEY must be a base64 PKCS#8 Ed25519 private key");
  }
  if (key.asymmetricKeyType !== "ed25519") throw new Error("Store signing key must be Ed25519");
  const actual = Buffer.from(createPublicKey(key).export({ format: "jwk" }).x, "base64url");
  if (!actual.equals(pin)) throw new Error("Store signing key does not match the pinned public key");
  const payload = Buffer.from(json({ ...catalog, issued_at: issuedAt }));
  if (payload.length > MAX_CATALOG_BYTES) throw new Error("Store catalog over 64 KiB");
  return { payload: payload.toString("base64"), signature: sign(null, payload, key).toString("base64") };
}

/** Compare version namespaces, not just content-addressed file names, before
 * publishing. Older immutable packages stay available to cached catalogs. */
export function missingAssets(candidateNames, existingNames) {
  const names = new Set(existingNames);
  const namespace = (name) => name.match(/^(.+)-[0-9a-f]{64}\.nshpkg$/)?.[1];
  const published = new Map();
  for (const name of existingNames) {
    const key = namespace(name);
    if (!key) continue;
    if (published.has(key) && published.get(key) !== name) throw new Error(`Conflicting published revision: ${key}`);
    published.set(key, name);
  }
  return candidateNames.filter((name) => {
    const key = namespace(name);
    if (!key) throw new Error("Invalid Store asset name");
    if (published.has(key) && published.get(key) !== name) {
      throw new Error(`Store revision is immutable: ${key}; bump the extension version`);
    }
    return !names.has(name);
  });
}

export function writeOfflineCatalog(check = false, root = repo) {
  const { catalog } = buildCatalog(root);
  const file = join(root, "extensions/store-offline.json");
  const expected = json(catalog);
  const current = existsSync(file) ? readFileSync(file, "utf8") : null;
  if (check && current !== expected) {
    throw new Error("Offline Store catalog is stale; run the extension build");
  }
  if (!check && current !== expected) writeFileSync(file, expected);
  console.log(`${check ? "Checked" : "Built"} offline Store catalog (${catalog.entries.length} entries)`);
}

function main(args) {
  if (args.length === 0 || (args.length === 1 && args[0] === "--check")) {
    writeOfflineCatalog(args[0] === "--check");
  } else if (args.length === 2 && args[0] === "--publish-dir") {
    const { catalog, packages } = buildCatalog();
    const signed = releaseCatalog(catalog, process.env.EXTENSION_STORE_SIGNING_KEY, process.env.EXTENSION_STORE_PUBLIC_KEY, Date.now());
    const out = resolve(args[1]);
    if (existsSync(out) && readdirSync(out).length !== 0) throw new Error("Store publication directory must be empty");
    mkdirSync(out, { recursive: true });
    for (const [name, bytes] of packages) writeFileSync(join(out, name), bytes, { flag: "wx" });
    writeFileSync(join(out, "catalog.json"), json(signed), { flag: "wx" });
    console.log(`Prepared signed Store release (${catalog.entries.length} packages)`);
  } else {
    throw new Error("Usage: node tool/build-extension-store.mjs [--check | --publish-dir <directory>]");
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
