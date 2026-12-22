import { DetailPage } from "naviwealth-sdk/assets/detail";
import { signedNativeAmount } from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  type ActionProps,
  ASSET_PERIODS,
  Caption,
  Choice,
  InteractiveTrend,
  MoneyMetric,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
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

export type HistoryPoint = { day: string; minor: string | null };
export type PeriodComparison = {
  value: string;
  from: string;
  baseline: string;
  day: string;
  currency: string;
  label?: string;
};

/** The ranges beside the home chart; the history page also has this year. */
export type HeroPeriod = Exclude<NaviExtension.HoldingPeriod, "year-to-date">;
export const HERO_PERIODS = ASSET_PERIODS.filter(
  (item): item is (typeof ASSET_PERIODS)[number] & { value: HeroPeriod } =>
    item.value !== "year-to-date",
);

/** Days before today, so the first point is the range's baseline. */
const SPAN: Record<Exclude<HeroPeriod, "all">, number> = {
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

/** A year or less is read daily; the complete history arrives sampled. */
export function heroQuery(period: HeroPeriod, today: string): NaviExtension.Query {
  const one = { offset: 0, limit: 1 };
  return period === "all"
    ? { type: "asset-history", period, page: one, gaps: one }
    : { type: "portfolio-history", from: shiftDay(today, -SPAN[period]), to: today };
}

export function heroHistory(
  result: NaviExtension.PortfolioHistory | NaviExtension.AssetHistoryResult | undefined,
): HeroHistory | undefined {
  if (!result) {
    return undefined;
  }
  if ("trend" in result) {
    return { period: "all", from: result.from, trend: result.trend };
  }
  const span = result.points.length - 1;
  const period = HERO_PERIODS.find((item) => item.value !== "all" && SPAN[item.value] === span);
  return { period: period?.value ?? "month", from: result.from, trend: result.points };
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
  const tone = computed(() => {
    const amount = BigInt(props.value);
    return amount > 0n ? "gain" : amount < 0n ? "loss" : "muted";
  });
  const percent = computed(() => percentChange(props.value, props.baseline));
  return (
    <View style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 6 }}>
      <DesignText
        variant="subhead"
        tone="muted"
        accessibilityLabel={tr("较 %{from}：%{v}", {
          from: props.from,
          v: signedNativeAmount(props.value, props.currency),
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
    props.points.map(({ day, minor }) => ({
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
          <InteractiveTrend
            formatDifference={(v) => displayAmount(v, "CNY", true)}
            label={tr("净资产走势")}
            height={104}
            points={chart()}
            compact
            sparse
            headline={props.inspection}
            selectionKey={props.period}
          />
        ) : (
          <Caption text={tr("金额超出图表的安全精度；资产历史保留完整金额。")} />
        )}
        {safe() && props.points.some((point) => point.minor === null) && (
          <Caption text={tr("缺失估值日期保留空缺。")} />
        )}
      </If>
      {props.loading && !props.available && (
        <View style={{ height: 104 + 4 + 48, justifyContent: "center", alignItems: "center" }}>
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
        <Choice
          controlKey="hero-period"
          label={tr("期间")}
          value={props.requested}
          options={HERO_PERIODS.filter((item) => props.complete || item.value !== "all")}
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
export function HistoryPage(props: {
  testID: string;
  primary?: ActionProps | null;
  secondary?: ActionProps | null;
  children?: JSX.Element;
  changePeriod: (value: NaviExtension.AssetHistoryPeriod) => void;
  data: HistoryData;
  inspection: Signal<Inspection | null>;
  comparison?: boolean;
  requested: NaviExtension.AssetHistoryPeriod;
  resource: AssetPages<unknown>;
}) {
  const data = () => props.data;
  const saved = () => "days" in data();
  const hint = useSwitchHint(props.resource);
  const total = () => {
    const d = data();
    return "days" in d ? d.days : d.points.total;
  };
  const complete = () => {
    const d = data();
    return "complete_days" in d ? d.complete_days : d.days - d.gaps.total;
  };
  const options = props.comparison
    ? [
        ...ASSET_PERIODS,
        { value: "comparison" as const, label: tr("本次对比"), shortLabel: tr("本期") },
      ]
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
        exact: minor,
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
  const amount = (minor: string | null | undefined) =>
    minor == null ? "—" : displayAmount(minor, "CNY");
  const facts = () => {
    const { baseline, latest, change_minor: delta } = data();
    return [
      {
        label: baseline ? tr("期初 · %{day}", { day: civilDate(baseline.day) }) : tr("期初"),
        value: amount(baseline?.net_minor),
      },
      { label: tr("期末"), value: amount(latest?.net_minor) },
      {
        label: tr("期间变动"),
        value: delta === null ? "—" : displayAmount(delta, "CNY", true),
        tone:
          delta === null || delta === "0"
            ? undefined
            : delta.startsWith("-")
              ? ("loss" as const)
              : ("gain" as const),
      },
      { label: tr("完整估值"), value: tr("%{n}/%{total} 天", { n: complete(), total: total() }) },
    ];
  };
  return (
    <DetailPage
      testID={props.testID}
      summary={() => {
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
      chart={
        <>
          <If when={drawable()}>
            <InteractiveTrend
              formatDifference={(v) => displayAmount(v, "CNY", true)}
              label={saved() ? tr("完整留存净值") : tr("资产估算趋势")}
              points={points()}
              selectionKey={data().period}
              headline={props.inspection}
              compact
              sparse
            />
          </If>
          {!safe() && <Caption text={tr("金额超出图表的安全精度，原始金额见每日记录。")} />}
        </>
      }
      range={{
        controlKey: saved() ? "snapshot-period" : "history-period",
        label: tr("期间"),
        value: props.requested,
        options,
        onChange: props.changePeriod,
      }}
      notes={
        <View accessibilityLabel={`${data().from} — ${data().to}`} style={{ gap: 4 }}>
          <If when={hint()}>
            <Caption text={tr("正在更新 · 显示上次结果")} />
          </If>
          {complete() > data().trend.length && (
            <Caption text={tr("图表按日期抽样，明细包含全部记录。")} />
          )}
        </View>
      }
      facts={data().latest ? facts() : []}
      primary={props.primary}
      secondary={props.secondary}
    >
      {props.children}
    </DetailPage>
  );
}
