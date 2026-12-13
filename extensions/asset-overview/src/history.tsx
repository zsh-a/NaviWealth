import { signedNativeAmount } from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ASSET_PERIODS,
  AssetActions,
  Caption,
  Choice,
  InteractiveTrend,
  MoneyMetric,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignIcon, DesignText, FocusBand, Tabs } from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, View } from "nsh";
import { Button } from "nsh/base";
import { tr } from "./i18n";

const PERIODS = [
  { value: "week", label: tr("7天"), days: 7 },
  // Match the native default comparison's civil-day endpoints.
  { value: "month", label: tr("30天"), days: 31 },
  { value: "quarter", label: tr("90天"), days: 90 },
  { value: "year", label: tr("1年"), days: 365 },
  { value: "year-to-date", label: tr("今年"), days: 366 },
] as const;
export type HistoryPeriod = (typeof PERIODS)[number]["value"];
const HERO_OPTIONS = [
  ...PERIODS.map((item) => ({ value: item.value, label: item.label, id: `hero-${item.value}` })),
];
export type HistoryPoint = { day: string; minor: string | null };
export type PeriodComparison = {
  value: string;
  from: string;
  baseline: string;
  day: string;
  currency: string;
};

/** All hero periods are slices of one authorized, dated 366-day series. */
export function historyWindow(
  history: NaviExtension.PortfolioHistory | undefined,
  period: HistoryPeriod,
): HistoryPoint[] {
  if (!history) {
    return [];
  }
  const from = historyFrom(history.to, period);
  return history.points
    .filter((point) => point.day >= from && point.day <= history.to)
    .map((point) => ({
      day: point.day,
      minor: point.status === "complete" ? point.net_minor : null,
    }));
}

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
function chartValue(minor: string | null): number | null {
  if (minor === null) {
    return null;
  }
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
export function Comparison(props: PeriodComparison & { linked?: boolean }) {
  const action = AssetActions();
  const tone = computed(() => {
    const amount = BigInt(props.value);
    return amount > 0n ? "gain" : amount < 0n ? "loss" : "muted";
  });
  const percent = computed(() => percentChange(props.value, props.baseline));
  const details = (
    <View style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 6 }}>
      <DesignText
        variant="subhead"
        tone={tone()}
        accessibilityLabel={tr("较 %{from}：%{v}", {
          from: props.from,
          v: signedNativeAmount(props.value, props.currency),
        })}
      >
        {tr("较 %{v}：%{v1}", {
          v: civilDate(
            props.from,
            undefined,
            false,
            props.day.slice(0, 4) !== props.from.slice(0, 4),
          ),
          v1: displayAmount(props.value, props.currency, true),
        })}
      </DesignText>
      {percent() && (
        <DesignText variant="caption" tone={tone()}>
          {percent()}
        </DesignText>
      )}
    </View>
  );
  if (!props.linked) {
    return <View style={{ minHeight: 48, justifyContent: "center" }}>{details}</View>;
  }
  return (
    <Button
      testID="extension-action-hero-comparison"
      activeStyle={{ opacity: 0.72 }}
      onPress={() => action("tool-asset-history", { tool: "asset-history" })}
      style={{
        width: "100%",
        minHeight: 48,
        paddingVertical: 6,
        backgroundColor: "transparent",
        flexDirection: "row",
        flexWrap: "wrap",
        justifyContent: "space-between",
        alignItems: "center",
        gap: 6,
      }}
    >
      {details}
      <DesignIcon icon="chevron" size={15} tone="muted" />
    </Button>
  );
}

export function HistoryOverview(props: {
  period: HistoryPeriod;
  available: boolean;
  inspection: Signal<Inspection | null>;
  past?: HistoryPoint;
  points: HistoryPoint[];
  comparison: PeriodComparison | null;
  loading: boolean;
  error: string | null;
  retry: () => void;
}): JSX.Element {
  const action = AssetActions();
  const observed = computed(() => {
    const first = props.points.findIndex((point) => point.minor !== null);
    return first < 0 ? [] : props.points.slice(first);
  });
  const chart = computed(() =>
    observed().map(({ day, minor }) => ({
      day,
      value: minor === null ? null : chartValue(minor),
      amount: minor === null ? null : formatNativeAmount(minor, "CNY"),
    })),
  );
  const safe = computed(() =>
    observed().every((point, i) => point.minor === null || chart()[i].value !== null),
  );
  const comparison = computed<PeriodComparison | null>(() => {
    // Only the native 30-day comparison can open the matching breakdown.
    if (props.period === "month" && !props.past) {
      return props.comparison;
    }
    const start = observed()[0];
    const end = props.past ?? observed().at(-1);
    if (start?.minor == null || end?.minor == null || start.day === end.day) {
      return null;
    }
    return {
      value: (BigInt(end.minor) - BigInt(start.minor)).toString(),
      from: start.day,
      baseline: start.minor,
      day: end.day,
      currency: "CNY",
    };
  });
  const ready = computed(() => safe() && observed().filter((p) => p.minor !== null).length >= 2);
  return (
    <Stack testID="asset-hero-history" gap={0}>
      {() => {
        const value = comparison();
        if (value) {
          return <Comparison {...value} linked={!props.past && props.period === "month"} />;
        }
        return (
          props.past && (
            <View style={{ minHeight: 48, justifyContent: "center" }}>
              <Caption text={props.past.minor === null ? tr("无法比较") : tr("区间起点")} />
            </View>
          )
        );
      }}
      <If when={props.available}>
        {ready() ? (
          <InteractiveTrend
            label={tr("净资产走势")}
            height={128}
            points={chart()}
            compact
            headline={props.inspection}
            selectionKey={props.period}
          />
        ) : (
          <Caption
            text={
              safe()
                ? tr("本期间可用估值不足两天。")
                : tr("金额超出图表的安全精度；资产历史保留完整金额。")
            }
          />
        )}
        {ready() && observed().some((point) => point.minor === null) && (
          <Caption text={tr("缺失估值日期保留空缺。")} />
        )}
        <Tabs
          selected={props.period}
          options={HERO_OPTIONS}
          onChange={(value) => {
            props.inspection.set(null);
            action(`hero-${value}`);
          }}
        />
      </If>
      {props.loading && !props.available && <Caption text={tr("正在读取趋势…")} />}
      {props.error && (
        <>
          <Caption text={props.available ? tr("读取失败 · 保留上次结果") : props.error} />
          <Action label={tr("重试趋势")} run={props.retry} variant="ghost" />
        </>
      )}
    </Stack>
  );
}

export function interval(from: string, to: string): string {
  const end = civilDate(to, undefined, false, true);
  return from === to
    ? end
    : `${civilDate(from, undefined, false, from.slice(0, 4) !== to.slice(0, 4))} – ${end}`;
}

type HistoryData = NaviExtension.AssetHistoryResult | NaviExtension.SnapshotHistoryResult;
type Observation = { day: string; net_minor: string | null };
export function selectedDay(data: HistoryData, cursor: Inspection | null) {
  if (cursor?.key === data.period) {
    if ("cursor" in data && data.cursor?.day === cursor.day) {
      return data.cursor;
    }
    return data.trend.find((point) => point.day === cursor.day) ?? data.latest;
  }
  return data.latest;
}

/** The headline, comparison, inspection marker and next action follow one
 * actual observation. Changing the cursor never changes the selected range. */
export function HistoryPlot(props: {
  data: HistoryData;
  inspection: Signal<Inspection | null>;
  comparison?: boolean;
  requested: NaviExtension.AssetHistoryPeriod;
  pending: boolean;
}) {
  const data = () => props.data;
  const saved = () => "days" in data();
  const total = () => {
    const d = data();
    return "days" in d ? d.days : d.points.total;
  };
  const complete = () => {
    const d = data();
    return "complete_days" in d ? d.complete_days : d.days - d.gaps.total;
  };
  const options = props.comparison
    ? [...ASSET_PERIODS, { value: "comparison", label: tr("本次对比"), shortLabel: tr("本期") }]
    : ASSET_PERIODS;
  const points = computed(() => {
    const d = data();
    // A long series is sampled. Keep the original cursor and any incomplete
    // endpoint rather than snapping either to a different (complete) day.
    const rows: Observation[] = [...d.trend];
    for (const point of ["cursor" in d ? d.cursor : null, d.latest]) {
      if (point && !rows.some((item) => item.day === point.day)) {
        rows.push(point);
      }
    }
    return rows
      .sort((a, b) => (a.day < b.day ? -1 : 1))
      .map(({ day, net_minor: minor }) => ({
        day,
        value: chartValue(minor),
        amount: minor === null ? null : formatNativeAmount(minor, "CNY"),
      }));
  });
  const safe = computed(() => points().every((p) => p.amount === null || p.value !== null));
  // Changes to a range update the existing plot and gesture surface in place.
  const drawable = computed(() => complete() >= 2 && safe());
  const current = computed(() => selectedDay(data(), props.inspection()));
  const historical = () => current()?.day !== data().latest?.day;
  const change = () => {
    const start = data().baseline,
      end = current();
    if (!end || !start || start.net_minor === null || end.net_minor === null) {
      return tr("期初或期末估值不完整，无法计算变化。");
    }
    if (start.day === end.day) {
      return tr("区间起点");
    }
    const delta = historical()
      ? (BigInt(end.net_minor) - BigInt(start.net_minor)).toString()
      : data().change_minor;
    return delta === null
      ? tr("完整金额保留，期间变动超出可计算范围。")
      : tr("较 %{day}：%{v}", {
          day: civilDate(
            start.day,
            undefined,
            false,
            start.day.slice(0, 4) !== end.day.slice(0, 4),
          ),
          v: displayAmount(delta, "CNY", true),
        });
  };
  return (
    <FocusBand gap={8}>
      {() => {
        const point = current(),
          end = data().latest;
        if (!point || !end) {
          return (
            <Caption
              text={
                saved()
                  ? total()
                    ? tr("本期间尚无完整观测。")
                    : tr("本期间尚无留存快照。")
                  : tr("本区间没有账本历史。")
              }
            />
          );
        }
        return (
          <Stack gap={4}>
            <View
              style={{
                flexDirection: "row",
                alignItems: "baseline",
                flexWrap: "wrap",
                justifyContent: "space-between",
                columnGap: 6,
              }}
            >
              <DesignText
                variant="subhead"
                testID="trend-date"
                accessibilityLabel={point.day}
                tone={historical() ? "accent" : "muted"}
              >
                {civilDate(point.day, undefined, false, true)}
              </DesignText>
              <Caption
                text={
                  point.net_minor === null
                    ? tr("当日缺少估值")
                    : saved()
                      ? tr("完整留存净值")
                      : tr("估算净资产")
                }
              />
            </View>
            <MoneyMetric
              minor={point.net_minor}
              currency="CNY"
              scale="display"
              testID="extension-trend-readout"
            />
            <View
              style={{
                flexDirection: "row",
                flexWrap: "wrap",
                justifyContent: "space-between",
                columnGap: 8,
              }}
            >
              <Caption text={change()} />
              {historical() && (
                <Caption
                  text={tr("期末 %{day} · %{v}", {
                    day: civilDate(end.day),
                    v:
                      end.net_minor === null ? tr("无法估值") : displayAmount(end.net_minor, "CNY"),
                  })}
                />
              )}
            </View>
          </Stack>
        );
      }}
      <If when={drawable()}>
        <InteractiveTrend
          label={saved() ? tr("完整留存净值") : tr("资产估算趋势")}
          points={points()}
          selectionKey={data().period}
          headline={props.inspection}
          compact
          sparse
        />
      </If>
      {!safe() && <Caption text={tr("金额超出图表的安全精度，原始金额见每日记录。")} />}
      <Choice
        controlKey={saved() ? "snapshot-period" : "history-period"}
        label={tr("期间")}
        value={props.requested}
        options={options}
      />
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          justifyContent: "space-between",
          alignItems: "baseline",
          columnGap: 6,
        }}
      >
        <DesignText
          variant="caption"
          tone="muted"
          accessibilityLabel={`${data().from} — ${data().to}`}
        >
          {interval(data().from, data().to)}
        </DesignText>
        <Caption
          text={tr("%{complete_days}/%{total} 日完整%{v}", {
            complete_days: complete(),
            total: total(),
            v: props.pending ? tr(" · 上次结果") : "",
          })}
        />
      </View>
      {complete() > data().trend.length && (
        <Caption text={tr("图表按日期抽样，明细包含全部记录。")} />
      )}
    </FocusBand>
  );
}
