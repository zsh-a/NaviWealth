import { sameSnapshot } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";

export type TimelineItem = {
  key: string;
  row: NaviExtension.RecordRow;
  index: number;
  last: boolean;
};
export type TimelineDay = {
  day: string;
  detail?: NaviExtension.RecordDay;
  items: TimelineItem[];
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
export function timelineDays(
  pages: readonly NaviExtension.RecordsResult[],
  previous: TimelineDay[] = [],
): TimelineDay[] {
  const rows = pages.flatMap((result) => result.page.items);
  const summaries = new Map<string, NaviExtension.RecordDay>();
  for (const result of pages) {
    for (const day of result.index?.days ?? []) {
      if (!summaries.has(day.day)) {
        summaries.set(day.day, day);
      }
    }
  }
  const old = new Map(previous.map((group) => [group.day, group]));
  const days: TimelineDay[] = [];
  for (let start = 0; start < rows.length; ) {
    const day = rows[start].record.day;
    let end = start + 1;
    while (end < rows.length && rows[end].record.day === day) {
      end++;
    }
    const prior = old.get(day);
    const detail = summaries.get(day);
    const items: TimelineItem[] = [];
    let unchanged = prior?.items.length === end - start && sameSnapshot(prior.detail, detail);
    for (let index = start; index < end; index++) {
      const row = rows[index];
      const key = `record:${row.record.kind}:${row.record.id}`;
      const before = prior?.items[index - start];
      const last = index === end - 1;
      if (
        before?.key === key &&
        before.index === index &&
        before.last === last &&
        sameSnapshot(before.row, row)
      ) {
        items.push(before);
      } else {
        items.push({ key, row, index, last });
        unchanged = false;
      }
    }
    days.push(unchanged && prior ? prior : { day, detail, items });
    start = end;
  }
  return days;
}
