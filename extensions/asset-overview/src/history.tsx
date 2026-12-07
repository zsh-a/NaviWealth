import { shiftDay } from "../../sdk/dates";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { signedNativeAmount } from "./format";

const PERIODS = [
  { value: "week", label: "7天", days: 7 },
  // Match the native default comparison's civil-day endpoints.
  { value: "month", label: "30天", days: 31 },
  { value: "quarter", label: "90天", days: 90 },
] as const;
export type HistoryPeriod = (typeof PERIODS)[number]["value"];
export type HistoryPoint = { day: string; minor: string | null };

export function periodFrom(value: NaviExtension.Json | undefined): HistoryPeriod {
  return PERIODS.find((period) => period.value === value)?.value ?? "month";
}

export function historyAction(action: string): HistoryPeriod | undefined {
  return PERIODS.find((period) => action === `hero-${period.value}`)?.value;
}

export function historyFrom(today: string, period: HistoryPeriod): string {
  const days = PERIODS.find((item) => item.value === period)?.days ?? 31;
  return shiftDay(today, 1 - days);
}

/** A mount-local intermediate query result, not a financial record or cache.
 * The native host validates the result and grants before we receive it. */
export function historyPoints(
  state: Readonly<NaviExtension.State>,
  today: string,
  period: HistoryPeriod,
): HistoryPoint[] {
  const points = state["hero-history"];
  if (state["hero-history-day"] !== today || !Array.isArray(points)) {
    return [];
  }
  const from = historyFrom(today, period);
  if (points.length > 90) {
    return [];
  }
  const result: HistoryPoint[] = [];
  for (const [index, point] of points.entries()) {
    if (
      point === null ||
      typeof point !== "object" ||
      Array.isArray(point) ||
      point.day !== shiftDay(from, index) ||
      (point.minor !== null &&
        (typeof point.minor !== "string" || !/^-?\d{1,19}$/.test(point.minor)))
    ) {
      return [];
    }
    result.push({ day: point.day, minor: point.minor });
  }
  return result[result.length - 1]?.day === today ? result : [];
}

/** Only chart geometry uses floating point; exact cents stay in text. */
function chartValue(minor: string): number | null {
  const exact = BigInt(minor);
  const limit = 100_000_000_000_000n;
  if (exact < -limit || exact > limit) {
    return null;
  }
  const value = Number(exact) / 100;
  return BigInt(Math.round(value * 100)) === exact ? value : null;
}

export function HistoryOverview({
  period,
  points,
}: {
  period: HistoryPeriod;
  points: HistoryPoint[];
}): JSX.Element {
  const first = points.findIndex((point) => point.minor !== null);
  const observed = first < 0 ? [] : points.slice(first);
  const chart = points.map(({ day, minor }) => ({
    day,
    value: minor === null ? null : chartValue(minor),
  }));
  const safe = points.every((point, i) => point.minor === null || chart[i].value !== null);
  const start = observed[0];
  const end = observed[observed.length - 1];
  return (
    <stack>
      {period !== "month" &&
        start?.minor != null &&
        end?.minor != null &&
        start.day !== end.day && (
          <text
            text={`较 ${start.day}：${signedNativeAmount((BigInt(end.minor) - BigInt(start.minor)).toString(), "CNY")}`}
          />
        )}
      {chart.length >= 2 && first >= 0 && safe && (
        <sparkline label="净资产走势" unit="CNY" points={chart} compact={true} />
      )}
      {!safe && <text text="金额超出图表的安全精度；资产历史保留完整金额。" />}
      {points.length > 0 && observed.length === 0 && <text text="本期间暂无完整估值。" />}
      {first >= 0 && points.some((point) => point.minor === null) && (
        <text text="缺失估值日期保留空缺。" />
      )}
      <segments
        options={PERIODS.map((item) => ({
          label: item.label,
          selected: item.value === period,
          action: `hero-${item.value}`,
        }))}
      />
    </stack>
  );
}
