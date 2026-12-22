import { displayPrice, priceChange } from "naviwealth-sdk/assets/money";
import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { RangeAction } from "naviwealth-sdk/assets/trend";
import { Caption, Facts, Stack } from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import { useQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  DateField,
  DesignText,
  Hairline,
  IconAction,
  Metric,
  PillSwitch,
  QueryContent,
  seriesSelection,
  Tabs,
} from "naviwealth-sdk/ui";
import { computed, fontScale, type Signal, signal, View, windowSize } from "nsh";
import { formatObservedTime, marketLabel, sourceLabel, statusNotice } from "./common";
import { tr } from "./i18n";
import { PricePlot } from "./price-plot";

type Series = NaviExtension.ValuationSeriesResult;
type Sample = NaviExtension.ValuationSample;
type Mode = NaviExtension.PriceMode;
type Period = NaviExtension.PricePeriod;
export type PriceWindow = { period: Period; cursor: string | null; span: number; mode?: Mode };
const date = (d: string) => civilDate(d, undefined, false, true);
const ranges: { value: Period; label: string }[] = [
  { value: "week", label: tr("7天") },
  { value: "month", label: tr("30天") },
  { value: "quarter", label: tr("90天") },
  { value: "half-year", label: tr("半年") },
  { value: "year", label: tr("1年") },
  { value: "all", label: tr("全部") },
];
const intervals: { value: Exclude<Mode, "line">; label: string }[] = [
  { value: "day", label: tr("日 K") },
  { value: "week", label: tr("周 K") },
  { value: "month", label: tr("月 K") },
];

function DayDetails(props: {
  point: Sample;
  data: Series;
  versions: (group: NaviExtension.ValuationCloseKey) => void;
}) {
  return () => {
    const { point, data } = props;
    const { symbol, market, currency } = data.instrument;
    const { bar, bucket } = point;
    if (!bar || !symbol || !market) {
      return null;
    }
    const group = { symbol, market, currency, day: point.day };
    const fields = [
      [tr("开盘"), bar.open_scaled],
      [tr("最高"), bar.high_scaled],
      [tr("最低"), bar.low_scaled],
      [tr("收盘"), bar.close_scaled],
    ].map(([label, v]) => ({ label, value: displayPrice(v, currency) }));
    const wide =
      windowSize().width / fontScale() >=
      Math.max(342, ...fields.map((f) => f.value.length * 34 + 58));
    return (
      <Stack gap={9}>
        <Hairline />
        {data.mode === "line" && <DesignText variant="headline">{tr("原始日行情")}</DesignText>}
        <View style={{ flexDirection: "row", flexWrap: "wrap", rowGap: 8 }}>
          {fields.map((f) => (
            <View style={{ width: wide ? "25%" : "50%", gap: 2 }}>
              <Caption text={f.label} />
              <DesignText variant="callout" numeric>
                {f.value}
              </DesignText>
            </View>
          ))}
        </View>
        {bucket && (
          <Caption
            text={[
              tr("根据 %{n} 个交易日汇总", { n: bucket.sessions }),
              bucket.partial ? tr("本期数据可能不完整") : null,
            ]
              .filter(Boolean)
              .join(" · ")}
          />
        )}
        <Facts items={[{ title: tr("成交量"), value: bar.volume ?? "—" }]} />
        <Caption
          text={[
            bar.provider === "mixed" ? tr("多个行情源") : sourceLabel(bar.provider),
            formatObservedTime(bar.fetched_at),
          ].join(" · ")}
        />
        {point.versions > 1 && (
          <Action
            id="price-versions"
            variant="quiet"
            label={tr("查看 %{n} 个版本", { n: point.versions })}
            run={() => props.versions(group)}
          />
        )}
      </Stack>
    );
  };
}

type Actions = {
  run: (target: NaviExtension.ValuationActionTarget) => void;
  versions: (group: NaviExtension.ValuationCloseKey) => void;
};
function Detail(
  props: Actions & {
    data: Series;
    request: PriceWindow;
    set: (next: PriceWindow) => void;
    seriesKey: string | undefined;
    pending: boolean;
  },
) {
  const data = () => props.data;
  const inspection = seriesSelection<string | null>(() => props.seriesKey, null);
  const anchor = seriesSelection<string | null>(() => props.seriesKey, null);
  const start = computed(() => data().points.find((p) => p.day === anchor()));
  const anchorLabel = computed(() => {
    const row = start();
    return row
      ? { day: row.day, amount: displayPrice(row.price_scaled, name().currency) }
      : undefined;
  });
  const baseline = () => start() ?? first();
  const calendar = signal(false);
  const point = computed(() => {
    const day = inspection() ?? data().selected;
    return data().points.find((p) => p.day === day) ?? data().points.at(-1);
  });
  const first = () => data().points[0],
    last = () => data().points.at(-1);
  const mode = () => data().mode;
  const candleMode = signal<Mode>("day");
  const name = () => data().instrument;
  const delta = () => {
    const p = point();
    return p && baseline() && p !== baseline()
      ? priceChange(baseline().price_scaled, p.price_scaled)
      : null;
  };
  function request(changes: Partial<PriceWindow>) {
    calendar.set(false);
    props.set({ ...props.request, mode: mode(), ...changes });
  }
  function reset() {
    anchor.set(null);
    // Inspecting a sampled point need not change the requested window.
    // In that case no replacement series will arrive to clear the cursor.
    if (props.request.cursor === null && props.request.span === 0) {
      calendar.set(false);
      inspection.set(null);
    } else {
      request({ cursor: null, span: 0 });
    }
  }
  function pick(p: Sample) {
    if (!props.pending) {
      inspection.set(p.day);
    }
  }
  function jump(day: string | null) {
    if (props.pending || !day) {
      return;
    }
    const p = data().points.find((p) => p.day === day);
    if (p) {
      pick(p);
    } else {
      request({ cursor: day });
    }
  }
  function switchMode(next: Mode) {
    if (props.pending) {
      return;
    }
    if (data().mode !== "line") {
      candleMode.set(mode());
    }
    const cursor = point()?.next ? (point()?.day ?? null) : null;
    request({ mode: next, cursor, span: 0 });
    props.run({ type: "chart-mode", mode: next });
  }
  function zoom(factor: number) {
    if (props.pending || !Number.isFinite(factor) || factor <= 0) {
      return;
    }
    const width = Math.max(2, Math.round(data().count / factor));
    if (data().mode !== "line" && width > 60 && data().total > 60 && mode() !== "month") {
      switchMode(mode() === "day" ? "week" : "month");
      return;
    }
    request({
      cursor: point()?.day ?? null,
      span: width >= data().total ? 0 : Math.min(width, data().mode !== "line" ? 60 : data().total),
    });
  }
  function pan(earlier: boolean, fraction = 0.5) {
    const edge = earlier ? first()?.previous : last()?.next;
    if (!edge || props.pending) {
      return;
    }
    // Drag by the distance under the finger. For a large swipe page by
    // half a viewport, keeping enough overlap for visual continuity.
    const n = data().points.length;
    const shift = Math.max(1, Math.round(n * fraction));
    const i = Math.floor(n / 2) + (earlier ? -shift : shift);
    request({ cursor: data().points[i]?.day ?? edge });
  }
  const inspected = () => !!point()?.next || point()?.day === inspection();
  const nearest = () =>
    !!props.request.cursor &&
    props.request.cursor !== data().selected &&
    point()?.day === data().selected &&
    !point()?.bucket;
  const dayLabel = () => {
    const p = point();
    if (!p) {
      return "";
    }
    if (!p.bucket || p.bucket.first === p.day) {
      return date(p.day);
    }
    const end = civilDate(
      p.day,
      undefined,
      false,
      p.day.slice(0, 4) !== p.bucket.first.slice(0, 4),
    );
    return `${date(p.bucket.first)} – ${end}`;
  };
  const summary = () => {
    const s = data();
    if (s.mode !== "line") {
      return [
        tr("未复权收盘价"),
        s.total > s.count
          ? tr("显示 %{n} / %{total} 根", { n: s.count, total: s.total })
          : tr("共 %{n} 根", { n: s.total }),
      ].join(" · ");
    }
    return [
      sourceLabel(point()?.source ?? null),
      tr("%{n} 个报价", { n: s.count }),
      s.count > s.points.length ? tr("图表已抽样") : null,
    ]
      .filter(Boolean)
      .join(" · ");
  };
  const controls = signal(false);
  return (
    <Stack gap={10} testID="price-explorer">
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          justifyContent: "space-between",
          alignItems: "center",
          gap: 6,
        }}
      >
        <View style={{ gap: 3 }}>
          <Caption
            text={[
              name().symbol,
              name().market ? marketLabel(name().market ?? "") : null,
              name().currency,
            ]
              .filter(Boolean)
              .join(" · ")}
          />
        </View>
        <If when={data().has_bars}>
          <PillSwitch
            label={tr("图表类型")}
            idPrefix="price-mode"
            options={[
              { value: "line", label: tr("折线") },
              { value: "candles", label: tr("K 线") },
            ]}
            selected={data().mode !== "line" ? "candles" : "line"}
            onChange={(v) => switchMode(v === "line" ? "line" : candleMode())}
          />
        </If>
      </View>
      <If when={!!point()} else={<Caption text={tr("本期没有报价，请选择更长的时间范围。")} />}>
        <Stack gap={3}>
          <Metric
            scale="display"
            testID="price-value"
            value={displayPrice(point()?.price_scaled ?? "0", name().currency)}
          />
          <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 8, alignItems: "baseline" }}>
            {delta() && (
              <DesignText variant="callout" numeric tone={delta()?.tone}>
                {delta()?.amount} · {delta()?.percent}
              </DesignText>
            )}
            <Caption
              text={
                delta()
                  ? tr("较 %{date}", { date: date(baseline().day) })
                  : data().count === 1
                    ? tr("仅一次报价")
                    : tr("区间起点")
              }
            />
          </View>
        </Stack>
        <PricePlot
          data={data()}
          selected={point() as Sample}
          inspect={inspected()}
          anchor={start()?.day}
          pin={(day) => {
            if (!props.pending) {
              anchor.set(day);
            }
          }}
          pick={pick}
          zoom={zoom}
          pan={pan}
        />
        {(!!inspection() || !!start()) && data().points.length > 1 && (
          <RangeAction anchor={anchor} current={point()?.day} start={anchorLabel()} />
        )}
      </If>
      <If
        when={data().mode !== "line"}
        else={
          <Tabs
            label={tr("价格期间")}
            selected={props.request.period}
            options={ranges.map((p) => ({ ...p, id: `price-period-${p.value}` }))}
            onChange={(period) => request({ period, cursor: null, span: 0, mode: "line" })}
          />
        }
      >
        <Tabs
          label={tr("K 线周期")}
          selected={mode()}
          options={intervals.map((p) => ({ ...p, id: `price-interval-${p.value}` }))}
          onChange={switchMode}
        />
      </If>
      <If when={!!point()}>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 4,
          }}
        >
          <IconAction
            id="price-prev"
            label={data().mode !== "line" ? tr("上一根") : tr("上一个报价日")}
            icon="back"
            disabled={!point()?.previous || props.pending}
            run={() => jump(point()?.previous ?? null)}
          />
          <View style={{ flex: 1, minWidth: 0 }}>
            <If
              when={calendar()}
              else={
                <Action
                  id="price-date-toggle"
                  label={dayLabel()}
                  variant="quiet"
                  run={() => calendar.set(true)}
                />
              }
            >
              <DateField
                label={tr("报价日期")}
                value={point()?.day ?? ""}
                testID="price-date"
                immediate
                noFuture
                onChange={(day) => {
                  calendar.set(false);
                  if (day >= first().day && day <= (last()?.day ?? "")) {
                    jump(day);
                  } else {
                    request({
                      period: data().mode !== "line" ? props.request.period : "all",
                      cursor: day,
                      span: data().count > 1 ? data().count : 0,
                    });
                  }
                }}
              />
            </If>
          </View>
          <IconAction
            id="price-next"
            label={data().mode !== "line" ? tr("下一根") : tr("下一个报价日")}
            icon="chevron"
            disabled={!point()?.next || props.pending}
            run={() => jump(point()?.next ?? null)}
          />
        </View>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            flexWrap: "wrap",
            gap: 4,
          }}
        >
          <Caption text={summary()} />
          {inspected() || props.request.span > 0 || last()?.next ? (
            <Action
              id="price-reset"
              label={point()?.next ? tr("回到最新") : tr("重置范围")}
              variant="quiet"
              run={reset}
            />
          ) : null}
          {data().total > 2 && (
            <Action
              id="price-tools"
              variant="quiet"
              label={controls() ? tr("收起缩放") : tr("缩放")}
              run={() => controls.set(!controls())}
            />
          )}
        </View>
        {controls() && data().total > 2 && (
          <View
            style={{
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              flexWrap: "wrap",
            }}
          >
            <IconAction
              id="price-earlier"
              label={tr("更早区间")}
              icon="back"
              disabled={!first().previous}
              run={() => pan(true)}
            />
            <Action
              label={tr("缩小")}
              id="price-zoom-out"
              disabled={data().count >= data().total || (mode() === "month" && data().count >= 60)}
              run={() => zoom(0.5)}
            />
            <Action
              label={tr("放大")}
              id="price-zoom-in"
              disabled={data().count <= 2}
              run={() => zoom(2)}
            />
            <IconAction
              id="price-later"
              label={tr("更晚区间")}
              icon="chevron"
              disabled={!last()?.next}
              run={() => pan(false)}
            />
          </View>
        )}
        {data().mode === "line" && data().count <= 1 && first() && (
          <Caption text={tr("行情始于 %{day}", { day: date(first().day) })} />
        )}
        {nearest() && <Caption text={tr("所选日期没有报价，已定位到最近的报价日。")} />}
        <DayDetails data={data()} point={point() as Sample} versions={props.versions} />
      </If>
      {!!name().symbol && statusNotice(data().refresh) && (
        <Caption text={statusNotice(data().refresh) ?? ""} />
      )}
      <View
        style={{ flexDirection: "row", flexWrap: "wrap", justifyContent: "space-evenly", gap: 6 }}
      >
        <If when={!!name().symbol}>
          <Action
            id="price-refresh"
            label={tr("补全历史行情")}
            variant="quiet"
            disabled={props.pending || data().refresh?.state === "loading"}
            run={() => props.run({ type: "refresh-prices" })}
          />
        </If>
        {data().mode === "line" && point() && (
          <Action
            id="edit-price"
            label={tr("手动修正当天价格")}
            variant="quiet"
            disabled={props.pending}
            run={() => {
              const p = point();
              if (p) {
                props.run({ type: "edit-price", day: p.day });
              }
            }}
          />
        )}
      </View>
      <Hairline />
      <ActionRow
        id="price-binding"
        label={name().symbol ? tr("修改关联标的") : tr("关联市场标的")}
        disabled={props.pending}
        run={() => props.run({ type: "bind-listing" })}
      />
    </Stack>
  );
}

export function Explorer(
  props: AssetPageProps & Actions & { id: string; focus: Signal<PriceWindow> },
) {
  const request = props.focus;
  const series = useQuery<Series>(
    "valuation-maintenance",
    () => props.scope,
    () => ({ type: "valuation-series", security: props.id, ...request() }),
    () => props.active !== false,
    () => props.id,
  );
  const seriesKey = computed<string | undefined>((last?: string) => {
    const current = series.data();
    return current
      ? JSON.stringify([
          current.instrument.id,
          current.period,
          current.mode,
          request().cursor,
          request().span,
        ])
      : series.display()
        ? last
        : undefined;
  });
  return (
    <QueryContent
      query={series}
      render={(data) => (
        <Detail
          data={data()}
          request={request()}
          set={(next) => request.set(next)}
          pending={series.previous()}
          seriesKey={seriesKey()}
          run={props.run}
          versions={(group) => {
            request.set({ ...request(), cursor: group.day, mode: data().mode });
            props.versions(group);
          }}
        />
      )}
    />
  );
}
