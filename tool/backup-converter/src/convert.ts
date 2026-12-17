import type { Sqlite3Static } from "@sqlite.org/sqlite-wasm";
import sodium from "libsodium-wrappers-sumo";
import { check } from "./errors.ts";
import { open, seal, unpack } from "./format.ts";
import { normalizeRows } from "./normalize.ts";

// Do not migrate authority, executable code, queued work or device caches.
// Old monthly budgets were preferences, not part of the 0.31.72 backup.
const excluded = new Set([
  "ext_grants",
  "ext_packages",
  "ext_state",
  "ext_audit",
  "ext_event_clock",
  "ext_pair_grants",
  "ext_import_hook_batches",
  "weight_revisions",
  "scale_drafts",
  "device_auto_record",
  "securities_catalog",
  "finance_budget",
  "finance_daily_bars",
  "finance_market_quotes",
]);

const inventory = {
  transactions: "finance_transactions",
  trades: "finance_trades",
  securities: "finance_securities",
  meals: "meals",
  weights: "weights",
  messages: "assistant_messages",
  memories: "assistant_memory_versions",
  events: "ext_events",
  extensionData: "ext_private_data",
};

function rebuild(sqlite: Sqlite3Static, schema: string, raw: Uint8Array) {
  check(raw.length >= 100 && new TextDecoder().decode(raw.subarray(0, 16)) === "SQLite format 3\0");
  // A VACUUM INTO snapshot may still have WAL flags, but never has sidecars.
  raw[18] = raw[19] = 1;
  const db = new sqlite.oo1.DB(":memory:");
  const { capi, wasm } = sqlite;
  try {
    db.exec(`PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;
      PRAGMA foreign_keys=OFF; ATTACH ':memory:' AS original;`);
    const ptr = wasm.allocFromTypedArray(raw);
    check(
      capi.sqlite3_deserialize(
        db,
        "original",
        ptr,
        raw.length,
        raw.length,
        capi.SQLITE_DESERIALIZE_READONLY | capi.SQLITE_DESERIALIZE_FREEONCLOSE,
      ) === capi.SQLITE_OK,
    );
    check(db.selectValue("PRAGMA original.user_version") === 67, "version");
    check(db.selectValue("PRAGMA original.integrity_check(1)") === "ok");
    db.exec(schema);
    db.exec("BEGIN; DELETE FROM main.assistant_threads");
    // Only destination SQL supplies identifiers. Keep SQLite integers inside SQLite.
    const tables = db.selectValues(`SELECT name FROM main.sqlite_schema
      WHERE type='table' AND name NOT LIKE 'sqlite_%'`);
    for (const table of tables) {
      check(typeof table === "string");
      if (excluded.has(table)) continue;
      check(
        db.selectValue("SELECT type FROM original.sqlite_schema WHERE name=?", [table]) === "table",
      );
      const columns = db
        .selectValues("SELECT name FROM pragma_table_info(?, 'main')", [table])
        .join(",");
      db.exec(`INSERT INTO main.${table} (${columns}) SELECT ${columns} FROM original.${table}`);
    }
    db.exec("COMMIT; DETACH original");
    normalizeRows(db);
    db.exec("DELETE FROM weight_revisions; PRAGMA user_version=1;");
    check(!db.selectArray("PRAGMA foreign_key_check"));
    check(db.selectValue("PRAGMA integrity_check(1)") === "ok");
    check(db.selectValue("SELECT 1 FROM assistant_threads WHERE id='assistant:main'"));
    const counts: Record<string, number> = {};
    for (const [label, table] of Object.entries(inventory)) {
      counts[label] = Number(db.selectValue(`SELECT count(*) FROM ${table}`));
    }
    counts.conversations = Number(
      db.selectValue("SELECT count(DISTINCT thread_id) FROM assistant_thread_segments"),
    );
    db.exec("VACUUM");
    return { database: capi.sqlite3_js_db_export(db), counts };
  } finally {
    db.close();
  }
}

export type Stage = "unlock" | "migrate" | "verify";

export async function convert(
  sqlite: Sqlite3Static,
  schema: string,
  file: Uint8Array,
  passphrase: string,
  progress?: (stage: Stage) => void,
) {
  await sodium.ready;
  const password = new TextEncoder().encode(passphrase);
  let plain, database;
  try {
    progress?.("unlock");
    const previous = file[4] === 3;
    plain = open(file, password, previous ? 3 : 2);
    const { raw, photos, count } = unpack(plain);
    progress?.("migrate");
    if (previous) {
      progress?.("verify");
      return { bytes: seal(raw, photos, password), counts: { photos: count } };
    }
    const migrated = rebuild(sqlite, schema, raw);
    database = migrated.database;
    progress?.("verify");
    const bytes = seal(database, photos, password);
    return { bytes, counts: { ...migrated.counts, photos: count } };
  } finally {
    password.fill(0);
    database?.fill(0);
    plain?.fill(0);
  }
}
