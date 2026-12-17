import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import init from "@sqlite.org/sqlite-wasm";
import sodium from "libsodium-wrappers-sumo";
import { convert } from "../src/convert.ts";
import { open, unpack } from "../src/format.ts";
import {
  normalizeCapture,
  normalizeMeasurement,
  normalizePlan,
  normalizeRows,
} from "../src/normalize.ts";
import { root, schema } from "../src/schema.ts";

const sqlite = await init();
await sodium.ready;
const original = readFileSync(root + "tool/tests/fixtures/synthetic-0.31.72.nwbk");
const password = "synthetic baseline";
const key = new TextEncoder().encode(password);

test("rejects invalid or unauthenticated NWBK 2 files", async () => {
  const changed = Uint8Array.from(original);
  changed[changed.length - 1] ^= 1;
  await assert.rejects(convert(sqlite, schema, original, "wrong"), { message: "auth" });
  await assert.rejects(convert(sqlite, schema, changed, password), { message: "auth" });
  await assert.rejects(convert(sqlite, schema, new Uint8Array(1), password), {
    message: "version",
  });
});

test("preserves all photo bytes, authenticates output and uses fresh randomness", async () => {
  const before = unpack(open(original, key, 2));
  const first = await convert(sqlite, schema, original, password);
  const second = await convert(sqlite, schema, original, password);
  assert.notDeepEqual(first.bytes, second.bytes);
  const after = unpack(open(first.bytes, key, 4));
  assert.deepEqual(after.photos, before.photos);
  assert.equal(first.counts.photos, 3);
  await assert.rejects(convert(sqlite, schema, first.bytes, password), { message: "current" });
  const invalid = open(original, key, 2);
  invalid[8 + before.raw.length + 6] = 47;
  assert.throws(() => unpack(invalid), { message: "corrupt" });
  assert.throws(() => unpack(invalid.subarray(0, 8 + before.raw.length)), { message: "corrupt" });
});

test("rewraps authenticated NWBK 3 without re-migrating the database or photos", async () => {
  const migrated = await convert(sqlite, schema, original, password);
  const payload = open(migrated.bytes, key, 4);
  const salt = sodium.randombytes_buf(16);
  const nonce = sodium.randombytes_buf(24);
  const header = Buffer.from(JSON.stringify({
    kdf: "argon2id", memory_kib: 32768, passes: 3, lanes: 1, schema: 1,
    salt: Buffer.from(salt).toString("base64"),
    nonce: Buffer.from(nonce).toString("base64"),
    created_at_ms: Date.now(),
  }));
  const prefix = Buffer.from("NWBK\x03");
  const length = Buffer.alloc(4);
  length.writeUInt32LE(header.length);
  const secret = sodium.crypto_pwhash(32, key, salt, 3, 32 * 1024 * 1024, sodium.crypto_pwhash_ALG_ARGON2ID13);
  const body = sodium.crypto_aead_xchacha20poly1305_ietf_encrypt(
    payload, Buffer.concat([prefix, header]), null, nonce, secret,
  );
  const previous = Buffer.concat([prefix, length, header, body]);
  const result = await convert(sqlite, schema, previous, password);
  assert.deepEqual(open(result.bytes, key, 4), payload);
  assert.equal(result.counts.photos, 3);
  previous[previous.length - 1] ^= 1;
  await assert.rejects(convert(sqlite, schema, previous, password), { message: "auth" });
});

test("raw scale evidence must agree with normalized ohms", () => {
  const measurement = {
    weight_grams: 58050,
    raw_impedances: [517, 472],
    resistance_ohm: 517,
    algorithm_version: "afu_wl_scale27_bia_v1",
  };
  assert.throws(
    () => normalizeMeasurement({ measurement: { ...measurement, resistance_ohm: 518 } }),
    { message: "scale" },
  );
  const preview = { measurement };
  normalizeMeasurement(preview);
  assert.deepEqual(preview, {
    source: { extension: "local-measurement", version: "legacy" },
    measurement: { weight_grams: 58050, resistance_ohm: 517, algorithm_version: "segal_bia_v1" },
  });
});

test("sent photos never return to the composer", () => {
  const draft = {
    photo: "meal.jpg",
    attachments: ["label.png"],
    transcript: [{ Owner: { photo: true, text: "lunch" } }],
  };
  normalizeCapture(draft);
  assert.deepEqual(draft, {
    attachments: ["label.png"],
    transcript: [{ Owner: { images: ["meal.jpg"], text: "lunch" } }],
  });
  assert.throws(() => normalizeCapture({ legacy_meal: { id: "unconfirmed" } }), {
    message: "draft",
  });
});

test("retired preferences, plan and routines preserve exact IDs and UTF-8 accounting", (t) => {
  const db = new sqlite.oo1.DB(":memory:");
  t.after(() => db.close());
  db.exec(schema);
  const old = JSON.stringify({
    text: "散步",
    workspace: {
      muted_until: "2026-10-01",
      plan: {
        done: 1,
        drill_down: true,
        basis: { category: "支出:餐饮", revision: Array(32).fill(7) },
      },
      routines: [{ drill_down: false, basis: null }],
    },
  }).replace('"散步"', '"散步","ref":9007199254740993');
  db.exec({
    sql: "INSERT INTO assistant_sessions VALUES('topic',1,1,'title','idle',?)",
    bind: [Buffer.byteLength(old) + 10],
  });
  db.exec({ sql: "INSERT INTO assistant_composers VALUES('topic',?)", bind: [old] });
  normalizeRows(db);
  const body = String(db.selectValue("SELECT body FROM assistant_composers"));
  assert.match(body, /"ref":9007199254740993/);
  assert.deepEqual(JSON.parse(body).workspace, {
    plan: {
      done: 1,
      links: [{ from: "category", step: "merchant", when: "top" }],
      checkpoints: [
        { source: "category", leader: { Category: "支出:餐饮" }, revision: Array(32).fill(7) },
      ],
    },
    routines: [{ links: [], checkpoints: [] }],
  });
  assert.equal(
    db.selectValue("SELECT stored_bytes FROM assistant_sessions"),
    Buffer.byteLength(body) + 10,
  );
  assert.throws(() => normalizePlan({ links: [], drill_down: true }), { message: "plan" });
});

test("legacy proposals and unparsed statements require owner resolution", (t) => {
  const db = new sqlite.oo1.DB(":memory:");
  t.after(() => db.close());
  db.exec("PRAGMA foreign_keys=OFF");
  db.exec(schema);
  for (const kind of ["capture", "records", "extension"]) {
    db.exec({
      sql: "INSERT INTO assistant_proposals VALUES('topic',0,?)",
      bind: [JSON.stringify({ kind: { kind } })],
    });
    assert.throws(() => normalizeRows(db), { message: "proposal" });
    db.exec("DELETE FROM assistant_proposals");
  }
  db.exec({ sql: "INSERT INTO finance_import_drafts VALUES(1,?)", bind: ['{"text":"unparsed"}'] });
  assert.throws(() => normalizeRows(db), { message: "statement" });
});
