import { chartMillionths, formatMillionths } from "naviwealth-sdk/assets/money";
import { InspectionLayer, nearestRow } from "naviwealth-sdk/assets/trend";
import { Caption } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, dragHaptic, palette } from "naviwealth-sdk/ui";
import { computed, fontScale, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { Area, Grid, Line, Plot } from "nsh/base/plot";
import { tr } from "./i18n";

type Sample = NaviExtension.ValuationSample;
type Point = { x: number; y: number; open: number; high: number; low: number; day: string };
const pct = (v: number): `${number}%` => `${v * 100}%`;

export type PriceMark = { day: string; kind: NaviExtension.HoldingTradeKind };
export const PLOT_HEIGHT = 260;

// Only plot coordinates become floats. Labels and comparisons use the wire integers.
function geometry(
  samples: Sample[],
  candles: boolean,
  zoomed: boolean,
  costs: ReadonlyMap<string, string>,
) {
  const rows: Point[] = [];
  for (const [i, s] of samples.entries()) {
    const raw = candles ? s.bar : null;
    const y = chartMillionths(s.price_scaled);
    const open = raw ? chartMillionths(raw.open_scaled) : y;
    const high = raw ? chartMillionths(raw.high_scaled) : y;
    const low = raw ? chartMillionths(raw.low_scaled) : y;
    if (y === null || open === null || high === null || low === null) {
      return null;
    }
    rows.push({ day: s.day, x: candles ? i : Date.parse(s.day) / 86400000, y, open, high, low });
  }
  if (!rows.length) {
    return null;
  }
  const low = rows.reduce((a, b) => (a.low <= b.low ? a : b));
  const high = rows.reduce((a, b) => (a.high >= b.high ? a : b));
  const min = low.low,
    max = high.high;
  const exact = (row: Point, side: "high" | "low") => {
    const p = samples[rows.indexOf(row)];
    return candles && p.bar
      ? side === "high"
        ? p.bar.high_scaled
        : p.bar.low_scaled
      : p.price_scaled;
  };
  const hi = exact(high, "high"),
    lo = exact(low, "low");
  const mid = ((BigInt(hi) + BigInt(lo)) / 2n).toString();
  // The cost line may widen the scale, never flatten the price into a line.
  const reach = max === min ? min * 0.1 : max - min;
  const cost: Point[] = [];
  let paid: string | undefined;
  for (const row of candles ? [] : rows) {
    paid = costs.get(row.day) ?? paid;
    const y = paid === undefined ? null : chartMillionths(paid);
    if (y !== null && y >= min - reach && y <= max + reach) {
      cost.push({ ...row, y });
    }
  }
  const bottom = Math.min(min, ...cost.map((row) => row.y));
  const top = Math.max(max, ...cost.map((row) => row.y));
  const pad = top === bottom ? Math.max(min * 0.01, 0.000001) : (top - bottom) * 0.13;
  const first = rows[0].x,
    last = rows[rows.length - 1].x;
  // Preserve the trading-session pitch when history is sparse. Never
  // manufacture weekend points or stretch five sessions across the display.
  const slots = Math.max(zoomed ? 8 : 16, rows.length);
  const margin = Math.max((last - first) * 0.025, 0.05);
  const x: [number, number] = candles
    ? [last - slots + 0.5, last + 0.5]
    : [first - margin, last + margin];
  const y: [number, number] = [bottom - pad, top + pad];
  const ticks = [
    { index: rows.indexOf(high), kind: "high", label: formatMillionths(hi), price: max },
    ...(mid !== hi && mid !== lo
      ? [{ index: -1, kind: "mid", label: formatMillionths(mid), price: (max + min) / 2 }]
      : []),
    ...(min !== max
      ? [{ index: rows.indexOf(low), kind: "low", label: formatMillionths(lo), price: min }]
      : []),
  ];
  return {
    rows,
    x,
    y,
    slots,
    ticks,
    cost,
    grid: ticks.map((t) => t.price),
    left: (v: number) => (v - x[0]) / (x[1] - x[0]),
    top: (v: number) => (y[1] - v) / (y[1] - y[0]),
  };
}

type Model = NonNullable<ReturnType<typeof geometry>>;
function timeTicks(m: Model, width: number) {
  const first = m.rows[0],
    last = m.rows[m.rows.length - 1];
  const months = Date.parse(last.day) - Date.parse(first.day) > 180 * 86400000;
  const label = (day: string) =>
    months ? day.slice(0, 7).replace("-", "/") : day.slice(5).replace("-", "/");
  const size = (months ? 68 : 50) * fontScale();
  const start = (row: Point) =>
    Math.max(0, Math.min(width - size, width * m.left(row.x) - size / 2));
  const ticks = [last];
  if (start(last) - start(first) >= size + 8) {
    ticks.unshift(first);
  }
  for (const fraction of [0.5, 0.25, 0.75]) {
    const near = m.rows.reduce((a, b) =>
      Math.abs(m.left(a.x) - fraction) < Math.abs(m.left(b.x) - fraction) ? a : b,
    );
    if (
      ticks.every(
        (t) => Math.abs(start(t) - start(near)) > size + 8 && label(t.day) !== label(near.day),
      )
    ) {
      ticks.push(near);
    }
  }
  return ticks.map((row) => ({ label: label(row.day), left: start(row), width: size }));
}

export function PricePlot(props: {
  data: NaviExtension.ValuationSeriesResult;
  selected: Sample;
  inspect: boolean;
  costs: ReadonlyMap<string, string>;
  marks: readonly PriceMark[];
  pick: (point: Sample) => void;
  zoom: (factor: number) => void;
  pan: (earlier: boolean, fraction: number) => void;
  reset: () => void;
}) {
  const theme = palette();
  const model = computed(() =>
    geometry(
      props.data.points,
      props.data.mode !== "line",
      props.data.count < props.data.total,
      props.costs,
    ),
  );
  const tick = dragHaptic();
  function pick(i: number) {
    const next = props.data.points[i];
    if (!next || (props.inspect && next.day === props.selected.day)) {
      return;
    }
    tick();
    props.pick(next);
  }
  const pannable = () => props.data.count < props.data.total;
  return () => {
    const m = model();
    if (!m) {
      return <Caption text={tr("价格超出绘图精度，请按日期查看原值。")} />;
    }
    const candles = props.data.mode !== "line";
    const cursor = () =>
      m.rows.find((p) => p.day === props.selected.day) ?? m.rows[m.rows.length - 1];
    const color = theme().accent;
    const height = PLOT_HEIGHT;
    // A trade between two observations sits on the first one that follows it.
    const marked = props.marks.flatMap(({ day, kind }) => {
      const row = day < m.rows[0].day ? undefined : m.rows.find((r) => r.day >= day);
      return row ? [{ row, kind }] : [];
    });
    const gutter = Math.max(54, ...m.ticks.map((t) => t.label.length * 7.5 * fontScale() + 10));
    const plotWidth = Math.max(100, windowSize().width - 2 * theme().gutter - gutter);
    return (
      <View testID="price-plot" style={{ flexDirection: "row" }}>
        <View style={{ flex: 1, minWidth: 0 }}>
          <View style={{ height, position: "relative" }}>
            <Plot<Point>
              data={m.rows}
              x="x"
              y="y"
              xScale={{ type: "linear", domain: m.x }}
              yScale={{ type: "linear", domain: m.y }}
              style={{ height: "100%" }}
              interactive={true}
              accessibilityLabel={candles ? tr("K 线") : tr("价格走势")}
              accessibilityValue={{
                text: `${props.selected.day} · ${formatMillionths(props.selected.price_scaled)}`,
              }}
              onHoverChange={(e) => {
                if (e.index !== null && !pannable()) {
                  pick(e.index);
                }
              }}
            >
              <Grid y={m.grid} style={{ stroke: theme().line, strokeWidth: 0.6 }} />
              {!candles && m.rows.length > 1 && (
                <Area<Point>
                  data={m.rows}
                  x="x"
                  y1="y"
                  y0={m.y[0]}
                  curve="linear"
                  backgroundStyle={{
                    backgroundImage:
                      "linear-gradient(to bottom," +
                      color.slice(0, 7) +
                      "24," +
                      color.slice(0, 7) +
                      "00)",
                  }}
                />
              )}
              {!candles && (
                <Line<Point>
                  data={m.rows}
                  x="x"
                  y="y"
                  curve="linear"
                  style={{ stroke: color, strokeWidth: 2 }}
                />
              )}
              {m.cost.length > 1 && (
                <Line<Point>
                  data={m.cost}
                  x="x"
                  y="y"
                  curve="linear"
                  style={{ stroke: theme().caution, strokeWidth: 1, opacity: 0.7 }}
                />
              )}
            </Plot>
            {candles &&
              m.rows.map((p) => {
                const ink =
                  p.y === p.open ? theme().muted : p.y > p.open ? theme().gain : theme().loss;
                const w = 0.63 / m.slots;
                return (
                  <View
                    style={{
                      position: "absolute",
                      pointerEvents: "none",
                      top: 0,
                      bottom: 0,
                      left: pct(m.left(p.x) - w / 2),
                      width: pct(w),
                    }}
                  >
                    <View
                      style={{
                        position: "absolute",
                        left: "50%",
                        marginLeft: -0.5,
                        width: 1,
                        top: pct(m.top(p.high)),
                        height: Math.max(1, height * (m.top(p.low) - m.top(p.high))),
                        backgroundColor: ink,
                      }}
                    />
                    <View
                      style={{
                        position: "absolute",
                        left: 0,
                        right: 0,
                        top: pct(Math.min(m.top(p.open), m.top(p.y))),
                        height: Math.max(1.5, height * Math.abs(m.top(p.open) - m.top(p.y))),
                        backgroundColor: ink,
                      }}
                    />
                  </View>
                );
              })}
            {m.ticks
              .filter((t) => t.index >= 0)
              .map((t) => (
                <View
                  style={{
                    position: "absolute",
                    pointerEvents: "none",
                    left: pct(m.left(m.rows[t.index].x)),
                    marginLeft: -4,
                    top: pct(m.top(t.price)),
                    height: 1,
                    width: 8,
                    backgroundColor: theme().muted,
                  }}
                />
              ))}
            {marked.map(({ row, kind }) => (
              <View
                testID={`price-mark-${kind}`}
                style={{
                  position: "absolute",
                  pointerEvents: "none",
                  left: pct(m.left(row.x)),
                  top: pct(m.top(candles ? row.low : row.y)),
                  width: 9,
                  height: 9,
                  marginLeft: -4.5,
                  marginTop: candles ? 4 : -4.5,
                  borderRadius: kind === "sell" ? 1 : 5,
                  borderWidth: 1.5,
                  borderColor: theme().canvas,
                  backgroundColor:
                    kind === "sell"
                      ? theme().caution
                      : kind === "dividend"
                        ? theme().bodyMark
                        : theme().accent,
                }}
              />
            ))}
            {props.inspect && (
              <>
                <View
                  style={{
                    position: "absolute",
                    pointerEvents: "none",
                    left: pct(m.left(cursor().x)),
                    top: 0,
                    bottom: 0,
                    width: 1,
                    backgroundColor: color,
                    opacity: 0.52,
                  }}
                />
                <View
                  style={{
                    position: "absolute",
                    pointerEvents: "none",
                    top: pct(m.top(cursor().y)),
                    left: 0,
                    right: 0,
                    height: 0.8,
                    backgroundColor: color,
                    opacity: 0.35,
                  }}
                />
              </>
            )}
            {(!candles || props.inspect) && (
              <View
                style={{
                  position: "absolute",
                  pointerEvents: "none",
                  left: pct(m.left(cursor().x)),
                  top: pct(m.top(cursor().y)),
                  width: 10,
                  height: 10,
                  marginLeft: -5,
                  marginTop: -5,
                  borderRadius: 5,
                  backgroundColor: color,
                  borderColor: theme().canvas,
                  borderWidth: 2,
                }}
              />
            )}
            {candles && props.data.total < 8 && (
              <View
                style={{
                  position: "absolute",
                  left: 0,
                  top: height * 0.23,
                  width: "49%",
                  pointerEvents: "none",
                  gap: 4,
                }}
              >
                <Caption text={tr("已保存行情始于")} />
                <DesignText variant="callout" numeric>
                  {props.data.points[0].bucket?.first ?? m.rows[0].day}
                </DesignText>
              </View>
            )}
            <InspectionLayer
              testID="price-inspector"
              onInspect={(fraction) => pick(nearestRow(m.rows, m.x, fraction))}
              onPan={pannable() ? props.pan : undefined}
              onZoom={props.zoom}
              onReset={props.reset}
            />
          </View>
          <View style={{ height: 24 * fontScale() }}>
            {timeTicks(m, plotWidth).map((t) => (
              <View
                style={{
                  position: "absolute",
                  top: 3,
                  left: t.left,
                  width: t.width,
                  alignItems: "center",
                }}
              >
                <Caption text={t.label} />
              </View>
            ))}
          </View>
        </View>
        <View style={{ width: gutter, height }}>
          {m.ticks.map((t) => (
            <View
              style={{ position: "absolute", top: height * m.top(t.price) - 22, right: 0, left: 0 }}
            >
              <Button
                testID={`price-${t.kind}`}
                disabled={t.index < 0}
                accessibilityLabel={
                  t.index < 0
                    ? t.label
                    : [
                        t.kind === "high" ? tr("区间最高") : tr("区间最低"),
                        t.label,
                        m.rows[t.index].day,
                      ].join(" · ")
                }
                onPress={() => pick(t.index)}
                style={{
                  height: 44,
                  justifyContent: "center",
                  alignItems: "flex-end",
                  backgroundColor: "transparent",
                }}
              >
                <DesignText variant="caption" numeric tone={t.index < 0 ? "muted" : "accent"}>
                  {t.label}
                </DesignText>
              </Button>
            </View>
          ))}
        </View>
      </View>
    );
  };
}
