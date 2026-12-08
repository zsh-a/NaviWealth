import type { NaviExtension } from "naviwealth-sdk/types";

type Observation = NaviExtension.WearableDayInput;
type Metric = Exclude<keyof Observation, "day" | "hrv_status">;
type Region = "global" | "china";
type Feed = "daily" | "sleep" | "hrv";
type Phase = "token" | Feed;
export type Span = { from: string; to: string };
export type Failure =
  | "key-rejected"
  | "rate-limited"
  | "network"
  | "invalid-range"
  | `${Phase}-format`
  | `http-${Phase}-${number}`;

const PHASE_LABEL: Record<Phase, string> = {
  token: "访问令牌",
  daily: "每日活动",
  sleep: "睡眠",
  hrv: "HRV",
};

/** Only locally generated phase/status codes are rendered, never response text. */
export function failureLabel(code: string): string {
  switch (code) {
    case "key-rejected":
      return "Garmin 密钥被拒绝，请检查连接设置。";
    case "rate-limited":
      return "Garmin 请求受限，请稍后重试。";
    case "network":
      return "无法连接 Garmin，请检查网络后重试。";
    case "invalid-range":
      return "Garmin 同步日期范围无效，请重新选择。";
  }
  for (const phase of ["token", "daily", "sleep", "hrv"] as const) {
    if (code === `${phase}-format`) {
      return `Garmin ${PHASE_LABEL[phase]}响应格式异常，请重试。`;
    }
    const prefix = `http-${phase}-`;
    if (code.startsWith(prefix)) {
      const status = code.slice(prefix.length);
      if (/^[1-5]\d{2}$/.test(status)) {
        return `Garmin ${PHASE_LABEL[phase]}请求失败（HTTP ${status}），请重试。`;
      }
    }
  }
  return "Garmin 同步失败，请重试。";
}

interface GarminState {
  region?: Region;
  last_sync_ms?: number;
  last_sync_day?: string;
  latest_day?: string;
  energy_history_synced?: boolean;
  covered?: Span[];
  rate_limited_until_ms?: number;
}

export interface Transport {
  fetch(request: NaviExtension.IntegrationRequest): Promise<NaviExtension.IntegrationResponse>;
  publish(patch: NaviExtension.IntegrationPatch): Promise<unknown>;
  pause(ms: number): Promise<void>;
}

const HOSTS: Record<Region, string> = {
  global: "https://personal.connectapi.garmin.com",
  china: "https://personal.connectapi.garmin.cn",
};
const FRESH_MS = 30 * 60 * 1000;
const RATE_LIMIT_COOLDOWN_MS = 5 * 60 * 1000;
const CHUNK_DAYS = 30;
const HISTORY_DAYS = 366;
const CHUNK_PACE_MS = 300;
const HOT_DAYS = 3;

function object(value: unknown): Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {};
}

function civilDay(value: unknown): value is string {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    return false;
  }
  const parsed = new Date(`${value}T00:00:00Z`);
  return Number.isFinite(parsed.getTime()) && parsed.toISOString().slice(0, 10) === value;
}

function shift(day: string, days: number): string {
  const date = new Date(`${day}T00:00:00Z`);
  date.setUTCDate(date.getUTCDate() + days);
  return date.toISOString().slice(0, 10);
}

function minDay(a: string, b: string): string {
  if (a < b) {
    return a;
  }
  return b;
}

function maxDay(a: string, b: string): string {
  if (a > b) {
    return a;
  }
  return b;
}

function span(from: string, to: string): Span | null {
  return from <= to ? { from, to } : null;
}

export function mergeSpans(spans: readonly Span[]): Span[] {
  const sorted = spans.slice().sort((a, b) => a.from.localeCompare(b.from));
  const merged: Span[] = [];
  for (const part of sorted) {
    if (part.from > part.to) {
      continue;
    }
    const last = merged.at(-1);
    if (last && part.from <= shift(last.to, 1)) {
      last.to = maxDay(part.to, last.to);
    } else {
      merged.push({ ...part });
    }
  }
  return merged;
}

export function uncovered(range: Span | null, covered: readonly Span[]): Span[] {
  if (!range) {
    return [];
  }
  const gaps: Span[] = [];
  let cursor = range.from;
  for (const part of mergeSpans(covered)) {
    if (part.to < cursor) {
      continue;
    }
    if (part.from > range.to) {
      break;
    }
    if (part.from > cursor) {
      gaps.push({ from: cursor, to: shift(part.from, -1) });
    }
    if (part.to >= range.to) {
      return gaps;
    }
    cursor = shift(part.to, 1);
  }
  gaps.push({ from: cursor, to: range.to });
  return gaps;
}

function splitNewestFirst(range: Span): Span[] {
  const chunks: Span[] = [];
  for (let to = range.to; to >= range.from; ) {
    const start = shift(to, 1 - CHUNK_DAYS);
    const from = maxDay(start, range.from);
    chunks.push({ from, to });
    to = shift(from, -1);
  }
  return chunks;
}

export function readState(value: unknown): GarminState {
  const wire = object(value);
  const state: GarminState = {};
  if (wire.region === "global" || wire.region === "china") {
    state.region = wire.region;
  }
  for (const key of ["last_sync_ms", "rate_limited_until_ms"] as const) {
    const number = wire[key];
    if (typeof number === "number" && Number.isSafeInteger(number) && number >= 0) {
      state[key] = number;
    }
  }
  for (const key of ["last_sync_day", "latest_day"] as const) {
    const day = wire[key];
    if (civilDay(day)) {
      state[key] = day;
    }
  }
  if (wire.energy_history_synced === true) {
    state.energy_history_synced = true;
  }
  if (Array.isArray(wire.covered)) {
    state.covered = mergeSpans(
      wire.covered.flatMap((item: unknown) => {
        const { from, to } = object(item);
        return civilDay(from) && civilDay(to) && from <= to ? [{ from, to }] : [];
      }),
    );
  }
  return state;
}

export function rangeCovered(range: Span | null, today: string, state: GarminState): boolean {
  if (!range || !civilDay(today)) {
    return false;
  }
  const to = minDay(range.to, today);
  if (range.from > to) {
    return false;
  }
  const hotStart = shift(today, 1 - HOT_DAYS);
  const coldEnd = minDay(to, shift(hotStart, -1));
  const missing = uncovered(span(range.from, coldEnd), state.covered ?? []);
  return missing.length === 0 && (to < hotStart || state.last_sync_ms !== undefined);
}

function isRecentRange(range: Span, today: string): boolean {
  return (
    range.from <= range.to && range.from >= shift(today, 1 - HISTORY_DAYS) && range.to <= today
  );
}

/** A task only plans bounded ranges; reading a date never reaches this function. */
export function planChunks(input: NaviExtension.IntegrationTaskInput, state: GarminState): Span[] {
  const today = input.today;
  const floor = shift(today, 1 - HISTORY_DAYS);
  const command = object(input.input);
  if (input.task === "foreground") {
    if (state.rate_limited_until_ms !== undefined && input.now_ms < state.rate_limited_until_ms) {
      return [];
    }
    if (
      state.last_sync_ms !== undefined &&
      input.now_ms - state.last_sync_ms < FRESH_MS &&
      state.energy_history_synced
    ) {
      return [];
    }
    const firstWindow = shift(today, 1 - CHUNK_DAYS);
    const existing = state.latest_day;
    const overlap = existing ? shift(existing, -2) : firstWindow;
    const from = !state.energy_history_synced ? firstWindow : minDay(maxDay(overlap, floor), today);
    return splitNewestFirst({ from, to: today });
  }
  if (input.task === "sync") {
    const { from, to } = command;
    if (
      !civilDay(from) ||
      !civilDay(to) ||
      !isRecentRange({ from, to }, today) ||
      to > shift(from, 30)
    ) {
      throw new GarminError("invalid-range");
    }
    return splitNewestFirst({ from, to });
  }
  if (input.task === "backfill") {
    const { days } = command;
    if (days !== 90 && days !== 365) {
      throw new GarminError("invalid-range");
    }
    const from = shift(today, 1 - days);
    const hotStart = shift(today, 1 - HOT_DAYS);
    const missing = uncovered(span(from, shift(hotStart, -1)), state.covered ?? []);
    missing.push({ from: hotStart, to: today });
    return mergeSpans(missing).reverse().flatMap(splitNewestFirst);
  }
  throw new GarminError("invalid-range");
}

class GarminError extends Error {
  readonly code: Failure;
  constructor(code: Failure) {
    super(code);
    this.code = code;
  }
}

const FIELD_LIMITS: Record<Metric, [number, number]> = {
  sleep_seconds: [1, 86_400],
  sleep_score: [0, 100],
  resting_hr: [1, 300],
  hrv_ms: [0, 2_000],
  body_battery_high: [0, 100],
  steps: [0, 1_000_000],
  stress_avg: [0, 100],
  burned_kcal: [0, 100_000],
  active_burned_kcal: [0, 100_000],
  resting_burned_kcal: [0, 100_000],
};

const FEED_FIELDS: Record<Feed, Partial<Record<Metric, string[]>>> = {
  daily: {
    resting_hr: ["heartRate", "restingValue"],
    body_battery_high: ["bodyBattery", "maxValue"],
    steps: ["movement", "steps", "value"],
    stress_avg: ["stress", "avgLevel"],
    burned_kcal: ["calories", "burnedTotal"],
    active_burned_kcal: ["calories", "burnedActive"],
    resting_burned_kcal: ["calories", "burnedResting"],
  },
  sleep: {
    sleep_seconds: ["sleepTimeSeconds"],
    sleep_score: ["sleepScores", "overall", "value"],
  },
  hrv: { hrv_ms: ["lastNightAvg"] },
};

function measured(row: unknown, path: string[], key: Metric): number | undefined {
  let value = row;
  for (const part of path) {
    value = object(value)[part];
  }
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) {
    return undefined;
  }
  const rounded = Math.round(value);
  const [lo, hi] = FIELD_LIMITS[key];
  return rounded >= lo && rounded <= hi ? rounded : undefined;
}

/** One feed reports only measured fields; never turn a missing value into zero. */
export function mergeFeed(
  days: Map<string, Observation>,
  feed: Feed,
  body: string,
  requested: Span,
) {
  let decoded: unknown;
  try {
    decoded = JSON.parse(body);
  } catch {
    throw new GarminError(`${feed}-format`);
  }
  const rows =
    feed === "sleep" ? decoded : object(decoded)[feed === "daily" ? "data" : "hrvSummaries"];
  if (!Array.isArray(rows)) {
    throw new GarminError(`${feed}-format`);
  }
  for (const raw of rows) {
    const row = object(raw);
    const day = row.calendarDate;
    if (!civilDay(day) || day < requested.from || day > requested.to) {
      continue;
    }
    const existing = days.get(day) ?? { day };
    const result = { ...existing };
    for (const [key, path] of Object.entries(FEED_FIELDS[feed]) as [Metric, string[]][]) {
      const value = measured(row, path, key);
      if (value !== undefined) {
        result[key] = value;
      }
    }
    if (
      feed === "hrv" &&
      typeof row.status === "string" &&
      row.status.trim() &&
      row.status.length <= 80 &&
      !/\p{Cc}/u.test(row.status)
    ) {
      result.hrv_status = row.status;
    }
    if (Object.keys(result).length > 1) {
      days.set(day, result);
    }
  }
}

function requests(region: Region, range: Span): [Feed, string][] {
  const host = HOSTS[region];
  const query = `?startDate=${range.from}&endDate=${range.to}`;
  return [
    ["daily", `${host}/usersummary-service/v2/dailysummaries${query}`],
    ["sleep", `${host}/sleep-service/sleep/dailySleepSummariesByDate${query}`],
    ["hrv", `${host}/hrv-service/hrv/daily/${range.from}/${range.to}`],
  ];
}

function failure(phase: Phase, status: number): GarminError {
  if (status === 401 || status === 403 || (phase === "token" && status === 404)) {
    return new GarminError("key-rejected");
  }
  if (status === 429) {
    return new GarminError("rate-limited");
  }
  return new GarminError(`http-${phase}-${status}`);
}

async function exchange(transport: Transport, region: Region): Promise<string> {
  const answer = await transport.fetch({
    method: "POST",
    accept: "any",
    url: `${HOSTS[region]}/personalapitoken-service/personal-api/personal-api-key/token`,
    auth: { kind: "credential", prefix: "ApiKey " },
  });
  if (answer.status !== 200) {
    throw failure("token", answer.status);
  }
  const token = answer.body.trim().replace(/^"|"$/g, "");
  if (!/^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(token)) {
    throw new GarminError("token-format");
  }
  return token;
}

async function connect(transport: Transport): Promise<{ region: Region; token: string }> {
  for (const region of ["global", "china"] as const) {
    try {
      return { region, token: await exchange(transport, region) };
    } catch (error) {
      if (!(error instanceof GarminError) || error.code !== "key-rejected") {
        throw error;
      }
    }
  }
  throw new GarminError("key-rejected");
}

function updateCovered(state: GarminState, chunk: Span, today: string): Span[] {
  const cutoff = shift(today, -HOT_DAYS);
  const cold = span(chunk.from, minDay(chunk.to, cutoff));
  const covered = mergeSpans([...(state.covered ?? []), ...(cold ? [cold] : [])]);
  const floor = shift(today, 1 - HISTORY_DAYS);
  return covered.flatMap(({ from, to }) => {
    const clipped = span(maxDay(from, floor), minDay(to, today));
    return clipped ? [clipped] : [];
  });
}

/** Provider policy runs once per owner-authorized task. Host owns the ticket,
 * credential injection, cancellation checks and atomic state/observation import. */
export async function runIntegration(
  input: NaviExtension.IntegrationTaskInput,
  transport: Transport,
): Promise<NaviExtension.IntegrationTaskResult> {
  const state = readState(input.state);
  try {
    if (input.task === "connect") {
      // Validate the new key before persisting any new connection state.
      const { region } = await connect(transport);
      await transport.publish({ state: { region } });
      return { ok: true };
    }
    if (!input.connected) {
      return { ok: false, message: "key-rejected" };
    }
    // The owner still sees rate-limit feedback if the app is foregrounded
    // before the automatic retry cooldown. Explicit actions may retry now.
    if (
      input.task === "foreground" &&
      state.rate_limited_until_ms !== undefined &&
      input.now_ms < state.rate_limited_until_ms
    ) {
      return { ok: false, message: "rate-limited" };
    }
    const chunks = planChunks(input, state);
    if (!chunks.length) {
      return { ok: true };
    }
    // Exchange once per task; use this transient token until expiry/rejection.
    // It never enters durable state or a result published to the host.
    const initial = state.region
      ? { region: state.region, token: await exchange(transport, state.region) }
      : await connect(transport);
    const region = initial.region;
    let token = initial.token;
    state.region = region;
    delete state.rate_limited_until_ms;
    await transport.publish({ progress: { completed: 0, total: chunks.length } });
    for (const [index, chunk] of chunks.entries()) {
      if (index > 0) {
        await transport.pause(CHUNK_PACE_MS);
      }
      const days = new Map<string, Observation>();
      for (const [feed, url] of requests(region, chunk)) {
        let answer = await transport.fetch({
          method: "GET",
          url,
          accept: "json",
          auth: { kind: "bearer", token },
        });
        if (answer.status === 401 || answer.status === 403) {
          token = await exchange(transport, region);
          answer = await transport.fetch({
            method: "GET",
            url,
            accept: "json",
            auth: { kind: "bearer", token },
          });
        }
        if (answer.status !== 200) {
          throw failure(feed, answer.status);
        }
        mergeFeed(days, feed, answer.body, chunk);
      }
      const observations = [...days.values()].sort((a, b) => a.day.localeCompare(b.day));
      const latest = observations.at(-1)?.day;
      if (latest && (!state.latest_day || state.latest_day < latest)) {
        state.latest_day = latest;
      }
      if (chunk.to === input.today) {
        state.last_sync_ms = input.now_ms;
        state.last_sync_day = input.today;
        if (chunk.from <= shift(input.today, 1 - CHUNK_DAYS)) {
          state.energy_history_synced = true;
        }
      }
      state.covered = updateCovered(state, chunk, input.today);
      // Publish only when all three feeds completed successfully. The host
      // merges measured fields with existing records and binds coverage to it.
      await transport.publish({
        state: { ...state },
        observations,
        coverage: chunk,
        progress: { completed: index + 1, total: chunks.length },
      });
    }
    return { ok: true };
  } catch (error) {
    const code = error instanceof GarminError ? error.code : "network";
    if (code === "rate-limited" && input.task !== "connect") {
      state.rate_limited_until_ms = input.now_ms + RATE_LIMIT_COOLDOWN_MS;
      // Keep completed chunks, delaying the next automatic retry. If the
      // task was revoked meanwhile, the host refuses publication as well.
      await transport.publish({ state: { ...state } });
    }
    return { ok: false, message: code };
  }
}
