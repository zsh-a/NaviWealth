import assert from "node:assert/strict";
import { test } from "node:test";
import { createHash, generateKeyPairSync, verify } from "node:crypto";
import { readFileSync } from "node:fs";
import { buildCatalog, missingAssets, packageName, releaseCatalog, writeOfflineCatalog } from "../build-extension-store.mjs";
import { inspectPackage } from "../build-native-extension.mjs";

function keyPair() {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  return {
    publicKey,
    encoded: privateKey.export({ format: "der", type: "pkcs8" }).toString("base64"),
    pin: Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url").toString("base64"),
  };
}

test("official listing is generated from all eight optional manifests and pins exact installer bytes", () => {
  const { catalog, packages } = buildCatalog();
  assert.deepEqual(catalog.entries.map((entry) => entry.id).sort(), ["asset-history", "budget-spending", "caffeine", "ccb", "events", "recorded-net-worth", "subs", "supplement-tracker"]);
  assert.deepEqual(catalog.entries.find((entry) => entry.id === "caffeine").dependencies, ["events"]);
  assert.equal(packages.size, 8);
  assert.equal(catalog.format, 2);
  for (const entry of catalog.entries) {
    const bytes = packages.get(entry.package);
    assert.equal(Buffer.from(entry.root, "base64").length, 32);
    const pkg = inspectPackage(bytes, entry.root);
    assert.equal(pkg.manifest.id, entry.id);
    assert.equal(bytes.length, entry.bytes);
    assert.equal(createHash("sha256").update(bytes).digest("hex"), entry.sha256);
    assert.equal(entry.package, packageName(entry.id, entry.version, entry.sha256));
    assert.equal(Object.hasOwn(entry, "script"), false);
  }
  const offline = JSON.parse(readFileSync(new URL("../../extensions/store-offline.json", import.meta.url), "utf8"));
  assert.deepEqual(offline, catalog);
  writeOfflineCatalog(true);
});

test("publication signs exact bytes and fails closed for an absent or mismatched pin", () => {
  const { catalog } = buildCatalog();
  const { publicKey, encoded, pin } = keyPair();
  const envelope = releaseCatalog(catalog, encoded, pin, 12345);
  const payload = Buffer.from(envelope.payload, "base64");
  const signature = Buffer.from(envelope.signature, "base64");
  assert.equal(verify(null, payload, publicKey, signature), true);
  assert.equal(verify(null, Buffer.concat([payload, Buffer.from(" ")]), publicKey, signature), false);
  assert.deepEqual(JSON.parse(payload), { ...catalog, issued_at: 12345 });
  assert.throws(() => releaseCatalog(catalog, encoded, keyPair().pin, 12345), /does not match/);
  assert.throws(() => releaseCatalog(catalog, encoded, "", 12345), /PUBLIC_KEY/);
  assert.throws(() => releaseCatalog(catalog, "", pin, 12345), /SIGNING_KEY/);
  assert.throws(() => releaseCatalog(catalog, encoded, pin, 0), /timestamp/);
});

test("publisher rejects same-version digest changes and retains old immutable assets", () => {
  const old = packageName("events", "1.0.0", "a".repeat(64));
  const current = packageName("events", "2.0.0", "b".repeat(64));
  const conflicting = packageName("events", "2.0.0", "c".repeat(64));
  assert.deepEqual(missingAssets([current], [old, "catalog.json"]), [current]);
  assert.deepEqual(missingAssets([current], [old, current, "catalog.json"]), []);
  assert.throws(() => missingAssets([conflicting], [old, current]), /immutable/);
  assert.throws(() => missingAssets([current], [old, current, conflicting]), /Conflicting published revision/);
  const beta = packageName("events", "2.0.0-beta.1", "d".repeat(64));
  assert.deepEqual(missingAssets([current], [old, beta]), [current]);
});
