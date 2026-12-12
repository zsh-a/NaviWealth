import type { NaviExtension } from "naviwealth-sdk/types";

export type TimelineItem =
  | { type: "day"; key: string; day: string; detail?: NaviExtension.RecordDay }
  | {
      type: "record";
      key: string;
      day: string;
      row: NaviExtension.RecordRow;
      index: number;
      singleMeal: boolean;
      last: boolean;
    };
export type TimelineProjection = { items: TimelineItem[]; headers: number[] };

/** Flatten the ordered pages into individual native list cells. The day header
 * appears once, even when its rows straddle two or more pages. Preserve cell
 * data identity on append so existing rows (especially photos) stay mounted. */
export function timelineItems(
  pages: readonly NaviExtension.RecordsResult[],
  previous?: TimelineProjection,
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
    if (first) {
      const key = `day:${day}`;
      const prior = old.get(key);
      headers.push(items.length);
      items.push(
        prior?.type === "day" && prior.detail === detail
          ? prior
          : { type: "day", key, day, detail },
      );
    }
    const key = `record:${row.record.kind}:${row.record.id}`;
    // A page boundary isn't the end of a day. Only the complete day index can
    // establish that its displayed energy is exactly this one meal.
    const singleMeal =
      detail?.records === 1 && row.summary.type === "meal" && detail.kcal === row.summary.kcal;
    const prior = old.get(key);
    items.push(
      prior?.type === "record" &&
        prior.row === row &&
        prior.index === index &&
        prior.singleMeal === singleMeal &&
        prior.last === last
        ? prior
        : { type: "record", key, day, row, index, singleMeal, last },
    );
  }
  return { items, headers };
}
