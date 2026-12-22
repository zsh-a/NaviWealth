import { displayPrice, priceChange } from "naviwealth-sdk/assets/money";
import { Caption, Stack } from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { QueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText, Metric, seriesSelection, Tabs } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, type Signal, signal, View } from "nsh";
import { tr } from "./i18n";
import { PLOT_HEIGHT, type PriceMark, PricePlot } from "./price-plot";

type Series = NaviExtension.ValuationSeriesResult;
export type Sample = NaviExtension.ValuationSample;
type Mode = NaviExtension.PriceMode;
export type PriceWindow = {
  period: NaviExtension.HoldingPeriod;
  cursor: string | null;
  span: number;
  /** The remembered choice until one is made here. */
  mode?: Mode;
};
const RANGES: { value: NaviExtension.HoldingPeriod; label: string }[] = [
  { value: "week", label: tr("7天") },
  { value: "month", label: tr("30天") },
  { value: "quarter", label: tr("90天") },
  { value: "year", label: tr("1年") },
  { value: "all", label: tr("全部") },
];
const INTERVALS: { value: Exclude<Mode, "line">; label: string }[] = [
  { value: "day", label: tr("日 K") },
  { value: "week", label: tr("周 K") },
  { value: "month", label: tr("月 K") },
];

/** The cursor belongs to one series. Leaving it returns to the latest price. */
export function usePriceCursor(series: QueryResource<Series>, focus: Signal<PriceWindow>) {
  const key = computed<string | undefined>((last?: string) => {
    const current = series.data();
    return current
      ? JSON.stringify([current.period, current.mode, focus().cursor, focus().span])
      : series.display()
        ? last
        : undefined;
  });
  const day = seriesSelection<string | null>(key, null);
  const point = computed(() => {
    const data = series.display();
    const target = day() ?? data?.selected;
    return data?.points.find((p) => p.day === target) ?? data?.points.at(-1);
  });
  /** A past observation, or one the owner is holding. */
  const inspected = computed(() => {
    const p = point();
    return p && (p.next || p.day === day()) ? p : undefined;
  });
  return { day, point, inspected };
}
export type PriceCursor = ReturnType<typeof usePriceCursor>;

function dayLabel(p: Sample): string {
  const full = (d: string) => civilDate(d, undefined, false, true);
  if (!p.bucket || p.bucket.first === p.day) {
    return full(p.day);
  }
  return `${full(p.bucket.first)} – ${civilDate(p.day)}`;
}

/** One price and one change: today's, or the chosen range's once there is one. */
function Readout(props: {
  holding: NaviExtension.PortfolioHolding;
  today: string;
  data: Series | undefined;
  inspected: Sample | undefined;
  chosen: boolean;
}) {
  return () => {
    const { holding, data, inspected } = props;
    const last = data?.points.at(-1);
    const price = inspected?.price_scaled ?? holding.price_scaled ?? last?.price_scaled;
    if (price === undefined) {
      return <DesignText variant="title">{tr("尚无报价")}</DesignText>;
    }
    const start = data?.points[0];
    const ranged = (inspected || props.chosen) && start && start.day !== (inspected ?? last)?.day;
    const previous = holding.previous_close;
    const change = ranged
      ? {
          ...priceChange(start.price_scaled, price),
          label: tr("较 %{date}", { date: civilDate(start.day, undefined, false, true) }),
        }
      : !inspected && previous
        ? {
            ...priceChange(previous.price_scaled, price),
            label:
              holding.quote_day === props.today ? tr("今日") : civilDate(holding.quote_day ?? ""),
          }
        : null;
    return (
      <Stack gap={2}>
        <Metric
          scale="display"
          testID="price-value"
          value={displayPrice(price, holding.currency)}
        />
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "baseline",
            columnGap: 8,
            minHeight: 22,
          }}
        >
          {inspected && (
            <DesignText
              variant="subhead"
              tone="accent"
              testID="price-day"
              accessibilityLabel={inspected.day}
            >
              {dayLabel(inspected)}
            </DesignText>
          )}
          {change ? (
            <>
              <DesignText variant="subhead" numeric tone={change.tone} testID="price-change">
                {change.amount} · {change.percent}
              </DesignText>
              <Caption text={change.label} />
            </>
          ) : (
            !inspected && holding.quote_day && <Caption text={civilDate(holding.quote_day)} />
          )}
        </View>
      </Stack>
    );
  };
}

/** The four prices of a bar sit above the plot, so holding never moves it. */
function BarPrices(props: { point: Sample | undefined; currency: string }) {
  return () => {
    const bar = props.point?.bar;
    const cells = [
      [tr("开"), bar?.open_scaled],
      [tr("高"), bar?.high_scaled],
      [tr("低"), bar?.low_scaled],
      [tr("收"), bar?.close_scaled],
    ] as const;
    return (
      <View
        testID="price-bar"
        style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 14, rowGap: 2 }}
      >
        {cells.map(([label, value]) => (
          <View style={{ flexDirection: "row", gap: 4, alignItems: "baseline" }}>
            <Caption text={label} />
            <DesignText variant="caption" numeric>
              {value ? displayPrice(value, props.currency) : "—"}
            </DesignText>
          </View>
        ))}
      </View>
    );
  };
}

export function PriceView(props: {
  holding: NaviExtension.PortfolioHolding;
  today: string;
  series: QueryResource<Series>;
  focus: Signal<PriceWindow>;
  cursor: PriceCursor;
  marks: readonly PriceMark[];
  costs: ReadonlyMap<string, string>;
  /** Remember the chart style for every security. */
  remember: (mode: Mode) => void;
  /** Position caption and menu, on the line above the price. */
  children?: JSX.Element;
}): JSX.Element {
  const chosen = signal(false);
  const interval = signal<Exclude<Mode, "line">>("day");
  const data = () => props.series.display();
  const pending = () => props.series.previous();
  const point = props.cursor.point;
  const candles = () => {
    const mode = data()?.mode;
    return mode !== undefined && mode !== "line";
  };
  function request(changes: Partial<PriceWindow>) {
    props.focus.set({ ...props.focus(), mode: data()?.mode, ...changes });
  }
  function reset() {
    // No replacement series arrives when the window itself did not move.
    props.cursor.day.set(null);
    if (props.focus().cursor !== null || props.focus().span !== 0) {
      request({ cursor: null, span: 0 });
    }
  }
  function choose(mode: Mode) {
    const shown = data()?.mode;
    if (pending() || shown === mode) {
      return;
    }
    if (shown && shown !== "line") {
      interval.set(shown);
    }
    request({ mode, cursor: props.cursor.inspected()?.day ?? null, span: 0 });
    props.remember(mode);
  }
  function zoom(factor: number) {
    const s = data();
    if (!s || pending() || !Number.isFinite(factor) || factor <= 0) {
      return;
    }
    const width = Math.max(2, Math.round(s.count / factor));
    const limit = s.mode === "line" ? s.total : 60;
    if (width > limit && s.total > limit && (s.mode === "day" || s.mode === "week")) {
      choose(s.mode === "day" ? "week" : "month");
      return;
    }
    request({
      cursor: point()?.day ?? null,
      span: width >= s.total ? 0 : Math.min(width, limit),
    });
  }
  function pan(earlier: boolean, fraction: number) {
    const s = data();
    const edge = earlier ? s?.points[0]?.previous : s?.points.at(-1)?.next;
    if (!s || !edge || pending()) {
      return;
    }
    // Follow the finger, keeping enough of the window for continuity.
    const n = s.points.length;
    const shift = Math.max(1, Math.round(n * fraction));
    request({ cursor: s.points[Math.floor(n / 2) + (earlier ? -shift : shift)]?.day ?? edge });
  }
  const moved = () =>
    !!props.cursor.inspected() || props.focus().span > 0 || !!data()?.points.at(-1)?.next;
  return (
    <Stack gap={8} testID="price-explorer">
      <Stack gap={0}>
        {props.children}
        <Readout
          holding={props.holding}
          today={props.today}
          data={data()}
          inspected={props.cursor.inspected()}
          chosen={chosen()}
        />
      </Stack>
      <If when={candles()}>
        <BarPrices point={point()} currency={props.holding.currency} />
      </If>
      <If
        when={(data()?.points.length ?? 0) > 1}
        else={
          <If when={props.holding.price_scaled !== null}>
            <View
              style={{
                // The plot takes over this space, so the page below never jumps.
                minHeight: data() || props.series.error() ? 96 : PLOT_HEIGHT + 24 * fontScale(),
                justifyContent: "center",
                alignItems: "center",
                gap: 4,
              }}
            >
              <Caption
                text={
                  props.series.error() ??
                  (data() ? tr("本期报价不足两天，请选择更长的时间范围。") : "")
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
          selected={point() as Sample}
          inspect={!!props.cursor.inspected()}
          marks={props.marks}
          costs={props.costs}
          pick={(p) => {
            if (!pending()) {
              props.cursor.day.set(p.day);
            }
          }}
          zoom={zoom}
          pan={pan}
          reset={reset}
        />
      </If>
      <If when={props.holding.price_scaled !== null || (data()?.total ?? 0) > 0}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
          <View style={{ flex: 1, minWidth: 0 }}>
            <If
              when={candles()}
              else={
                <Tabs
                  label={tr("价格期间")}
                  selected={props.focus().period}
                  options={RANGES.map((p) => ({ ...p, id: `price-period-${p.value}` }))}
                  onChange={(period) => {
                    chosen.set(true);
                    request({ period, cursor: null, span: 0, mode: "line" });
                  }}
                />
              }
            >
              <Tabs
                label={tr("K 线周期")}
                selected={data()?.mode === "line" ? "day" : (data()?.mode ?? "day")}
                options={INTERVALS.map((p) => ({ ...p, id: `price-interval-${p.value}` }))}
                onChange={choose}
              />
            </If>
          </View>
          <If when={!!data()?.has_bars}>
            <Action
              id={candles() ? "price-mode-line" : "price-mode-candles"}
              label={candles() ? tr("折线") : tr("K 线")}
              variant="quiet"
              size="compact"
              run={() => choose(candles() ? "line" : interval())}
            />
          </If>
        </View>
      </If>
      <If when={moved()}>
        <View style={{ alignItems: "center" }}>
          <Action
            id="price-reset"
            label={tr("回到最新")}
            variant="quiet"
            size="compact"
            run={reset}
          />
        </View>
      </If>
    </Stack>
  );
}
