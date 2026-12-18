import type { NativeData } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";

type Txn = NaviExtension.Txn;
export type Cycle = 1 | 3 | 12;
export type Plan = {
  name: string;
  payee: string | null;
  minor: number;
  account: string | null;
  cycle: Cycle;
  due: string;
  anchor: number;
  state: "active" | "paused" | "ignored";
};
export type Bill = Plan & {
  key: string;
  status: "candidate" | "active" | "overdue" | "changed" | "paused" | "ignored";
  last?: string;
  previous?: number;
};
type AccountChange = {
  name: string;
  minor: number;
  from: string;
  to: string;
  newId: string;
  newDay: string;
  oldLast: string;
};

export function dayNumber(day: string): number {
  return Date.UTC(+day.slice(0, 4), +day.slice(5, 7) - 1, +day.slice(8, 10)) / 86400000;
}
// Keep the original billing day across February and short months.
export function nextDate(day: string, months: Cycle, anchor = Number(day.slice(8))) {
  const year = Number(day.slice(0, 4));
  const month = Number(day.slice(5, 7)) - 1 + months;
  const last = new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
  return new Date(Date.UTC(year, month, Math.min(anchor, last))).toISOString().slice(0, 10);
}

export function parseMinor(text: string) {
  if (!/^\d{1,13}(?:\.\d{1,2})?$/.test(text.trim())) {
    return null;
  }
  const [whole, fraction = ""] = text.trim().split(".");
  const minor = BigInt(whole) * 100n + BigInt(fraction.padEnd(2, "0"));
  return minor > 0n ? Number(minor) : null;
}

export function decimal(value: number | bigint) {
  const n = BigInt(value);
  return `${n / 100n}.${String(n % 100n).padStart(2, "0")}`;
}
export function yuan(value: number | bigint) {
  return `¥${decimal(value)}`;
}

export function hash(value: NaviExtension.Json): string {
  let h = 14695981039346656037n;
  for (const character of JSON.stringify(value)) {
    // String iteration always yields a nonempty Unicode code point.
    const point = character.codePointAt(0);
    if (point === undefined) {
      throw new Error("Empty character in subscription identity");
    }
    h = BigInt.asUintN(64, (h ^ BigInt(point)) * 1099511628211n);
  }
  return h.toString(16);
}
export function metadataKey(name: string, minor: number) {
  return `account-move-${hash([name, minor])}`;
}
function isAccountChange(value: unknown): value is AccountChange {
  return (
    typeof value === "object" &&
    value !== null &&
    "name" in value &&
    typeof value.name === "string" &&
    "minor" in value &&
    typeof value.minor === "number" &&
    Number.isSafeInteger(value.minor) &&
    value.minor > 0 &&
    "from" in value &&
    typeof value.from === "string" &&
    "to" in value &&
    typeof value.to === "string" &&
    value.from !== value.to &&
    "newId" in value &&
    typeof value.newId === "string" &&
    "newDay" in value &&
    typeof value.newDay === "string" &&
    /^\d{4}-\d{2}-\d{2}$/.test(value.newDay) &&
    "oldLast" in value &&
    typeof value.oldLast === "string" &&
    /^\d{4}-\d{2}-\d{2}$/.test(value.oldLast)
  );
}

export function metadata(raw: NaviExtension.Json): AccountChange | null {
  if (typeof raw !== "string") {
    return null;
  }
  try {
    const value: unknown = JSON.parse(raw);
    if (!isAccountChange(value)) {
      return null;
    }
    const { name, minor, from, to, newId, newDay, oldLast } = value;
    return { name, minor, from, to, newId, newDay, oldLast };
  } catch {
    return null;
  }
}

function groupKey(t: Txn) {
  return `bill-${hash([t.payee, t.account ?? null])}`;
}

function groups(rows: readonly Txn[]) {
  const result = new Map<string, Txn[]>();
  for (const t of rows) {
    if (!Number.isSafeInteger(t.minor) || t.minor >= 0 || !t.payee.trim()) {
      continue;
    }
    const key = groupKey(t);
    const list = result.get(key) ?? [];
    list.push(t);
    result.set(key, list);
  }
  for (const list of result.values()) {
    list.sort((a, b) => a.day.localeCompare(b.day));
  }
  return result;
}

// Combine typography variants only for discovery. Confirmed plans and
// account-change hooks continue to require the original merchant spelling.
function discoveryKey(payee: string, account: string | null) {
  const name = payee
    .trim()
    .replace(/\s+/g, " ")
    .replace(/[！-～]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0xfee0))
    .replace(/[A-Z]/g, (c) => c.toLowerCase());
  return JSON.stringify([name, account]);
}

function discover(ledger: Map<string, Txn[]>, plans: Map<string, Plan>) {
  const covered = new Set<string>();
  for (const plan of plans.values()) {
    if (plan.payee) {
      covered.add(discoveryKey(plan.payee, plan.account));
    }
  }
  const groups = new Map<string, Txn[]>();
  for (const [exact, rows] of ledger) {
    const key = discoveryKey(rows[0].payee, rows[0].account ?? null);
    if (covered.has(key)) {
      // The account-move history still needs the confirmed plan's exact rows.
      if (plans.has(exact)) {
        groups.set(exact, rows);
      }
      continue;
    }
    const prior = groups.get(key);
    if (!prior) {
      groups.set(key, rows);
    } else {
      groups.set(
        key,
        prior.concat(rows).sort((a, b) => a.day.localeCompare(b.day)),
      );
    }
  }
  return groups.values();
}

function pattern(list: Txn[]): Bill | null {
  if (list.length < 2) {
    return null;
  }
  const last = list[list.length - 1];
  const prev = list[list.length - 2];
  const cycle = ([1, 3, 12] as const).find(
    (c) => Math.abs(dayNumber(last.day) - dayNumber(nextDate(prev.day, c))) <= 3,
  );
  if (!cycle) {
    return null;
  }
  // Reject frequent visits to a shop even if the last two happen to align.
  // A price difference is visible for review, never an automatic commitment.
  if (
    list.length > 2 &&
    Math.abs(dayNumber(prev.day) - dayNumber(nextDate(list[list.length - 3].day, cycle))) > 3
  ) {
    return null;
  }
  // A payment a day early may fall in the preceding calendar month. Keep
  // the expected month and the original billing day when February clamps it.
  const scheduled = nextDate(prev.day, cycle);
  const shifted = scheduled.slice(0, 7) !== last.day.slice(0, 7);
  const anchor = Number((shifted || scheduled === last.day ? prev.day : last.day).slice(8));
  return {
    key: groupKey(last),
    name: last.payee,
    payee: last.payee,
    account: last.account ?? null,
    minor: -last.minor,
    cycle,
    due: nextDate(scheduled, cycle, anchor),
    anchor,
    last: last.day,
    previous: prev.minor !== last.minor ? -prev.minor : undefined,
    state: "active",
    status: "candidate",
  };
}

export function detect(rows: readonly Txn[]) {
  return [...groups(rows).values()].map(pattern).filter((b): b is Bill => b !== null);
}

export function validPlan(value: unknown): value is Plan {
  if (!value || typeof value !== "object") {
    return false;
  }
  const p = value as Partial<Plan>;
  return (
    typeof p.name === "string" &&
    !!p.name.trim() &&
    (p.payee === null || typeof p.payee === "string") &&
    (p.account === null || typeof p.account === "string") &&
    Number.isSafeInteger(p.minor) &&
    Number(p.minor) > 0 &&
    (p.cycle === 1 || p.cycle === 3 || p.cycle === 12) &&
    typeof p.due === "string" &&
    /^\d{4}-\d{2}-\d{2}$/.test(p.due) &&
    Number.isFinite(dayNumber(p.due)) &&
    Number.isInteger(p.anchor) &&
    Number(p.anchor) > 0 &&
    Number(p.anchor) <= 31 &&
    (p.state === "active" || p.state === "paused" || p.state === "ignored")
  );
}

export function savedPlan(b: Plan): Plan {
  const { name, payee, minor, cycle, due, anchor, account, state } = b;
  return { name, payee, minor, cycle, due, anchor, account, state };
}

function reconcile(key: string, plan: Plan, rows: Txn[], today: string): Bill {
  const bill: Bill = { ...plan, key, status: plan.state };
  if (plan.state !== "active") {
    return bill;
  }
  // Only advance on evidence near a scheduled date. Recompute from the
  // ledger, so undoing an import also removes its schedule advance.
  let scheduled = plan.due;
  for (const row of rows) {
    const day = dayNumber(row.day);
    // A missing statement or a rolling history window can hide past cycles.
    // Skip those dates only in the search, not in the reported due date.
    while (day - dayNumber(scheduled) > 3) {
      scheduled = nextDate(scheduled, plan.cycle, plan.anchor);
    }
    if (dayNumber(scheduled) - day > 3) {
      continue;
    }
    bill.last = row.day;
    scheduled = nextDate(scheduled, plan.cycle, plan.anchor);
    bill.due = scheduled;
    bill.minor = -row.minor;
  }
  if (bill.minor !== plan.minor) {
    bill.previous = plan.minor;
    bill.status = "changed";
  } else if (bill.due < today) {
    bill.status = "overdue";
  }
  return bill;
}

export function readPlans(data: NativeData) {
  const raw = data.storage.plans;
  return raw && typeof raw === "object" && !Array.isArray(raw) ? raw : {};
}

export function snapshot(data: NativeData) {
  const granted = data.permissions.includes("read-finance") && !!data.transactions;
  const account = data.scope.type === "account" ? data.scope.id : undefined;
  const ledger = groups(granted ? (data.transactions ?? []) : []);
  const candidates = new Map<string, Bill>();
  const plans = new Map<string, Plan>();
  const moves = new Map<string, string>();
  const history: Bill[] = [];
  for (const [key, value] of Object.entries(readPlans(data))) {
    if (key.startsWith("bill-") && validPlan(value)) {
      plans.set(key, value);
    }
  }
  for (const rows of discover(ledger, plans)) {
    const item = pattern(rows);
    if (item && dayNumber(item.due) >= dayNumber(data.today) - 7) {
      candidates.set(item.key, item);
    }
  }
  // A confirmed account move is evidence for a candidate, not permission
  // to add a recurring commitment. Require the exact imported row.
  for (const [key, value] of Object.entries(data.storage)) {
    if (!key.startsWith("account-move-") || !granted) {
      continue;
    }
    const m = metadata(value);
    if (!m || metadataKey(m.name, m.minor) !== key) {
      continue;
    }
    const oldKey = `bill-${hash([m.name, m.from])}`;
    const newKey = `bill-${hash([m.name, m.to])}`;
    const old = candidates.get(oldKey);
    if (account === m.from && old && old.minor === m.minor) {
      history.push(old);
      candidates.delete(oldKey);
      plans.delete(oldKey);
    }
    const row = ledger
      .get(newKey)
      ?.find((r) => r.id === m.newId && r.day === m.newDay && r.minor === -m.minor);
    if (!row) {
      continue;
    }
    moves.set(oldKey, newKey);
    candidates.delete(oldKey);
    if (!candidates.has(newKey) && !plans.has(newKey)) {
      const item = pattern([{ ...row, day: m.oldLast }, row]);
      if (item && item.due >= data.today) {
        candidates.set(newKey, item);
      }
    }
  }
  const bills: Bill[] = [];
  for (const [key, plan] of plans) {
    const moved = moves.get(key);
    const linked = moved ?? (plan.payee ? `bill-${hash([plan.payee, plan.account])}` : key);
    candidates.delete(linked);
    candidates.delete(key);
    const rows = ledger.get(linked) ?? [];
    const current = moved && rows.length ? { ...plan, account: rows[0].account ?? null } : plan;
    if (account && current.account !== account) {
      continue;
    }
    // Without ledger access we cannot infer that a scheduled debit was missed.
    bills.push(
      !granted && current.payee
        ? { ...current, key, status: current.state }
        : reconcile(key, current, rows, data.today),
    );
  }
  const active = bills
    .filter((b) => b.status === "active")
    .sort((a, b) => a.due.localeCompare(b.due));
  const pending = bills
    .filter((b) => b.status === "changed" || b.status === "overdue")
    .concat([...candidates.values()].sort((a, b) => b.minor - a.minor));
  const inactive = bills.filter((b) => b.status === "paused" || b.status === "ignored");
  const annual = active.reduce((sum, b) => sum + BigInt(b.minor) * (12n / BigInt(b.cycle)), 0n);
  return { active, pending, inactive, history, annual, monthly: (annual + 6n) / 12n, granted };
}
