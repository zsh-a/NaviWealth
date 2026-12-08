import { signedNativeAmount } from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import { Caption, InteractiveTrend, Segments, Stack } from "naviwealth-sdk/assets/ui";
import { shiftDay } from "naviwealth-sdk/dates";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { View } from "nsh";

const PERIODS = [
  { value: "week", label: "7天", days: 7 },
  // Match the native default comparison's civil-day endpoints.
  { value: "month", label: "30天", days: 31 },
  { value: "quarter", label: "90天", days: 90 },
  { value: "year", label: "1年", days: 365 },
  { value: "year-to-date", label: "今年", days: 366 },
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
  if (period === "year-to-date") {
    return `${today.slice(0, 4)}-01-01`;
  }
  if (period === "year") {
    const date = new Date(`${today}T00:00:00Z`);
    date.setUTCFullYear(date.getUTCFullYear() - 1);
    return shiftDay(date.toISOString().slice(0, 10), 1);
  }
  const days = PERIODS.find((item) => item.value === period)?.days ?? 31;
  return shiftDay(today, 1 - days);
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

function percentChange(change: string, baseline: string): string | null {
  const amount = BigInt(change),
    base = BigInt(baseline);
  if (base <= 0n) {
    return null;
  }
  const magnitude = amount < 0n ? -amount : amount;
  const tenths = (magnitude * 1000n + base / 2n) / base;
  return `${amount < 0n ? "−" : amount > 0n ? "+" : ""}${tenths / 10n}.${tenths % 10n}%`;
}
export function Comparison(props: {
  value: string;
  from: string;
  baseline: string;
  day: string;
  currency: string;
}) {
  const amount = BigInt(props.value);
  const percent = percentChange(props.value, props.baseline);
  return (
    <View
      style={{
        flexDirection: "row",
        flexWrap: "wrap",
        justifyContent: "space-between",
        alignItems: "baseline",
        gap: 6,
      }}
    >
      <View style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 6 }}>
        <DesignText
          variant="subhead"
          tone={amount > 0n ? "positive" : amount < 0n ? "danger" : "muted"}
          accessibilityLabel={`较 ${props.from}：${signedNativeAmount(props.value, props.currency)}`}
        >{`较 ${props.from}：${displayAmount(props.value, props.currency, true)}`}</DesignText>
        {percent && (
          <DesignText
            variant="caption"
            tone={amount > 0n ? "positive" : amount < 0n ? "danger" : "muted"}
          >
            {percent}
          </DesignText>
        )}
      </View>
      <DesignText variant="caption" tone="muted">
        {props.day.slice(5)}
      </DesignText>
    </View>
  );
}

export function HistoryOverview(props: {
  period: HistoryPeriod;
  points: HistoryPoint[];
}): JSX.Element {
  return () => {
    const { period, points } = props;
    const first = points.findIndex((point) => point.minor !== null);
    const observed = first < 0 ? [] : points.slice(first);
    const chart = observed.map(({ day, minor }) => ({
      day,
      value: minor === null ? null : chartValue(minor),
      amount: minor === null ? null : formatNativeAmount(minor, "CNY"),
    }));
    const safe = observed.every((point, i) => point.minor === null || chart[i].value !== null);
    const start = observed[0];
    const end = observed[observed.length - 1];
    return (
      <Stack>
        {period !== "month" &&
          start?.minor != null &&
          end?.minor != null &&
          start.day !== end.day && (
            <Comparison
              value={(BigInt(end.minor) - BigInt(start.minor)).toString()}
              from={start.day}
              baseline={start.minor}
              day={end.day}
              currency="CNY"
            />
          )}
        {chart.length >= 2 && first >= 0 && safe && (
          <InteractiveTrend
            label="净资产走势"
            points={chart}
            compact={true}
            selectionKey={period}
          />
        )}
        {!safe && <Caption text="金额超出图表的安全精度；资产历史保留完整金额。" />}
        {points.length > 0 && observed.length === 0 && <Caption text="本期间暂无完整估值。" />}
        {observed.some((point) => point.minor === null) && (
          <Caption text="缺失估值日期保留空缺。" />
        )}
        <Segments
          options={[
            ...PERIODS.map((item) => ({
              label: item.label,
              selected: item.value === period,
              action: `hero-${item.value}`,
            })),
            {
              label: "全部 ›",
              selected: false,
              action: "hero-full-history",
              payload: { tool: "asset-history-all" },
            },
          ]}
        />
      </Stack>
    );
  };
}
