import type { NaviExtension } from "naviwealth-sdk/types";

type Period = Pick<NaviExtension.ReviewSummary, "selection" | "current">;
type Reading = NaviExtension.ReviewReading;

function samePeriod(summary: Period, reading: Reading) {
  const a = summary.selection;
  const b = reading.selection;
  return (
    a.period === b.period &&
    a.back === b.back &&
    a.currency === b.currency &&
    summary.current.from === reading.current.from &&
    summary.current.to === reading.current.to
  );
}

/** A fast reading may arrive ahead of its report. Retain the visible period's
 * reading only while the host still exposes an authorized projection. */
export function readingForPeriod(summary?: Period, reading?: Reading, last?: Reading) {
  if (!summary || !reading) {
    return undefined;
  }
  if (samePeriod(summary, reading)) {
    return reading;
  }
  return last && samePeriod(summary, last) ? last : undefined;
}
