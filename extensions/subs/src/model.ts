import type { NativeData } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";

type Txn = NaviExtension.Txn;
export type Cycle = 1 | 3 | 12;
export type FlowKind = "expense" | "income" | "repayment";
export type Plan = {
  kind?: FlowKind;
  reserve?: boolean;
  name: string;
  payee: string | null;
  minor: number;
  account: string | null;
  /** An explicit credit account, separate from the bank that pays it. */
  debt?: string;
  /** One exception to the recurring amount. Its date survives posting and undo. */
  once?: { day: string; minor: number };
  end?: string;
  cycle: Cycle;
  due: string;
  anchor: number;
  state: "active" | "paused" | "ignored";
};
export type Bill = Plan & {
  key: string;
  /** Present only when a rendered name differs from a persisted reference. */
  accountKey?: string;
  debtKey?: string;
  archived?: boolean;
  status:
    | "candidate"
    | "active"
    | "overdue"
    | "changed"
    | "overlap"
    | "paused"
    | "ignored"
    | "ended";
  last?: string;
  lastMinor?: number;
  previous?: number;
  paidToday?: number;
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

/** The anchor, not the clamped February date, determines later months. */
export function upcomingAnchor(today: string, anchor: 1 | 15 | 31) {
  const year = Number(today.slice(0, 4));
  const month = Number(today.slice(5, 7)) - 1;
  const day = new Date(
    Date.UTC(year, anchor === 31 ? month + 1 : month, anchor === 31 ? 0 : anchor),
  )
    .toISOString()
    .slice(0, 10);
  return day < today ? nextDate(day, 1, anchor) : day;
}

export function amountOn(plan: Plan, day = plan.due) {
  return plan.once?.day === day ? plan.once.minor : plan.minor;
}

export function advance(due: string, cycle: Cycle, anchor: number, today: string) {
  let day = nextDate(due, cycle, anchor);
  while (day < today) {
    day = nextDate(day, cycle, anchor);
  }
  return day;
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

function validDay(day: unknown): day is string {
  return (
    typeof day === "string" &&
    /^\d{4}-\d{2}-\d{2}$/.test(day) &&
    Number.isFinite(dayNumber(day)) &&
    new Date(dayNumber(day) * 86400000).toISOString().slice(0, 10) === day
  );
}

export function validPlan(value: unknown): value is Plan {
  if (!value || typeof value !== "object") {
    return false;
  }
  const p = value as Partial<Plan>;
  return (
    (p.kind === undefined ||
      p.kind === "expense" ||
      p.kind === "repayment" ||
      p.kind === "income") &&
    (p.reserve === undefined || typeof p.reserve === "boolean") &&
    typeof p.name === "string" &&
    !!p.name.trim() &&
    (p.payee === null || typeof p.payee === "string") &&
    (p.account === null || typeof p.account === "string") &&
    Number.isSafeInteger(p.minor) &&
    Number(p.minor) > 0 &&
    (p.cycle === 1 || p.cycle === 3 || p.cycle === 12) &&
    validDay(p.due) &&
    (p.end === undefined || validDay(p.end)) &&
    (p.debt === undefined ||
      (p.kind === "repayment" &&
        typeof p.debt === "string" &&
        (p.debt.startsWith("负债:") || /^@[0-9a-f]{32}$/.test(p.debt)))) &&
    (p.once === undefined ||
      (!!p.once &&
        validDay(p.once.day) &&
        Number.isSafeInteger(p.once.minor) &&
        p.once.minor > 0)) &&
    Number.isInteger(p.anchor) &&
    Number(p.anchor) > 0 &&
    Number(p.anchor) <= 31 &&
    (p.state === "active" || p.state === "paused" || p.state === "ignored")
  );
}

export function accountKey(data: Pick<NativeData, "account_keys">, id: string | null) {
  return id ? (data.account_keys?.[id] ?? id) : null;
}

export function keyedRows(rows: readonly Txn[], keys?: Record<string, string>) {
  if (!keys) {
    return rows;
  }
  return rows.map((t) => (t.account && keys[t.account] ? { ...t, account: keys[t.account] } : t));
}
export function savedPlan(b: Plan, data: Pick<NativeData, "account_keys"> = {}): Plan {
  const { name, payee, minor, cycle, due, anchor, account, state } = b;
  return {
    name,
    payee,
    minor,
    cycle,
    due,
    anchor,
    account: accountKey(data, account),
    state,
    ...(b.kind && b.kind !== "expense" ? { kind: b.kind } : {}),
    ...(isExpense(b) && b.reserve ? { reserve: true } : {}),
    ...(b.kind === "repayment" && b.debt ? { debt: data.account_keys?.[b.debt] ?? b.debt } : {}),
    ...(b.end ? { end: b.end } : {}),
    ...(b.once && b.once.day >= due && (!b.end || b.once.day <= b.end) && b.once.minor !== minor
      ? { once: b.once }
      : {}),
  };
}

export function isExpense(b: Plan) {
  return !b.kind || b.kind === "expense";
}

function reconcile(key: string, plan: Plan, rows: Txn[], today: string): Bill {
  const bill: Bill = { ...plan, key, status: plan.state };
  if (plan.state !== "active") {
    return bill;
  }
  // Only advance on evidence near a scheduled date. Recompute from the
  // ledger, so undoing an import also removes its schedule advance.
  let scheduled = plan.due;
  let expected = plan.minor;
  for (const row of rows) {
    const day = dayNumber(row.day);
    // A missing statement or a rolling history window can hide past cycles.
    // Skip those dates only in the search, not in the reported due date.
    while (day - dayNumber(scheduled) > 3) {
      scheduled = nextDate(scheduled, plan.cycle, plan.anchor);
    }
    if (plan.end && scheduled > plan.end) {
      break;
    }
    if (dayNumber(scheduled) - day > 3) {
      continue;
    }
    bill.last = row.day;
    bill.lastMinor = -row.minor;
    expected = amountOn(plan, scheduled);
    if (row.day === today && plan.reserve) {
      bill.paidToday = -row.minor;
    }
    scheduled = nextDate(scheduled, plan.cycle, plan.anchor);
    bill.due = scheduled;
  }
  if (plan.end && (plan.end < today || bill.due > plan.end)) {
    bill.status = "ended";
  } else if (bill.lastMinor !== undefined && bill.lastMinor !== expected) {
    bill.previous = expected;
    bill.minor = bill.lastMinor;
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
  // Identity matching (including import moves and undo) happens before
  // resolving current labels. Never search by a previous display name.
  const account = data.scope.type === "account" ? accountKey(data, data.scope.id) : undefined;
  const rows = granted
    ? keyedRows(data.transactions ?? [], data.account_keys).filter((t) => t.day <= data.today)
    : [];
  const ledger = groups(rows);
  // Use the same matching window for income, but never advance it on a refund.
  const income = groups(
    rows.filter((t) => t.income && t.minor > 0).map((t) => ({ ...t, minor: -t.minor })),
  );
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
  const claimed = new Set<string>();
  for (const [key, plan] of plans) {
    const exact = plan.payee ? `bill-${hash([plan.payee, plan.account])}` : key;
    const moved = moves.get(exact);
    const linked = moved ?? exact;
    candidates.delete(linked);
    candidates.delete(key);
    const rows = isExpense(plan)
      ? (ledger.get(linked) ?? [])
      : plan.kind === "income" && plan.account
        ? (income.get(`bill-${hash([plan.name, plan.account])}`) ?? [])
        : [];
    const current =
      isExpense(plan) && moved && rows.length
        ? { ...plan, account: rows[0].account ?? null }
        : plan;
    if (account && current.account !== account) {
      continue;
    }
    const bill = reconcile(key, current, rows, data.today);
    // Without ledger access we cannot infer that a scheduled debit was missed.
    if (!granted && current.payee && bill.status === "overdue") {
      bill.status = current.state;
    }
    // A finished plan cannot claim a new plan's debit after a funding change.
    if (current.payee && current.state === "active" && bill.status !== "ended") {
      if (claimed.has(linked)) {
        bills.push({ ...current, key, status: "overlap" });
        continue;
      }
      claimed.add(linked);
    }
    bills.push(bill);
  }
  const active = bills
    .filter((b) => b.status === "active")
    .sort((a, b) => a.due.localeCompare(b.due));
  const pending = bills
    .filter((b) => b.status === "changed" || b.status === "overlap" || b.status === "overdue")
    .concat([...candidates.values()].sort((a, b) => b.minor - a.minor));
  const inactive = bills.filter(
    (b) => b.status === "paused" || b.status === "ignored" || b.status === "ended",
  );
  const names = new Map(Object.entries(data.account_keys ?? {}).map(([id, key]) => [key, id]));
  const archived = new Set(data.archived_accounts);
  for (const bill of [...bills, ...candidates.values(), ...history]) {
    if (bill.account && names.has(bill.account)) {
      bill.accountKey = bill.account;
      bill.account = names.get(bill.account) ?? bill.account;
    }
    if (bill.debt && names.has(bill.debt)) {
      bill.debtKey = bill.debt;
      bill.debt = names.get(bill.debt) ?? bill.debt;
    }
    if ((bill.account && archived.has(bill.account)) || (bill.debt && archived.has(bill.debt))) {
      bill.archived = true;
    }
  }
  const expenses = active.filter(isExpense);
  // Average actual scheduled amounts, counting a one-off only once.
  const annual = expenses.reduce((sum, b) => {
    if (!b.once && !b.end) {
      return sum + BigInt(b.minor) * (12n / BigInt(b.cycle));
    }
    let day = b.due;
    for (let i = 0; i < 12 / b.cycle && (!b.end || day <= b.end); i++) {
      sum += BigInt(amountOn(b, day));
      day = nextDate(day, b.cycle, b.anchor);
    }
    return sum;
  }, 0n);
  const reserved = granted
    ? expenses
        .filter(
          (b) => b.reserve && b.due >= data.today && b.due.slice(0, 7) === data.today.slice(0, 7),
        )
        .reduce((sum, b) => sum + BigInt(amountOn(b)), 0n)
    : 0n;
  const paidToday = bills.reduce((sum, b) => sum + BigInt(b.paidToday ?? 0), 0n);
  return {
    active,
    expenses,
    pending,
    inactive,
    history,
    annual,
    reserved,
    paidToday,
    monthly: (annual + 6n) / 12n,
    granted,
  };
}

export function sharing(data: NativeData) {
  return (
    data.permissions.includes("publish-cash-plans") && data.permissions.includes("read-finance")
  );
}

/** Keep only confirmed terms. The host never reads the extension's private
 * storage or sees candidate merchants, transaction rows or rejected plans. */
export function publishPlans(active: readonly Bill[], today: string): NaviExtension.CashPlan[] {
  return active
    .filter(
      (bill) =>
        bill.status === "active" &&
        bill.due >= today &&
        dayNumber(bill.due) - dayNumber(today) <= 90,
    )
    .map((bill) => ({
      key: reminderKey(bill.due, bill.account, [bill], false),
      name: bill.name,
      account: bill.accountKey ?? bill.account,
      ...(bill.debt ? { debt: bill.debtKey ?? bill.debt } : {}),
      ...(bill.once?.day === bill.due ? { first_minor: String(bill.once.minor) } : {}),
      ...(bill.end ? { end: bill.end } : {}),
      minor: String(bill.minor),
      due: bill.due,
      kind: bill.kind ?? "expense",
      cycle: bill.cycle,
      anchor: bill.anchor,
    }));
}

export type FundingAccount = NaviExtension.PortfolioSummary["accounts"]["items"][number];

// Each plan has an independent cycle. A funding change can escalate a
// dismissed due reminder, but cannot resurface an acknowledged shortage.
export function reminderKey(day: string, account: string | null, bills: Bill[], shortage: boolean) {
  const ids = bills.map((b) => (b.debt ? `${b.key}:${b.debtKey ?? b.debt}` : b.key)).sort();
  return `${shortage ? "gap" : "due"}-${day}-${hash([bills[0]?.accountKey ?? account, ids])}`;
}

/** Resolve against current plans, independent of how many account balances have loaded. */
export function reminderBills(active: readonly Bill[], key: string) {
  if (key.startsWith("due-")) {
    return active.filter((b) => reminderKey(b.due, b.account, [b], false) === key);
  }
  const day = key.slice(4, 14);
  const groups = new Map<string, Bill[]>();
  for (const bill of active) {
    if (bill.due === day && bill.account && bill.kind !== "income") {
      const group = groups.get(bill.account) ?? [];
      group.push(bill);
      groups.set(bill.account, group);
    }
  }
  for (const [account, bills] of groups) {
    if (reminderKey(day, account, bills, true) === key) {
      return bills;
    }
  }
  return [];
}

export function cashFlow(
  active: readonly Bill[],
  today: string,
  days: 7 | 30 | 90,
  accounts: readonly Pick<
    FundingAccount,
    "id" | "balance_minor" | "currency" | "kind" | "archived" | "checked_day"
  >[],
) {
  const start = dayNumber(today);
  const known = new Map<string, { balance: bigint; day: string }>();
  for (const a of accounts) {
    if (
      a.currency === "CNY" &&
      !a.archived &&
      a.kind === "asset" &&
      a.balance_minor !== null &&
      a.checked_day &&
      a.checked_day <= today
    ) {
      known.set(a.id, { balance: BigInt(a.balance_minor), day: a.checked_day });
    }
  }
  const liabilities = new Set(accounts.filter((a) => a.kind === "liability").map((a) => a.id));
  const schedule: { day: string; bill: Bill; amount: bigint }[] = [];
  for (const bill of active) {
    if (bill.status !== "active" || bill.due < today) {
      continue;
    }
    // A credit purchase consumes budget now, but cash moves on repayment.
    if (bill.account && (liabilities.has(bill.account) || bill.account.startsWith("负债:"))) {
      continue;
    }
    for (
      let day = bill.due;
      dayNumber(day) - start <= days && (!bill.end || day <= bill.end);
      day = nextDate(day, bill.cycle, bill.anchor)
    ) {
      schedule.push({
        day,
        bill,
        amount: BigInt(amountOn(bill, day)) * (bill.kind === "income" ? 1n : -1n),
      });
    }
  }
  schedule.sort((a, b) => a.day.localeCompare(b.day));
  const projections = new Map<
    string | null,
    {
      account: string | null;
      closing: bigint | null;
      gap: bigint;
      lowDay: string;
      basis: string | null;
    }
  >();
  const calendar = new Map<string, { day: string; net: bigint; items: typeof schedule }>();
  let income = 0n;
  let outgoing = 0n;
  for (const item of schedule) {
    const { day, amount } = item;
    if (amount > 0n) {
      income += amount;
    } else {
      outgoing -= amount;
    }
    const group = calendar.get(day) ?? { day, net: 0n, items: [] as typeof schedule };
    group.net += amount;
    group.items.push(item);
    calendar.set(day, group);
  }
  const shortages = new Map<string, { day: string; gap: bigint; bills: Bill[] }>();
  // One account's salary cannot cover another account's debit without a transfer.
  for (const { day, items } of calendar.values()) {
    const changes = new Map<string | null, bigint>();
    for (const { bill, amount } of items) {
      changes.set(bill.account, (changes.get(bill.account) ?? 0n) + amount);
    }
    for (const [account, amount] of changes) {
      const p = projections.get(account) ?? {
        account,
        closing: account ? (known.get(account)?.balance ?? null) : null,
        basis: account ? (known.get(account)?.day ?? null) : null,
        gap: 0n,
        lowDay: day,
      };
      if (p.closing !== null) {
        p.closing += amount;
        if (account && amount < 0n && p.closing < 0n && !shortages.has(account)) {
          const bills = items
            .filter((item) => item.bill.account === account && item.amount < 0n)
            .map((item) => item.bill);
          shortages.set(account, { day, gap: -p.closing, bills });
        }
        if (-p.closing > p.gap) {
          p.gap = -p.closing;
          p.lowDay = day;
        }
      }
      projections.set(account, p);
    }
  }
  return {
    income,
    outgoing,
    net: income - outgoing,
    calendar: [...calendar.values()],
    projections: [...projections.values()],
    shortages,
  };
}
