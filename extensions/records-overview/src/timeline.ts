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
    const byKey = new Map(prior?.items.map((item) => [item.key, item]));
    const items = rows.slice(start, end).map((row, offset) => {
      const key = `record:${row.record.kind}:${row.record.id}`;
      const before = byKey.get(key);
      const index = start + offset;
      const last = index === end - 1;
      if (before && sameSnapshot(before.row, row)) {
        return before.index === index && before.last === last ? before : { ...before, index, last };
      }
      return { key, row, index, last };
    });
    const group = { day, detail: summaries.get(day), items };
    days.push(prior && sameSnapshot(prior, group) ? prior : group);
    start = end;
  }
  return days;
}
