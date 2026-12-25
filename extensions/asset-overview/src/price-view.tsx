import { ASSET_PERIODS, Caption, Stack } from "naviwealth-sdk/assets/ui";
import { useChartCursor } from "naviwealth-sdk/charts/cursor";
import { ChartPanel } from "naviwealth-sdk/charts/panel";
import { ChartRange } from "naviwealth-sdk/charts/range";
import { narrowReadout, ReadoutSlot } from "naviwealth-sdk/charts/readout";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import { displayPrice, formatMillionths, priceChange } from "naviwealth-sdk/money";
import type { QueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignText,
  Metric,
  palette,
  pressed,
  selectionHaptic,
  seriesSelection,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { Canvas, computed, fontScale, locale, type Signal, signal, View } from "nsh";
import { Button } from "nsh/base";
import { periodStart } from "./history";
import { tr } from "./i18n";
import { useMovement } from "./movement";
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
type CandleMode = Exclude<Mode, "line">;
const CANDLES: { value: CandleMode; label: string }[] = [
  { value: "day", label: tr("日 K") },
  { value: "week", label: tr("周 K") },
  { value: "month", label: tr("月 K") },
];

/** The glyph shows what a tap will open, not the current chart. */
function ChartToggle(props: { line: boolean; toggle: () => void }) {
  const p = palette();
  return (
    <View style={{ flexDirection: "row", alignItems: "center" }}>
      <View style={{ width: 1, height: 16, backgroundColor: p().line }} />
      <Button
        testID="extension-action-price-toggle"
        accessibilityLabel={`${tr("图表")}: ${props.line ? tr("K 线") : tr("走势")}`}
        onPress={() => {
          selectionHaptic();
          props.toggle();
        }}
        activeStyle={pressed("icon")}
        style={{
          width: 46,
          height: 48,
          alignItems: "center",
          justifyContent: "center",
          backgroundColor: "transparent",
        }}
      >
        <Canvas
          accessibilityElementsHidden
          style={{ width: 20, height: 20 }}
          draw={(cx) => {
            cx.strokeStyle = p().ink;
            cx.lineWidth = 1.6;
            cx.lineJoin = "round";
            cx.lineCap = "round";
            cx.beginPath();
            if (props.line) {
              for (const [x, y] of [
                [4, 8],
                [10, 4],
                [16, 7],
              ]) {
                cx.moveTo(x, y - 2.5);
                cx.lineTo(x, y);
                cx.rect(x - 1.7, y, 3.4, 7);
                cx.moveTo(x, y + 7);
                cx.lineTo(x, y + 9.5);
              }
            } else {
              cx.moveTo(2, 15);
              cx.lineTo(8, 8);
              cx.lineTo(12, 12);
              cx.lineTo(18, 4);
            }
            cx.stroke();
          }}
        />
      </Button>
    </View>
  );
}

/** The day being read belongs to one series, however its bars are loaded. */
export function usePriceCursor(series: QueryResource<Series>) {
  const key = computed<string | undefined>((last?: string) => {
    const data = series.display();
    return data ? `${data.mode}:${data.period}` : last;
  });
  const day = seriesSelection<string | null>(key, null);
  return useChartCursor<Sample>({
    rows: () => series.display()?.points ?? [],
    day,
    change: day.set,
  });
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
  const movement = useMovement();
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
    if (end && (inspected || end.day !== holding.quote_day || holding.quote_source === "manual")) {
      const before = points[points.indexOf(end) - 1];
      return (
        before && { ...priceChange(before.price_scaled, end.price_scaled), label: dayLabel(end) }
      );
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
    props.data?.points.at(-1)?.price_scaled ??
    props.holding.price_scaled;
  const bar = () => (props.inspected ?? props.data?.points.at(-1))?.bar;
  const candles = () => !!props.data && props.data.mode !== "line";
  const sideBySide = () => !narrowReadout() && fontScale() <= 1.2;
  const stacked = () => candles() || narrowReadout();
  const stats = () => {
    const b = bar();
    return [
      [tr("开"), b ? formatMillionths(b.open_scaled, true) : "—"],
      [tr("高"), b ? formatMillionths(b.high_scaled, true) : "—"],
      [tr("低"), b ? formatMillionths(b.low_scaled, true) : "—"],
      [tr("量"), shortVolume(b?.volume)],
    ];
  };
  return (
    <If
      when={price() !== undefined}
      else={<DesignText variant="title">{tr("尚无报价")}</DesignText>}
    >
      <View style={{ flexDirection: sideBySide() ? "row" : "column", gap: 10 }}>
        <View style={{ flex: sideBySide() ? 1 : undefined, minWidth: 0, gap: 2 }}>
          <ReadoutSlot variant="display">
            <Metric
              scale="display"
              testID="price-value"
              value={displayPrice(price() ?? "0", props.holding.currency)}
            />
          </ReadoutSlot>
          <ReadoutSlot variant="subhead" lines={stacked() ? 2 : 1}>
            <View
              style={{
                flexDirection: stacked() ? "column" : "row",
                justifyContent: "space-between",
                columnGap: 8,
              }}
            >
              {() => {
                const value = change();
                if (!value && !props.inspected && !candles()) {
                  return null;
                }
                return (
                  <View style={{ minWidth: 0, flexShrink: 1 }}>
                    <DesignText
                      fit
                      variant="subhead"
                      numeric
                      tone={movement(
                        value?.tone === "gain" ? 1n : value?.tone === "loss" ? -1n : 0n,
                      )}
                      testID="price-change"
                    >
                      {value ? `${value.amount} ${value.percent}` : ""}
                    </DesignText>
                  </View>
                );
              }}
              {() => {
                const { inspected, holding } = props;
                const date = props.data?.points.at(-1)?.day ?? holding.quote_day;
                return inspected ? (
                  <DesignText
                    fit
                    variant="subhead"
                    tone="muted"
                    testID="price-day"
                    accessibilityLabel={inspected.day}
                  >
                    {dayLabel(inspected)}
                  </DesignText>
                ) : (
                  <DesignText fit variant="subhead" tone="muted">
                    {change()?.label || (date ? civilDate(date) : "")}
                  </DesignText>
                );
              }}
            </View>
          </ReadoutSlot>
        </View>
        <If when={candles()}>
          <View
            testID="price-bar"
            style={
              sideBySide()
                ? { width: 116, justifyContent: "space-between" }
                : { flexDirection: "row", flexWrap: "wrap" }
            }
          >
            {() =>
              stats().map(([label, value]) => (
                <View
                  style={{
                    width: sideBySide() ? "100%" : "50%",
                    paddingRight: sideBySide() ? 0 : 10,
                  }}
                >
                  <ReadoutSlot variant="caption">
                    <View style={{ flexDirection: "row", justifyContent: "space-between", gap: 6 }}>
                      <DesignText variant="caption" tone="muted">
                        {label}
                      </DesignText>
                      <View style={{ flexShrink: 1, minWidth: 0 }}>
                        <DesignText fit variant="caption" numeric>
                          {value}
                        </DesignText>
                      </View>
                    </View>
                  </ReadoutSlot>
                </View>
              ))
            }
          </View>
        </If>
      </View>
    </If>
  );
}

export function PriceView(props: {
  observations: number;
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
  const mode = () => props.focus().mode ?? data()?.mode ?? "line";
  const line = () => mode() === "line";
  const chartAvailable = () =>
    !!data()?.has_bars || props.observations > 1 || (data()?.total ?? 0) > 1;
  const lastCandle = signal<CandleMode>("day");
  function changeMode(next: Mode) {
    const current = mode();
    if (current !== "line") {
      lastCandle.set(current);
    }
    request({ mode: next, cursor: null });
    props.remember(next);
  }
  const newest = () => {
    const last = data()?.points.at(-1);
    return last?.next ? undefined : last;
  };
  const quoted = () =>
    line()
      ? newest()?.day
      : props.holding.quote_source === "manual"
        ? null
        : props.holding.quote_day;
  function request(changes: Partial<PriceWindow>) {
    props.focus.set({ ...props.focus(), mode: mode(), ...changes });
  }
  return (
    <ChartPanel
      gap={12}
      testID="price-explorer"
      readout={
        <Stack gap={2}>
          <DesignText fit variant="caption" tone="muted">
            {props.caption}
          </DesignText>
          <Quote
            holding={props.holding}
            today={props.today}
            data={data()}
            inspected={props.cursor.inspected()}
          />
          <If
            when={
              line() && quoted() && quoted() !== props.today && (data()?.points.length ?? 0) > 1
            }
          >
            <Caption text={tr("最新报价 %{date}", { date: civilDate(quoted() ?? "") })} />
          </If>
          <If when={!line() && newest() && (newest()?.day ?? "") < (quoted() ?? "")}>
            <Caption text={tr("K 线截至 %{date}", { date: civilDate(newest()?.day ?? "") })} />
          </If>
        </Stack>
      }
      toolbar={
        <If when={chartAvailable()}>
          <View
            testID="price-toolbar"
            style={{ flexDirection: "row", alignItems: "center", marginTop: -6 }}
          >
            <View style={{ flex: 1, minWidth: 0 }}>
              <If
                when={line()}
                else={
                  <ChartRange
                    controlKey="price-mode"
                    label={tr("图表")}
                    value={mode()}
                    options={CANDLES}
                    onChange={changeMode}
                  />
                }
              >
                <ChartRange
                  controlKey="price-period"
                  label={tr("期间")}
                  value={props.focus().period}
                  options={ASSET_PERIODS}
                  onChange={(period) => request({ period, cursor: null })}
                />
              </If>
            </View>
            <If when={!!data()?.has_bars}>
              <ChartToggle
                line={line()}
                toggle={() => changeMode(line() ? lastCandle() : "line")}
              />
            </If>
          </View>
        </If>
      }
    >
      <If
        when={(data()?.points.length ?? 0) > 1}
        else={
          <If when={props.series.error() || chartAvailable()}>
            <View
              style={{
                // The plot takes over this space, so the page below never jumps.
                minHeight: data()?.has_bars || !data() ? plotHeight() : 96,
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
              <If
                when={
                  !props.series.error() &&
                  data() &&
                  line() &&
                  props.observations > 1 &&
                  props.focus().period !== "all" &&
                  !props.series.previous()
                }
              >
                <Action
                  id="price-show-all"
                  label={tr("查看全部行情")}
                  variant="inline"
                  run={() => request({ period: "all", cursor: null })}
                />
              </If>
              {props.series.error() && (
                <Action label={tr("重试趋势")} run={props.series.retry} variant="ghost" />
              )}
            </View>
          </If>
        }
      >
        <PricePlot
          data={data() as Series}
          cursor={props.cursor}
          pending={props.series.previous()}
          marks={props.marks}
          cost={props.cost}
          price={newest()?.price_scaled ?? null}
          load={(cursor) => {
            if (cursor !== props.focus().cursor) {
              request({ cursor });
            }
          }}
        />
      </If>
    </ChartPanel>
  );
}
