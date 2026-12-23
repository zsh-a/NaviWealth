import { DetailPage } from "naviwealth-sdk/assets/detail";
import { ASSET_PERIODS, Caption, MoneyMetric, Stack } from "naviwealth-sdk/assets/ui";
import { ChartRange } from "naviwealth-sdk/charts/range";
import { ReadoutSlot } from "naviwealth-sdk/charts/readout";
import { type Inspection, InteractiveTrend } from "naviwealth-sdk/charts/trend";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignText,
  palette,
  toneColor,
  useLoadingHint,
  useSwitchHint,
} from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, Text, View } from "nsh";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";
import { useMovement } from "./movement";

export type HistoryPoint = { day: string; minor: string | null };
export type PeriodComparison = {
  value: string;
  from: string;
  baseline: string;
  day: string;
  currency: string;
  label?: string;
};

export type HeroPeriod = NaviExtension.HoldingPeriod;

/** Days before today, so the first point is the range's baseline. */
const SPAN: Record<Exclude<HeroPeriod, "all" | "year-to-date">, number> = {
  week: 7,
  month: 30,
  quarter: 90,
  year: 365,
};
export type HeroHistory = {
  period: HeroPeriod;
  from: string;
  trend: NaviExtension.PortfolioHistoryPoint[];
};

/** The day a range is measured from; the complete history has none. */
export function periodStart(period: HeroPeriod, today: string): string | null {
  return period === "all"
    ? null
    : period === "year-to-date"
      ? shiftDay(`${today.slice(0, 4)}-01-01`, -1)
      : shiftDay(today, -SPAN[period]);
}

/** A year or less is read daily; the complete history arrives sampled. */
export function heroQuery(period: HeroPeriod, today: string): NaviExtension.Query {
  const one = { offset: 0, limit: 1 };
  const from = periodStart(period, today);
  return from === null
    ? { type: "asset-history", period: "all", page: one, gaps: one }
    : { type: "portfolio-history", from, to: today };
}

export function heroHistory(
  result: NaviExtension.PortfolioHistory | NaviExtension.AssetHistoryResult | undefined,
  requested: HeroPeriod,
): HeroHistory | undefined {
  if (!result) {
    return undefined;
  }
  if ("trend" in result) {
    return { period: "all", from: result.from, trend: result.trend };
  }
  const span = result.points.length - 1;
  const fixed = (Object.keys(SPAN) as (keyof typeof SPAN)[]).find((key) => SPAN[key] === span);
  // On a few days a year, this year spans exactly one of the fixed ranges.
  const thisYear = result.from.endsWith("-12-31") && (!fixed || requested === "year-to-date");
  return {
    period: thisYear ? "year-to-date" : (fixed ?? "month"),
    from: result.from,
    trend: result.points,
  };
}

/** Valuations from the first complete day; later gaps stay explicit. */
export function observedHistory(history: HeroHistory | undefined): HistoryPoint[] {
  const rows = (history?.trend ?? []).map((point) => ({ day: point.day, minor: point.net_minor }));
  const first = rows.findIndex((point) => point.minor !== null);
  return first < 0 ? [] : rows.slice(first);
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
export function Comparison(props: PeriodComparison) {
  const p = palette();
  const movement = useMovement();
  const tone = () => movement(props.value);
  const percent = computed(() => percentChange(props.value, props.baseline));
  return (
    <View
      style={{ flexDirection: "row", alignItems: "baseline", minWidth: 0, flexShrink: 1, gap: 6 }}
    >
      <View style={{ flexShrink: 1, minWidth: 0 }}>
        <DesignText
          variant="subhead"
          tone="muted"
          fit
          accessibilityLabel={tr("较 %{from}：%{v}", {
            from: props.from,
            v: formatNativeAmount(props.value, props.currency, true),
          })}
        >
          {/* Color the signed change, not the date it is measured from. */}
          {props.label
            ? `${props.label} `
            : tr("较 %{v}：%{v1}", {
                v: civilDate(
                  props.from,
                  undefined,
                  false,
                  props.day.slice(0, 4) !== props.from.slice(0, 4),
                ),
                v1: "",
              })}
          <Text style={{ color: toneColor(p(), tone()) }}>
            {displayAmount(props.value, props.currency, true)}
          </Text>
        </DesignText>
      </View>
      {percent() && (
        <DesignText variant="caption" tone={tone()}>
          {percent()}
        </DesignText>
      )}
    </View>
  );
}

export function HistoryOverview(props: {
  available: boolean;
  events?: NaviExtension.AssetHistoryBreakdownResult["events"];
  inspection: Signal<Inspection | null>;
  points: HistoryPoint[];
  period: HeroPeriod;
  /** Earlier hosts do not offer the complete range on this page. */
  complete: boolean;
  requested: HeroPeriod;
  changePeriod: (period: HeroPeriod) => void;
  loading: boolean;
  error: string | null;
  retry: () => void;
}): JSX.Element {
  const loading = useLoadingHint(() => props.loading && !props.available);
  const chart = computed(() =>
    props.points.map(({ day, minor }, index) => ({
      marker:
        index === props.points.length - 1
          ? ("latest" as const)
          : props.events?.[day]
            ? ("event" as const)
            : undefined,
      day,
      value: minor === null ? null : chartValue(minor),
      exact: minor,
      amount: minor === null ? null : formatNativeAmount(minor, "CNY"),
    })),
  );
  const safe = computed(() =>
    chart().every((point) => point.exact === null || point.value !== null),
  );
  return (
    <Stack testID="asset-hero-history" gap={0}>
      <If when={props.available}>
        {safe() ? (
          <View sharedBounds="asset:trend" sharedResize="scale">
            <InteractiveTrend
              label={tr("净资产走势")}
              height={164}
              points={chart()}
              compact
              sparse
              headline={props.inspection}
              selectionKey={props.period}
            />
          </View>
        ) : (
          <Caption text={tr("金额超出图表的安全精度；资产历史保留完整金额。")} />
        )}
        {safe() && props.points.some((point) => point.minor === null) && (
          <Caption text={tr("缺失估值日期保留空缺。")} />
        )}
      </If>
      {props.loading && !props.available && (
        <View style={{ height: 164 + 4 + 24, justifyContent: "center", alignItems: "center" }}>
          {loading() && <Caption text={tr("正在读取趋势…")} />}
        </View>
      )}
      {!props.loading && !props.available && !props.error && props.requested !== "month" && (
        <Caption text={tr("本期间可用估值不足两天。")} />
      )}
      {props.error && (
        <>
          <Caption text={props.available ? tr("读取失败 · 保留上次结果") : props.error} />
          <Action label={tr("重试趋势")} run={props.retry} variant="ghost" />
        </>
      )}
      <If when={props.available || props.requested !== "month"}>
        <ChartRange
          controlKey="hero-period"
          label={tr("期间")}
          value={props.requested}
          options={ASSET_PERIODS.filter((item) => props.complete || item.value !== "all")}
          onChange={props.changePeriod}
        />
      </If>
    </Stack>
  );
}

export function interval(from: string, to: string): string {
  const end = civilDate(to, undefined, false, true);
  return from === to
    ? end
    : `${civilDate(from, undefined, false, from.slice(0, 4) !== to.slice(0, 4))} – ${end}`;
}

type HistoryData = NaviExtension.AssetHistoryResult;
export function selectedDay(data: HistoryData, cursor: Inspection | null) {
  if (cursor?.key === data.period) {
    if (data.cursor?.day === cursor.day) {
      return data.cursor;
    }
    return data.trend.find((point) => point.day === cursor.day) ?? data.latest;
  }
  return data.latest;
}

/** The headline, comparison, inspection marker and next action follow one
 * actual observation. Changing the cursor never changes the selected range. */
export function HistoryPage(props: {
  children?: JSX.Element;
  changePeriod: (value: NaviExtension.AssetHistoryPeriod) => void;
  data: HistoryData;
  inspection: Signal<Inspection | null>;
  requested: NaviExtension.AssetHistoryPeriod;
  resource: AssetPages<unknown>;
  /** Days with an immutable snapshot of what was then recorded. */
  saved: ReadonlySet<string>;
}) {
  const data = () => props.data;
  const hint = useSwitchHint(props.resource);
  const points = computed(() => {
    const d = data();
    // A long series is sampled. Keep the original cursor and any incomplete
    // endpoint rather than snapping either to a different (complete) day.
    const rows = [...d.trend];
    for (const point of [d.cursor, d.latest]) {
      if (point && !rows.some((item) => item.day === point.day)) {
        rows.push(point);
      }
    }
    return rows
      .sort((a, b) => (a.day < b.day ? -1 : 1))
      .map(({ day, net_minor: minor }) => ({
        day,
        value: chartValue(minor),
        exact: minor,
        amount: minor === null ? null : formatNativeAmount(minor, "CNY"),
        marker: props.saved.has(day) ? ("saved" as const) : undefined,
      }));
  });
  const safe = computed(() => points().every((p) => p.amount === null || p.value !== null));
  // Changes to a range update the existing plot and gesture surface in place.
  const drawable = computed(() => data().complete_days >= 2 && safe());
  const current = computed(() => selectedDay(data(), props.inspection()));
  const historical = () => current()?.day !== data().latest?.day;
  /** The chosen day's own change, or the whole range while none is chosen. */
  const change = () => {
    const start = data().baseline;
    const end = current();
    if (!end || !start || start.net_minor === null || end.net_minor === null) {
      return <Caption text={tr("期初或期末估值不完整，无法计算变化。")} />;
    }
    if (start.day === end.day) {
      return <Caption text={tr("区间起点")} />;
    }
    const before = points()[points().findIndex((point) => point.day === end.day) - 1];
    const from =
      historical() && before?.day === shiftDay(end.day, -1) && before.exact
        ? { day: before.day, minor: before.exact, label: tr("当日") }
        : { day: start.day, minor: start.net_minor, label: undefined };
    const { period, to } = data();
    const whole =
      !historical() &&
      period !== "comparison" &&
      period !== "day" &&
      start.day === periodStart(period, to)
        ? ASSET_PERIODS.find((item) => item.value === period)?.label
        : undefined;
    const delta =
      from.label || historical()
        ? (BigInt(end.net_minor) - BigInt(from.minor)).toString()
        : data().change_minor;
    return delta === null ? (
      <Caption text={tr("完整金额保留，期间变动超出可计算范围。")} />
    ) : (
      <Comparison
        value={delta}
        from={from.day}
        baseline={from.minor}
        day={end.day}
        currency="CNY"
        label={from.label ?? whole}
      />
    );
  };
  return (
    <DetailPage
      testID="native-asset-history"
      summary={() => {
        const point = current();
        if (!point) {
          return <Caption text={tr("本区间没有账本历史。")} />;
        }
        return (
          <Stack gap={4}>
            <DesignText
              variant="subhead"
              fit
              testID="trend-date"
              accessibilityLabel={point.day}
              tone={historical() ? "accent" : "muted"}
            >
              {civilDate(point.day, undefined, false, true)}
              {point.net_minor === null ? tr(" · 当日缺少估值") : ""}
            </DesignText>
            <View sharedBounds="asset:net-worth">
              <ReadoutSlot variant="display">
                <MoneyMetric
                  minor={point.net_minor}
                  currency="CNY"
                  scale="display"
                  testID="extension-trend-readout"
                />
              </ReadoutSlot>
            </View>
            <ReadoutSlot variant="subhead">{change()}</ReadoutSlot>
          </Stack>
        );
      }}
      chart={
        <>
          <If when={drawable()}>
            <View sharedBounds="asset:trend" sharedResize="scale">
              <InteractiveTrend
                label={tr("资产估算趋势")}
                height={200}
                points={points()}
                selectionKey={data().period}
                headline={props.inspection}
                compact
                sparse
              />
            </View>
          </If>
          {!safe() && <Caption text={tr("金额超出图表的安全精度，原始金额见每日记录。")} />}
          <ChartRange
            controlKey="history-period"
            label={tr("期间")}
            value={props.requested}
            options={ASSET_PERIODS}
            onChange={props.changePeriod}
          />
        </>
      }
      notes={
        <If when={hint()}>
          <Caption text={tr("正在更新 · 显示上次结果")} />
        </If>
      }
    >
      {props.children}
    </DetailPage>
  );
}
