import { parse, stringify } from "lossless-json";
import type { Database, SqlValue } from "@sqlite.org/sqlite-wasm";
import { check } from "./errors.ts";

type Row = Record<string, unknown>;

function object(value: unknown): Row {
  check(value !== null && typeof value === "object" && !Array.isArray(value));
  return value as Row;
}

function list(value: unknown): unknown[] {
  if (value === undefined) return [];
  check(Array.isArray(value));
  return value;
}

// Do not round opaque 64-bit identifiers or amounts in a rewritten JSON row.
function read(text: SqlValue) {
  check(typeof text === "string");
  return object(
    parse(text, null, (literal) => {
      const number = Number(literal);
      if (!Number.isSafeInteger(number) && /^-?\d+$/.test(literal)) return BigInt(literal);
      check(Number.isFinite(number));
      return number;
    }),
  );
}

const algorithms = new Map([
  ["afu_wl_scale27_bia_v1", "segal_bia_v1"],
  ["afu_wl_scale27_wu2015_ffm_v1", "wu2015_ffm_v1"],
  ["afu_wl_scale27_sun2003_ffm_tbw_v1", "sun2003_ffm_tbw_v1"],
]);

export function normalizeMeasurement(preview: Row) {
  if (!("source" in preview))
    preview.source = { extension: "local-measurement", version: "legacy" };
  const reading = object(preview.measurement);
  check(typeof reading.algorithm_version === "string", "scale");
  const algorithm = algorithms.get(reading.algorithm_version);
  const raw = list(reading.raw_impedances);
  delete reading.raw_impedances;
  if (!algorithm) {
    check(!raw.length, "scale");
    return;
  }
  const grams = reading.weight_grams;
  check(
    typeof grams === "number" &&
      grams > 0 &&
      grams <= 0x3ffff &&
      raw.length <= 5 &&
      raw.every((v) => typeof v === "number" && Number.isInteger(v) && v >= 0 && v <= 65535),
    "scale",
  );
  let resistance = Number(raw.length === 5 ? raw[4] : raw[0]);
  if (raw.length < 5 && resistance >= 1500) {
    const ohms = (resistance - 1000 - (grams / 1000) * 4) / 6;
    resistance = Math.floor(ohms * 100 + 0.5) / 100;
  }
  const expected = resistance >= 100 && resistance <= 1500 ? resistance : null;
  check((reading.resistance_ohm ?? null) === expected, "scale");
  reading.algorithm_version = algorithm;
}

export function normalizeCapture(draft: Row) {
  check(!draft.legacy_meal && !draft.question, "draft");
  delete draft.legacy_meal;
  delete draft.question;
  const primary = draft.photo;
  delete draft.photo;
  const turns = list(draft.transcript);
  if (primary && !turns.length) {
    const attachments = list(draft.attachments);
    if (!attachments.includes(primary)) attachments.unshift(primary);
    draft.attachments = attachments;
  }
  for (const turn of turns) {
    const value = object(turn);
    if (!("Owner" in value)) continue;
    const owner = object(value.Owner);
    if (owner.photo && !list(owner.images).length) {
      check(primary, "draft");
      owner.images = [primary];
    }
    delete owner.photo;
  }
  for (const record of list(draft.records)) {
    const value = object(record);
    if ("Meal" in value) {
      const meal = object(value.Meal);
      const source = meal.source_image;
      check(source != null && source !== "Legacy", "draft");
      if (source !== "None") meal.images = [object(source).Number];
      delete meal.source_image;
    }
  }
}

export function normalizePlan(plan: Row) {
  for (const [old, key] of [
    ["drill_down", "links"],
    ["basis", "checkpoints"],
  ]) {
    if (!(old in plan)) continue;
    check(!(key in plan), "plan");
    plan[key] = plan[old];
    delete plan[old];
  }
  if (typeof plan.links === "boolean") {
    plan.links = plan.links ? [{ from: "category", step: "merchant", when: "top" }] : [];
  }
  if (!("links" in plan)) plan.links = [];
  const basis = plan.checkpoints;
  if (basis == null) plan.checkpoints = [];
  else if (!Array.isArray(basis)) {
    const entry = object(basis);
    check(
      "revision" in entry && Object.keys(entry).every((k) => k === "category" || k === "revision"),
      "plan",
    );
    plan.checkpoints = [
      {
        source: "category",
        leader: entry.category == null ? null : { Category: entry.category },
        revision: entry.revision,
      },
    ];
  }
  check(Array.isArray(plan.links) && Array.isArray(plan.checkpoints), "plan");
}

export function normalizeRows(db: Database) {
  const composers = db.selectArrays(`SELECT session_id, body FROM assistant_composers
    WHERE json_type(body, '$.workspace.muted_until') IS NOT NULL
       OR json_type(body, '$.workspace.plan') IS NOT NULL
       OR json_array_length(body, '$.workspace.routines') > 0`);
  for (const [session, body] of composers) {
    const composer = read(body);
    const workspace = object(composer.workspace);
    delete workspace.muted_until;
    if (workspace.plan != null) normalizePlan(object(workspace.plan));
    for (const routine of list(workspace.routines)) normalizePlan(object(routine));
    const current = stringify(composer)!;
    if (body === current) continue;
    // Session limits count UTF-8 bytes, not JS characters.
    db.exec({
      sql: `UPDATE assistant_sessions SET stored_bytes = stored_bytes +
      length(cast(? as blob)) - length(cast(? as blob)) WHERE id=?`,
      bind: [current, body, session],
    });
    db.exec({
      sql: "UPDATE assistant_composers SET body=? WHERE session_id=?",
      bind: [current, session],
    });
  }
  for (const [day, body] of db.selectArrays("SELECT day, body FROM scale_measurements")) {
    const saved = read(body);
    normalizeMeasurement(object(saved.preview));
    db.exec({
      sql: "UPDATE scale_measurements SET body=? WHERE day=?",
      bind: [stringify(saved)!, day],
    });
  }
  for (const [id, body] of db.selectArrays("SELECT id, body FROM capture_drafts")) {
    const draft = read(body);
    normalizeCapture(draft);
    db.exec({ sql: "UPDATE capture_drafts SET body=? WHERE id=?", bind: [stringify(draft)!, id] });
  }
  check(
    !db.selectValue(`SELECT 1 FROM assistant_proposals
    WHERE json_extract(body, '$.kind.kind') IN ('extension','capture','records')`),
    "proposal",
  );
  for (const [body] of db.selectArrays("SELECT body FROM finance_import_drafts")) {
    const draft = read(body);
    check(draft.parsed && !draft.text && Object.keys(object(draft.parsed)).length, "statement");
  }
  db.exec("UPDATE finance_import_drafts SET body=json_remove(body,'$.text')");
}
