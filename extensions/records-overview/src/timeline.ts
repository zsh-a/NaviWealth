import { sameSnapshot } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";

export type TimelineItem = {
  key: string;
  row: NaviExtension.RecordRow;
  index: number;
  last: boolean;
  payment?: NaviExtension.RecordRow;
  repeated?: boolean;
};
export type TimelineDay = {
  day: string;
  detail?: NaviExtension.RecordDay;
  items: TimelineItem[];
  raw: TimelineItem[];
};

// A handful of rows can share the date's recycled cell. Use the full-day
// count so a dense day starts virtualized even at a query page boundary.
export function dense(day: TimelineDay | undefined) {
  return !!day && Math.max(day.items.length, day.detail?.records ?? 0) > 4;
}

/** A day holding nothing but a weight reads as one line, not as a chapter. */
export function loneWeight(day: TimelineDay) {
  return (
    day.items.length === 1 && day.detail?.records === 1 && day.items[0].row.record.kind === "weight"
  );
}

/** One sticky scope per date, even when a day spans several query pages.
 * Keep unchanged days and their photo rows stable across appends and refreshes. */
type Timeline = {
  pages: readonly NaviExtension.RecordsResult[];
  days: TimelineDay[];
  count: number;
};

// Pair only rows already loaded for this date. A page boundary may expose
// a payment before its meal; it stays visible until both are available.
function present(rows: TimelineItem[]) {
  const meals = new Set(
    rows.filter((item) => item.row.record.kind === "meal").map((item) => item.row.record.id),
  );
  const linked = new Map<string, NaviExtension.RecordRow>();
  const counts = new Map<string, number>();
  const visible = rows.filter(({ row }) => {
    if (row.linked_meal && meals.has(row.linked_meal)) {
      linked.set(row.linked_meal, row);
      return false;
    }
    const title = `${row.record.kind}:${row.title}`;
    counts.set(title, (counts.get(title) ?? 0) + 1);
    return true;
  });
  return visible.map((item, i) => {
    const payment = item.row.record.kind === "meal" ? linked.get(item.row.record.id) : undefined;
    const repeated = (counts.get(`${item.row.record.kind}:${item.row.title}`) ?? 0) > 1;
    const last = i === visible.length - 1;
    if (!payment && !repeated && last === item.last) {
      return item;
    }
    return { ...item, payment, repeated, last };
  });
}

export function timelineDays(
  pages: readonly NaviExtension.RecordsResult[],
  previous?: Timeline,
): Timeline {
  // The query retains immutable pages on append. Only the boundary date
  // can span both prefixes; a refreshed page must reconcile by row instead.
  const prefix =
    previous &&
    previous.pages.length <= pages.length &&
    previous.pages.every((page, i) => page === pages[i])
      ? previous
      : undefined;
  if (prefix && prefix.pages.length === pages.length) {
    return prefix;
  }
  const fresh = prefix ? pages.slice(prefix.pages.length) : pages;
  const rows = fresh.flatMap((result) => result.page.items);
  const offset = prefix?.count ?? 0;
  const summaries = new Map<string, NaviExtension.RecordDay>();
  for (const result of fresh) {
    for (const day of result.index?.days ?? []) {
      if (!summaries.has(day.day)) {
        summaries.set(day.day, day);
      }
    }
  }
  const old = prefix ? undefined : new Map(previous?.days.map((group) => [group.day, group]));
  const days = prefix ? prefix.days.slice() : [];
  for (let start = 0; start < rows.length; ) {
    const day = rows[start].record.day;
    let end = start + 1;
    while (end < rows.length && rows[end].record.day === day) {
      end++;
    }
    const boundary = days.at(-1)?.day === day ? days.pop() : undefined;
    const prior = old?.get(day);
    const detail = boundary?.detail ?? summaries.get(day);
    const items: TimelineItem[] = boundary ? boundary.raw.slice() : [];
    if (boundary) {
      const last = items.length - 1;
      items[last] = { ...items[last], last: false };
    }
    let unchanged = prior?.raw.length === end - start && sameSnapshot(prior.detail, detail);
    for (let index = start; index < end; index++) {
      const row = rows[index];
      const key = `record:${row.record.kind}:${row.record.id}`;
      const before = prior?.raw[index - start];
      const last = index === end - 1;
      if (
        before?.key === key &&
        before.index === offset + index &&
        before.last === last &&
        sameSnapshot(before.row, row)
      ) {
        items.push(before);
      } else {
        items.push({ key, row, index: offset + index, last });
        unchanged = false;
      }
    }
    days.push(unchanged && prior ? prior : { day, detail, raw: items, items: present(items) });
    start = end;
  }
  return { pages, days, count: offset + rows.length };
}
