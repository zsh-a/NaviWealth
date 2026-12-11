import type { NativeData } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";

// Monthly subscriptions are inferred from equal, 27–32 day charges.
// Only an exact owned posting supplies an account identity.
export type Subscription = {
  name: string;
  minor: number;
  account: string | null;
  last: string;
  next: string;
  confirmed?: boolean;
  historical?: boolean;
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
function nextChargeDay(day: string): string {
  const y = +day.slice(0, 4);
  const m = +day.slice(5, 7);
  const d = +day.slice(8, 10);
  const length = new Date(Date.UTC(y, m + 1, 0)).getUTCDate();
  return new Date(Date.UTC(y, m, Math.min(d, length))).toISOString().slice(0, 10);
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
export function accountName(account: string | null) {
  return account ? account.slice(account.indexOf(":") + 1) : tr("账户未知");
}
export function metadataKey(name: string, minor: number) {
  return `subscription-${hash([name, minor])}`;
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

export function detect(transactions: readonly NaviExtension.Txn[]): Subscription[] {
  const byCharge = new Map<string, NaviExtension.Txn[]>();
  for (const t of transactions) {
    if (t.minor < 0 && Number.isSafeInteger(t.minor) && t.payee.trim()) {
      const key = JSON.stringify([t.payee, t.minor, t.account || null]);
      const group = byCharge.get(key);
      if (group) {
        group.push(t);
      } else {
        byCharge.set(key, [t]);
      }
    }
  }
  const subs: Subscription[] = [];
  for (const list of byCharge.values()) {
    if (list.length < 2) {
      continue;
    }
    list.sort((a, b) => a.day.localeCompare(b.day));
    const days = list.map((t) => dayNumber(t.day));
    if (!days.slice(1).every((d, i) => d - days[i] >= 27 && d - days[i] <= 32)) {
      continue;
    }
    const t = list[list.length - 1];
    subs.push({
      name: t.payee,
      minor: -t.minor,
      account: t.account || null,
      last: t.day,
      next: nextChargeDay(t.day),
    });
  }
  return subs.sort((a, b) => b.minor - a.minor);
}
export function subscriptions(data: NativeData): Subscription[] {
  if (!data.permissions.includes("read-finance") || !data.transactions) {
    return [];
  }
  const rows = data.transactions;
  let subs = detect(rows);
  const seen = new Set<string>();
  for (const t of rows) {
    if (t.minor >= 0 || !Number.isSafeInteger(t.minor)) {
      continue;
    }
    const key = metadataKey(t.payee, -t.minor);
    if (seen.has(key)) {
      continue;
    }
    seen.add(key);
    const m = metadata(data.storage[key] ?? null);
    if (!m || m.name !== t.payee || m.minor !== -t.minor) {
      continue;
    }
    const matching = rows.find(
      (r) =>
        r.id === m.newId &&
        r.day === m.newDay &&
        r.payee === m.name &&
        r.minor === -m.minor &&
        r.account === m.to,
    );
    if (matching) {
      // The owner confirmed this observed move, and its exact row still
      // exists in this granted scope. Never invent an active charge after Undo.
      const current = subs.find(
        (s) => s.name === m.name && s.minor === m.minor && s.account === m.to,
      );
      subs = subs.filter(
        (s) =>
          !(
            s.name === m.name &&
            s.minor === m.minor &&
            (s.account === m.from || s.account === m.to)
          ),
      );
      subs.push({
        ...(current || {
          name: m.name,
          minor: m.minor,
          account: m.to,
          last: m.newDay,
          next: nextChargeDay(m.newDay),
        }),
        confirmed: true,
      });
    } else if (data.scope.type === "account" && data.scope.id === m.from) {
      // This scope contains only the old account's rows. Keep their history
      // visible, without claiming the other account is active here.
      subs = subs.map((s) =>
        s.name === m.name && s.minor === m.minor && s.account === m.from
          ? { ...s, historical: true }
          : s,
      );
    }
  }
  return subs.sort((a, b) => b.minor - a.minor);
}

export function activeSubscriptions(data: NativeData): Subscription[] {
  return subscriptions(data).filter((item) => !item.historical);
}

export function monthlyTotalMinor(items: readonly Subscription[]): bigint {
  return items.reduce((sum, item) => sum + BigInt(item.minor), 0n);
}
