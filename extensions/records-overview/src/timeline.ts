import { sameSnapshot } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";

export type TimelineItem =
  | { type: "day"; key: string; day: string; detail?: NaviExtension.RecordDay }
  | {
      type: "record";
      key: string;
      day: string;
      row: NaviExtension.RecordRow;
      index: number;
      last: boolean;
    };
export type TimelineProjection = { items: TimelineItem[]; headers: number[] };

/** Flatten the ordered pages into individual native list cells. The day header
 * appears once, even when its rows straddle two or more pages. Preserve cell
 * data identity on append and refresh so existing rows (especially photos) stay mounted. */
export function timelineItems(
  pages: readonly NaviExtension.RecordsResult[],
  previous?: TimelineProjection,
  focused = false,
): TimelineProjection {
  const rows = pages.flatMap((result) => result.page.items);
  const summaries = new Map<string, NaviExtension.RecordDay>();
  for (const result of pages) {
    for (const day of result.index?.days ?? []) {
      if (!summaries.has(day.day)) {
        summaries.set(day.day, day);
      }
    }
  }
  const old = new Map(previous?.items.map((item) => [item.key, item]));
  const items: TimelineItem[] = [];
  const headers: number[] = [];
  for (const [index, row] of rows.entries()) {
    const day = row.record.day;
    const first = index === 0 || rows[index - 1].record.day !== day;
    const last = rows[index + 1]?.record.day !== day;
    const detail = summaries.get(day);
    if (first && !focused) {
      const key = `day:${day}`;
      const prior = old.get(key);
      headers.push(items.length);
      items.push(
        prior?.type === "day" && sameSnapshot(prior.detail, detail)
          ? prior
          : { type: "day", key, day, detail },
      );
    }
    const key = `record:${row.record.kind}:${row.record.id}`;
    const prior = old.get(key);
    const stable = prior?.type === "record" && sameSnapshot(prior.row, row) ? prior : undefined;
    items.push(
      stable && stable.index === index && stable.last === last
        ? stable
        : { type: "record", key, day, row: stable?.row ?? row, index, last },
    );
  }
  return { items, headers };
}
