import assert from "node:assert/strict";
import test from "node:test";
import {
  mergeFeed,
  mergeSpans,
  planChunks,
  rangeCovered,
  readState,
  runIntegration,
  uncovered,
} from "../src/protocol.ts";

const today = "2026-11-13";
const now_ms = Date.parse(`${today}T12:00:00Z`);
const input = (task, state = {}, command = {}) => ({
  ticket: "test-owner-ticket",
  task,
  input: command,
  today,
  now_ms,
  state,
  connected: task !== "connect",
});
const response = (status, body) => ({ status, body: typeof body === "string" ? body : JSON.stringify(body) });
const ok = (body) => response(200, body);

function fixtureTransport(route) {
  const calls = [], patches = [], pauses = [];
  const transport = {
    async fetch(request) {
      calls.push(structuredClone(request));
      return route(request, calls.length);
    },
    async publish(patch) {
      patches.push(structuredClone(patch));
    },
    async pause(ms) {
      pauses.push(ms);
    },
  };
  return { transport, calls, patches, pauses };
}
function bodyFor(request) {
  if (request.url.includes("dailysummaries")) {
    return ok({ data: [{ calendarDate: today, movement: { steps: { value: 13794 } }, calories: { burnedTotal: 2314, burnedActive: 546, burnedResting: 1768 } }] });
  }
  if (request.url.includes("sleep-service")) {
    return ok([{ calendarDate: today, sleepTimeSeconds: 27120, sleepScores: { overall: { value: 89 } } }]);
  }
  return ok({ hrvSummaries: [{ calendarDate: today, lastNightAvg: 75, status: "BALANCED" }] });
}

// Parity with the previous Rust parser, plus explicit date/sanitization checks
// at the new provider-to-native observation boundary.
test("three Garmin feeds merge measured fields and retain exact reported values", () => {
  const days = new Map();
  const range = { from: "2026-11-10", to: today };
  mergeFeed(days, "daily", JSON.stringify({ data: [
    { calendarDate: "2026-11-10", calories: { burnedTotal: 2100, burnedActive: 500, burnedResting: 1601 } },
    { calendarDate: "2026-11-11", calories: { burnedTotal: null, burnedActive: 0, burnedResting: 1600 } },
    { calendarDate: "2026-11-12", heartRate: { restingValue: 44 }, bodyBattery: { maxValue: 76 }, stress: { avgLevel: 25 }, movement: { steps: { value: 8614 } } },
    { calendarDate: today, heartRate: { restingValue: -1 }, stress: { avgLevel: -1 }, movement: { steps: { value: 13794 } }, calories: { burnedTotal: 0, burnedActive: -1 } },
    { calendarDate: "2026-11-14", movement: { steps: { value: 8888 } } },
    { calendarDate: "2026-02-30", heartRate: { restingValue: 50 } },
  ] }), range);
  mergeFeed(days, "sleep", JSON.stringify([
    { calendarDate: today, sleepTimeSeconds: 27120, sleepScores: { overall: { value: 89 } } },
    { calendarDate: "2026-11-11", sleepTimeSeconds: 0 },
  ]), range);
  mergeFeed(days, "hrv", JSON.stringify({ hrvSummaries: [{ calendarDate: today, lastNightAvg: 75, status: "LOW" }] }), range);
  assert.deepEqual([...days.values()], [
    { day: "2026-11-10", burned_kcal: 2100, active_burned_kcal: 500, resting_burned_kcal: 1601 },
    { day: "2026-11-11", active_burned_kcal: 0, resting_burned_kcal: 1600 },
    { day: "2026-11-12", resting_hr: 44, body_battery_high: 76, steps: 8614, stress_avg: 25 },
    { day: today, steps: 13794, burned_kcal: 0, sleep_seconds: 27120, sleep_score: 89, hrv_ms: 75, hrv_status: "LOW" },
  ]);
  assert.throws(() => mergeFeed(days, "daily", "<html>", range), /daily-format/);
  assert.throws(() => mergeFeed(days, "hrv", "{}", range), /hrv-format/);
});

test("connect tries China first and remembers the successful region, never a secret or bearer", async () => {
  const local = fixtureTransport(() => ok("aaa.bbb.ccc\n"));
  assert.deepEqual(await runIntegration(input("connect"), local.transport), { ok: true });
  assert.equal(local.calls.length, 1);
  assert.ok(local.calls[0].url.startsWith("https://personal.connectapi.garmin.cn/"));
  assert.deepEqual(local.patches, [{ state: { region: "china" } }]);
  const { transport, calls, patches } = fixtureTransport((request) => request.url.includes("garmin.cn") ? response(404, "missing") : ok("aaa.bbb.ccc\n"));
  assert.deepEqual(await runIntegration(input("connect"), transport), { ok: true });
  assert.equal(calls.length, 2);
  assert.ok(calls[0].url.startsWith("https://personal.connectapi.garmin.cn/"));
  assert.ok(calls[1].url.startsWith("https://personal.connectapi.garmin.com/"));
  assert.ok(calls.every((request) => request.method === "POST" && request.accept === "any" && request.auth.kind === "credential" && request.auth.prefix === "ApiKey "));
  assert.deepEqual(patches, [{ state: { region: "global" } }]);
  const resume = fixtureTransport((request) => request.method === "POST" ? ok("aaa.bbb.ccc") : bodyFor(request));
  assert.deepEqual(await runIntegration(input("foreground", patches[0].state), resume.transport), { ok: true });
  assert.ok(resume.calls.every((request) => request.url.startsWith("https://personal.connectapi.garmin.com/")));
  const limited = fixtureTransport(() => response(429, ""));
  assert.equal((await runIntegration(input("connect"), limited.transport)).message, "rate-limited");
  assert.equal(limited.calls.length, 1);
  const rejected = fixtureTransport(() => response(404, "missing"));
  assert.deepEqual(await runIntegration(input("connect"), rejected.transport), { ok: false, message: "key-rejected" });
  assert.equal(rejected.patches.length, 0);
});

test("foreground transfers a single thirty-day chunk and does not fetch while fresh", async () => {
  const { transport, calls, patches } = fixtureTransport((request) => request.method === "POST" ? ok("aaa.bbb.ccc") : bodyFor(request));
  assert.deepEqual(await runIntegration(input("foreground", { region: "china" }), transport), { ok: true });
  assert.equal(calls.length, 4);
  assert.ok(calls.slice(1).every((request) => request.accept === "json" && request.auth.kind === "bearer" && request.auth.token === "aaa.bbb.ccc"));
  const patch = patches[1];
  assert.deepEqual(patch.coverage, { from: "2026-10-15", to: today });
  assert.deepEqual(patch.observations, [{ day: today, steps: 13794, burned_kcal: 2314, active_burned_kcal: 546, resting_burned_kcal: 1768, sleep_seconds: 27120, sleep_score: 89, hrv_ms: 75, hrv_status: "BALANCED" }]);
  assert.equal(patch.state.energy_history_synced, true);
  assert.equal(patch.state.last_sync_ms, now_ms);
  assert.equal(patch.state.latest_day, today);
  assert.ok(rangeCovered({ from: "2026-10-15", to: today }, today, patch.state));
  assert.ok(!rangeCovered({ from: "2026-10-14", to: today }, today, patch.state));
  assert.ok(!JSON.stringify(patches).includes("aaa.bbb.ccc"));
  const quiet = fixtureTransport(() => { throw new Error("unexpected network request"); });
  assert.deepEqual(await runIntegration(input("foreground", patch.state), quiet.transport), { ok: true });
  assert.equal(quiet.calls.length, 0);
});

test("range planning skips covered cold dates and splits one-year backfill newest first", () => {
  const state = readState({ covered: [{ from: "2026-10-15", to: "2026-11-10" }], region: "china", energy_history_synced: true });
  const chunks = planChunks(input("backfill", state, { days: 90 }), state);
  assert.deepEqual(chunks[0], { from: "2026-11-11", to: today });
  assert.deepEqual(chunks[1], { from: "2026-09-15", to: "2026-10-14" });
  assert.ok(chunks.every(({ from, to }) => Date.parse(to) - Date.parse(from) < 30 * 86_400_000));
  assert.deepEqual(mergeSpans(chunks), [{ from: "2026-08-16", to: "2026-10-14" }, { from: "2026-11-11", to: today }]);
  assert.deepEqual(uncovered({ from: "2026-10-01", to: today }, state.covered), [{ from: "2026-10-01", to: "2026-10-14" }, { from: "2026-11-11", to: today }]);
  assert.equal(planChunks(input("backfill", {}, { days: 365 }), {}).length, 13);
  assert.throws(() => planChunks(input("sync", {}, { from: "2026-10-13", to: today }), {}), /invalid-range/);
  assert.throws(() => planChunks(input("sync", {}, { from: "2026-01-01", to: "2026-02-30" }), {}), /invalid-range/);
});

test("rate limit keeps completed observations and never commits a partial chunk", async () => {
  const fixture = fixtureTransport((request) => {
    if (request.method === "POST") return ok("aaa.bbb.ccc");
    if (request.url.includes("dailysummaries") && request.url.includes("endDate=2026-10-14")) return response(429, "rate limited");
    return bodyFor(request);
  });
  const state = { region: "china", covered: [{ from: "2026-10-15", to: "2026-11-10" }], energy_history_synced: true };
  assert.deepEqual(await runIntegration(input("backfill", state, { days: 90 }), fixture.transport), { ok: false, message: "rate-limited" });
  assert.equal(fixture.patches.filter((patch) => patch.coverage).length, 1);
  assert.deepEqual(fixture.patches[1].coverage, { from: "2026-11-11", to: today });
  assert.equal(fixture.patches.at(-1).state.rate_limited_until_ms, now_ms + 300_000);
  assert.equal(fixture.patches.at(-1).coverage, undefined);
  const quiet = fixtureTransport(() => { throw new Error("unexpected network request"); });
  assert.deepEqual(await runIntegration(input("foreground", fixture.patches.at(-1).state), quiet.transport), { ok: false, message: "rate-limited" });
  assert.equal(quiet.calls.length, 0);
  const explicit = fixtureTransport((request) => request.method === "POST" ? ok("aaa.bbb.ccc") : bodyFor(request));
  assert.deepEqual(await runIntegration(input("sync", fixture.patches.at(-1).state, { from: today, to: today }), explicit.transport), { ok: true });
  assert.equal(explicit.patches.at(-1).state.rate_limited_until_ms, undefined);
});

test("expired bearer gets one exchange and retry; malformed feeds never mark coverage", async () => {
  let rejected = false;
  const fixture = fixtureTransport((request) => {
    if (request.method === "POST") return ok("aaa.bbb.ccc");
    if (!rejected) { rejected = true; return response(401, "expired"); }
    return bodyFor(request);
  });
  assert.deepEqual(await runIntegration(input("sync", { region: "china" }, { from: today, to: today }), fixture.transport), { ok: true });
  assert.equal(fixture.calls.filter((request) => request.method === "POST").length, 2);
  const malformed = fixtureTransport((request) => request.method === "POST" ? ok("aaa.bbb.ccc") : request.url.includes("sleep-service") ? ok("<html>") : bodyFor(request));
  assert.deepEqual(await runIntegration(input("sync", { region: "china" }, { from: today, to: today }), malformed.transport), { ok: false, message: "sleep-format" });
  assert.ok(malformed.patches.every((patch) => !patch.coverage && !patch.observations));
});

// Real Garmin token responses are text/plain. A server enforcing Accept must
// reject a JSON-only exchange before reading any data, and the diagnostic must
// retain the HTTP status without echoing the remote response body.
test("token and JSON feeds negotiate separately and diagnose errors by phase", async () => {
  const strict = fixtureTransport((request) => {
    if (request.method === "POST") return request.accept === "any" ? ok("aaa.bbb.ccc") : response(406, "not acceptable");
    if (request.accept !== "json") return response(406, "not acceptable");
    return bodyFor(request);
  });
  const task = input("sync", { region: "china" }, { from: today, to: today });
  assert.deepEqual(await runIntegration(task, strict.transport), { ok: true });
  assert.ok(strict.patches.some((patch) => patch.coverage));

  const rejected = fixtureTransport(() => response(406, "private response"));
  const result = await runIntegration(task, rejected.transport);
  assert.deepEqual(result, { ok: false, message: "http-token-406" });
  // The code carries only phase and status; the UI renders it (src/failure.ts).
  assert.equal(rejected.calls.length, 1);
  assert.equal(rejected.patches.length, 0);

  const badToken = fixtureTransport(() => ok("not a token"));
  assert.deepEqual(await runIntegration(task, badToken.transport), { ok: false, message: "token-format" });
  const failedFeed = fixtureTransport((request) => request.method === "POST" ? ok("aaa.bbb.ccc") : request.url.includes("hrv-service") ? response(503, "private response") : bodyFor(request));
  assert.deepEqual(await runIntegration(task, failedFeed.transport), { ok: false, message: "http-hrv-503" });
  assert.ok(failedFeed.patches.every((patch) => !patch.coverage && !patch.observations));
});
