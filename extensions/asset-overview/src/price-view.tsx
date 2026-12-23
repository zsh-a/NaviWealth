import { displayPrice, formatMillionths, priceChange } from "naviwealth-sdk/assets/money";
import { ASSET_PERIODS, Caption, Choice, Stack } from "naviwealth-sdk/assets/ui";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import type { QueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText, Metric, seriesSelection } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, locale, type Signal, View } from "nsh";
import { periodStart } from "./history";
import { tr } from "./i18n";
import type { PriceMark } from "./price-canvas";
import { PricePlot, plotHeight } from "./price-plot";

type Series = NaviExtension.ValuationSeriesResult;
export type Sample = NaviExtension.ValuationSample;
type Mode = NaviExtension.PriceMode;
export type PriceWindow = {
  period: NaviExtension.HoldingPeriod;
  /** Where the loaded bars are centered; the newest ones without a day. */
  cursor: string | null;
  /** The remembered choice until one is made here. */
  mode?: Mode;
};
const MODES: { value: Mode; label: string }[] = [
  { value: "line", label: tr("走势") },
  { value: "day", label: tr("日 K") },
  { value: "week", label: tr("周 K") },
  { value: "month", label: tr("月 K") },
];

/** The day being read belongs to one series, however its bars are loaded. */
export function usePriceCursor(series: QueryResource<Series>) {
  const key = computed<string | undefined>((last?: string) => {
    const data = series.display();
    return data ? `${data.mode}:${data.period}` : last;
  });
  const day = seriesSelection<string | null>(key, null);
  const inspected = computed(() => {
    const target = day();
    return target ? series.display()?.points.find((p) => p.day === target) : undefined;
  });
  const point = computed(() => inspected() ?? series.display()?.points.at(-1));
  return { day, point, inspected };
}
export type PriceCursor = ReturnType<typeof usePriceCursor>;

function dayLabel(p: Sample): string {
  const full = (d: string) => civilDate(d, undefined, false, true);
  return !p.bucket || p.bucket.first === p.day
    ? full(p.day)
    : `${full(p.bucket.first)} – ${civilDate(p.day)}`;
}

/** Shares traded, short enough for one column. Price sources keep the count. */
function shortVolume(volume: string | null | undefined): string {
  if (volume == null) {
    return "—";
  }
  const amount = Number(volume);
  const units: [number, string][] = locale().startsWith("zh")
    ? [
        [1e8, "亿"],
        [1e4, "万"],
      ]
    : [
        [1e9, "B"],
        [1e6, "M"],
        [1e3, "K"],
      ];
  const unit = units.find(([size]) => amount >= size);
  return unit ? (amount / unit[0]).toFixed(2) + unit[1] : volume;
}

/** The price and its one change lead; the bar's figures stand beside them. */
function Quote(props: {
  holding: NaviExtension.PortfolioHolding;
  today: string;
  data: Series | undefined;
  inspected: Sample | undefined;
}) {
  const change = () => {
    const { holding, data, inspected, today } = props;
    const points = data?.points ?? [];
    const end = inspected ?? points.at(-1);
    if (data?.mode === "line") {
      const start = points[0];
      if (!start || !end || start.day === end.day) {
        return null;
      }
      const expected = periodStart(data.period, today);
      const named = expected !== null && start.day <= shiftDay(expected, 5);
      return {
        ...priceChange(start.price_scaled, end.price_scaled),
        label:
          named && !inspected
            ? (ASSET_PERIODS.find((item) => item.value === data.period)?.label ?? "")
            : tr("较 %{date}", { date: civilDate(start.day, undefined, false, true) }),
      };
    }
    if (inspected) {
      const before = points[points.indexOf(inspected) - 1];
      return before && { ...priceChange(before.price_scaled, inspected.price_scaled), label: "" };
    }
    const { previous_close: previous, price_scaled: price, quote_day: day } = holding;
    return previous && price
      ? {
          ...priceChange(previous.price_scaled, price),
          label: day === today ? tr("今日") : civilDate(day ?? ""),
        }
      : null;
  };
  const price = () =>
    props.inspected?.price_scaled ??
    props.holding.price_scaled ??
    props.data?.points.at(-1)?.price_scaled;
  const bar = () => (props.inspected ?? props.data?.points.at(-1))?.bar;
  const wide = () => fontScale() <= 1.2;
  return (
    <If
      when={price() !== undefined}
      else={<DesignText variant="title">{tr("尚无报价")}</DesignText>}
    >
      <View
        style={{
          flexDirection: wide() ? "row" : "column",
          alignItems: wide() ? "center" : "stretch",
          gap: 12,
        }}
      >
        <View style={{ flex: wide() ? 1 : undefined, minWidth: 0, gap: 2 }}>
          <Metric
            scale="display"
            testID="price-value"
            tone={change()?.tone === "muted" ? undefined : change()?.tone}
            value={displayPrice(price() ?? "0", props.holding.currency)}
          />
          <View style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 8, minHeight: 22 }}>
            {() => {
              const value = change();
              return (
                value && (
                  <DesignText variant="subhead" numeric tone={value.tone} testID="price-change">
                    {value.amount} {value.percent}
                  </DesignText>
                )
              );
            }}
            {() => {
              const { inspected, holding } = props;
              return inspected ? (
                <DesignText
                  variant="subhead"
                  tone="muted"
                  testID="price-day"
                  accessibilityLabel={inspected.day}
                >
                  {dayLabel(inspected)}
                </DesignText>
              ) : (
                <DesignText variant="subhead" tone="muted">
                  {change()?.label ?? (holding.quote_day ? civilDate(holding.quote_day) : "")}
                </DesignText>
              );
            }}
          </View>
        </View>
        <If when={bar()}>
          {(shown) => (
            <View
              testID="price-bar"
              style={
                wide()
                  ? { width: 116, gap: 1 }
                  : { flexDirection: "row", flexWrap: "wrap", columnGap: 16 }
              }
            >
              {[
                [tr("开"), formatMillionths(shown().open_scaled, true)],
                [tr("高"), formatMillionths(shown().high_scaled, true)],
                [tr("低"), formatMillionths(shown().low_scaled, true)],
                [tr("量"), shortVolume(shown().volume)],
              ].map(([label, value]) => (
                <View style={{ flexDirection: "row", justifyContent: "space-between", gap: 6 }}>
                  <Caption text={label} />
                  <DesignText variant="caption" numeric>
                    {value}
                  </DesignText>
                </View>
              ))}
            </View>
          )}
        </If>
      </View>
    </If>
  );
}

export function PriceView(props: {
  holding: NaviExtension.PortfolioHolding;
  caption: string;
  today: string;
  series: QueryResource<Series>;
  focus: Signal<PriceWindow>;
  cursor: PriceCursor;
  marks: readonly PriceMark[];
  cost: string | null;
  /** Remember the chart style for every security. */
  remember: (mode: Mode) => void;
}): JSX.Element {
  const data = () => props.series.display();
  const line = () => (props.focus().mode ?? data()?.mode ?? "line") === "line";
  const newest = () => {
    const last = data()?.points.at(-1);
    return last?.next ? undefined : last;
  };
  const quoted = () => props.holding.quote_day;
  function request(changes: Partial<PriceWindow>) {
    props.focus.set({ ...props.focus(), mode: data()?.mode, ...changes });
  }
  return (
    <Stack gap={12} testID="price-explorer">
      <Stack gap={2}>
        <Caption
          text={[
            props.caption,
            // A range's change does not say how old its last price is.
            line() && quoted() && quoted() !== props.today
              ? tr("%{date} 报价", { date: civilDate(quoted() ?? "") })
              : "",
            // The figures beside a newer price are still those of the last bar.
            !line() &&
            !props.cursor.inspected() &&
            newest() &&
            (newest()?.day ?? "") < (quoted() ?? "")
              ? tr("K 线截至 %{date}", { date: civilDate(newest()?.day ?? "") })
              : "",
          ]
            .filter(Boolean)
            .join(" · ")}
        />
        <Quote
          holding={props.holding}
          today={props.today}
          data={data()}
          inspected={props.cursor.inspected()}
        />
      </Stack>
      <If
        when={(data()?.points.length ?? 0) > 1}
        else={
          <If when={props.holding.price_scaled !== null}>
            <View
              style={{
                // The plot takes over this space, so the page below never jumps.
                minHeight: data() || props.series.error() ? 96 : plotHeight(),
                justifyContent: "center",
                alignItems: "center",
                gap: 4,
              }}
            >
              <Caption
                text={
                  props.series.error() ??
                  (!data()
                    ? ""
                    : line()
                      ? tr("本期报价不足两天，请选择更长的时间范围。")
                      : tr("行情不足两根 K 线。"))
                }
              />
              {props.series.error() && (
                <Action label={tr("重试趋势")} run={props.series.retry} variant="ghost" />
              )}
            </View>
          </If>
        }
      >
        <PricePlot
          data={data() as Series}
          selected={props.cursor.inspected()?.day ?? null}
          pending={props.series.previous()}
          marks={props.marks}
          cost={props.cost}
          price={(quoted() ?? "") >= (newest()?.day ?? "") ? props.holding.price_scaled : null}
          pick={props.cursor.day.set}
          load={(cursor) => {
            if (cursor !== props.focus().cursor) {
              request({ cursor });
            }
          }}
        />
      </If>
      <If when={props.holding.price_scaled !== null || (data()?.total ?? 0) > 0}>
        <Stack gap={0}>
          <If when={!!data()?.has_bars}>
            <Choice
              quiet
              controlKey="price-mode"
              label={tr("图表")}
              value={props.focus().mode ?? data()?.mode ?? "day"}
              options={MODES}
              onChange={(mode) => {
                request({ mode, cursor: null });
                props.remember(mode);
              }}
            />
          </If>
          <If when={line()}>
            <Choice
              quiet
              controlKey="price-period"
              label={tr("期间")}
              value={props.focus().period}
              options={ASSET_PERIODS}
              onChange={(period) => request({ period, cursor: null })}
            />
          </If>
        </Stack>
      </If>
    </Stack>
  );
}
