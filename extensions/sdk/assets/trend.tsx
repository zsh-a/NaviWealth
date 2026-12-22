import { computed, locale, type Signal, View } from "nsh";
import { Button } from "nsh/base";
import { Area, Grid, Line, Plot } from "nsh/base/plot";
import { tr } from "../copy";
import { civilDate } from "../format";
import { Action, DesignIcon, DesignText, IconAction, palette } from "../ui";
import { dragHaptic } from "../ui/haptics";
import { duration, pressed } from "../ui/motion";
import { seriesSelection } from "../ui/selection";
import { displayMoneyLabel } from "./money";

/** Numeric values are chart coordinates only; the caller owns each exact label. */
export type ChartPoint = {
  day: string;
  value: number | null;
  amount: string | null;
  /** Signed source integer, never reconstructed from display text or chart coordinates. */
  exact?: string | null;
  comparison?: number;
  marker?: "saved";
};
type TrendProps = {
  label: string;
  /** A static chart's height; compact charts default to 72 and others to 112. */
  height?: number;
  points: ChartPoint[];
  compact?: boolean;
  sparse?: boolean;
  health?: boolean;
  /** Daily observations need at least three measurements before drawing a curve. */
  observations?: boolean;
  connect_observed?: boolean;
  reference?: { value: number; label: string; amount?: string };
};
export type Inspection = { day: string; key?: string };
type InspectionProps = TrendProps & {
  /** The page owns the reading above the plot, instead of a second amount below. */
  anchor?: Signal<string | null>;
  formatDifference?: (delta: string) => string;
  headline?: Signal<Inspection | null>;
  /** Use the last measurement for the initial cursor and Reset, retaining missing dates for inspection. */
  latestObserved?: boolean;
  selectionKey?: string;
  /** An empty or pending state is drawn inside the existing plot geometry. */
  status?: string | null;
  readoutTestID?: string;
  dayAction?: { id: string; label: string; disabled: boolean; open: (day: string) => void };
};
type Row = ChartPoint & { x: number };
type Observed = Row & { value: number };

function plotModel(
  points: ChartPoint[],
  sparse: boolean,
  connectObserved: boolean,
  observations: boolean,
  reference?: number,
) {
  const rows: Row[] = points.map((point, index) => ({
    ...point,
    x: sparse ? Date.parse(point.day) / 86_400_000 : index,
  }));
  const observed = rows.filter((row): row is Observed => row.value !== null);
  const isolated = observations && observed.length < 3;
  const segments: Observed[][] = [];
  let run: Observed[] = [];
  for (const row of rows) {
    if (row.value !== null) {
      if (isolated) {
        segments.push([row as Observed]);
      } else {
        run.push(row as Observed);
      }
    } else if (!connectObserved && run.length) {
      segments.push(run);
      run = [];
    }
  }
  if (run.length) {
    segments.push(run);
  }
  const first = rows[0]?.x ?? 0;
  const last = rows.at(-1)?.x ?? first;
  const xPad = Math.max(0.15, (last - first) * 0.025);
  const xDomain: [number, number] =
    first === last ? [first - 1, last + 1] : [first - xPad, last + xPad];
  const low = observed.reduce<Observed | undefined>(
    (best, row) => (!best || row.value < best.value ? row : best),
    undefined,
  );
  const high = observed.reduce<Observed | undefined>(
    (best, row) => (!best || row.value > best.value ? row : best),
    undefined,
  );
  const overlay: Observed[] = [];
  const lines: Observed[][] = [];
  for (const [i, row] of rows.entries()) {
    if (row.comparison === undefined) {
      continue;
    }
    const point = { ...row, value: row.comparison };
    const previous = rows[i - 1];
    if (previous?.comparison === undefined) {
      lines.push([]);
    }
    lines[lines.length - 1].push(point);
    overlay.push(point);
  }
  const min = Math.min(
    low?.value ?? 0,
    reference ?? low?.value ?? 0,
    ...overlay.map((r) => r.value),
  );
  const max = Math.max(
    high?.value ?? 0,
    reference ?? high?.value ?? 0,
    ...overlay.map((r) => r.value),
  );
  const yPad =
    max === min ? Math.max(Math.abs(min) * 0.01, 0.001) : (max - min) * (isolated ? 0.48 : 0.1);
  const yDomain: [number, number] = [min - yPad, max + yPad];
  return { rows, lines, observed, segments, xDomain, yDomain, low, high };
}
/** Pagination can return a fresh array of the same exact series. Do not
 * invalidate native geometry or rebuild the mark children in that case. */
function usePlotModel(props: TrendProps) {
  const points = computed(() => props.points, {
    equals: (previous, next) =>
      previous === next ||
      (previous.length === next.length &&
        previous.every((point, index) => {
          const other = next[index];
          return (
            point.day === other.day &&
            point.value === other.value &&
            point.amount === other.amount &&
            point.exact === other.exact &&
            point.marker === other.marker &&
            point.comparison === other.comparison
          );
        })),
  });
  const reference = computed(() => props.reference?.value);
  return computed(() =>
    plotModel(
      points(),
      !!props.sparse,
      !!props.connect_observed,
      !!props.observations,
      reference(),
    ),
  );
}
type Model = ReturnType<typeof plotModel>;
// Dense indices and sparse civil dates share the same ascending x axis.
// Choose the earlier observation on a tie, including at a missing value.
export function nearestRow(
  rows: readonly { x: number }[],
  xDomain: [number, number],
  fraction: number,
) {
  const x = xDomain[0] + fraction * (xDomain[1] - xDomain[0]);
  let low = 0;
  let high = rows.length - 1;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (rows[mid].x < x) {
      low = mid + 1;
    } else {
      high = mid;
    }
  }
  return low > 0 && x - rows[low - 1].x <= rows[low].x - x ? low - 1 : low;
}

function TrendMarks(props: {
  model: Model;
  color: string;
  reference?: TrendProps["reference"];
  anchor?: Row;
  selected?: Row;
  historical?: boolean;
  interactive: boolean;
  label: string;
  onInspect?: (index: number) => void;
}) {
  const p = palette();
  const guides = () => {
    const { low, high, yDomain } = props.model;
    if (!low || !high) {
      return [];
    }
    if (props.interactive && low.value !== high.value) {
      return [low.value, (low.value + high.value) / 2, high.value];
    }
    return [(yDomain[0] + yDomain[1]) / 2];
  };
  return (
    <Plot<Row>
      data={props.model.rows}
      x="x"
      y="value"
      xScale={{ type: "linear", domain: props.model.xDomain }}
      yScale={{ type: "linear", domain: props.model.yDomain }}
      interactive={props.interactive}
      motion={
        props.interactive && duration("chart")
          ? { update: { duration: duration("chart"), easing: "easeOut" } }
          : null
      }
      style={{ height: "100%" }}
      accessibilityLabel={props.label}
      accessibilityValue={{
        text: props.selected
          ? `${props.selected.day} · ${props.selected.amount ?? "—"}`
          : undefined,
      }}
      onHoverChange={(event) => {
        if (event.index !== null) {
          props.onInspect?.(event.index);
        }
      }}
    >
      <Grid y={guides()} style={{ stroke: p().line, strokeWidth: 0.5 }} />
      {props.model.segments
        .filter((part) => part.length > 1)
        .map((part) => (
          <Area<Observed>
            data={part}
            x="x"
            y1="value"
            y0={props.model.yDomain[0]}
            curve="linear"
            backgroundStyle={{
              backgroundImage: `linear-gradient(to bottom,${props.color.slice(0, 7)}20,${props.color.slice(0, 7)}00)`,
            }}
          />
        ))}
      {props.model.segments.map((part) => (
        <Line<Observed>
          data={part}
          x="x"
          y="value"
          curve="linear"
          dot={part.length === 1}
          dotStyle={{ width: 7, height: 7, backgroundColor: props.color, borderRadius: 4 }}
          style={{ stroke: props.color, strokeWidth: 2 }}
        />
      ))}
      {props.model.observed
        .filter((row) => row.marker)
        .map((row) => (
          <Line<Observed>
            data={[row]}
            x="x"
            y="value"
            dot
            dotStyle={{
              width: 8,
              height: 8,
              borderRadius: 4,
              borderWidth: 1.5,
              borderColor: props.color,
              backgroundColor: p().canvas,
            }}
            style={{ stroke: props.color }}
          />
        ))}
      {props.model.lines
        .filter((line) => line.length > 1)
        .map((line) => (
          <Line<Observed>
            data={line}
            x="x"
            y="value"
            curve="linear"
            style={{ stroke: p().caution, strokeWidth: 1.5 }}
          />
        ))}
      {props.reference && (
        <Grid y={[props.reference.value]} style={{ stroke: p().muted, strokeWidth: 1 }} />
      )}
      {props.anchor && <Grid x={[props.anchor.x]} style={{ stroke: p().muted, strokeWidth: 1 }} />}
      {/* Keep cursor and curve on the same native scales during a range change. */}
      {props.selected && (
        <Grid
          x={[props.selected.x]}
          y={props.historical && props.selected.value !== null ? [props.selected.value] : []}
          style={{
            stroke: props.historical ? props.color : p().lineStrong,
            strokeWidth: 1,
            opacity: 0.58,
          }}
        />
      )}
      {props.selected?.value != null && (
        <Line<Row>
          data={[props.selected]}
          x="x"
          y="value"
          dot
          dotStyle={{
            width: 14,
            height: 14,
            borderRadius: 7,
            backgroundColor: props.color,
            borderColor: p().canvas,
            borderWidth: props.historical ? 2 : 3,
          }}
          style={{ stroke: props.color }}
        />
      )}
    </Plot>
  );
}

/** Static mini charts have no focus or touch interception. */
export function Sparkline(props: TrendProps) {
  const p = palette();
  const model = usePlotModel(props);
  return (
    <View
      testID="extension-sparkline"
      style={{ height: props.height ?? (props.compact ? 72 : 112) }}
    >
      <TrendMarks
        color={props.health ? p().bodyMark : p().accent}
        model={model()}
        interactive={false}
        label={props.label}
        reference={props.reference}
      />
    </View>
  );
}

/** Keep the source labels intact, including currency, precision and missing dates. */
export function RangeAction(props: {
  anchor: Signal<string | null>;
  current?: string;
  difference?: string;
  start?: { day: string; amount: string | null };
  disabled?: boolean;
}) {
  const elapsed = () => {
    if (!props.start || !props.current || props.start.day === props.current) {
      return null;
    }
    const n = Math.abs(Date.parse(props.current) - Date.parse(props.start.day)) / 86400000;
    return Number.isFinite(n) ? tr("相隔 %{n} 天", { n }) : null;
  };
  return (
    <View style={{ alignItems: "center", flexShrink: 1 }}>
      {props.start && (
        <DesignText
          variant="caption"
          tone="muted"
          testID="chart-anchor"
          accessibilityLabel={props.start.day}
        >
          {civilDate(props.start.day, locale(), false, true)} ·{" "}
          {displayMoneyLabel(props.start.amount ?? "—")}
        </DesignText>
      )}
      {elapsed() && (
        <DesignText variant="caption" tone="accent" testID="chart-difference">
          {[elapsed(), props.difference].filter(Boolean).join(" · ")}
        </DesignText>
      )}
      <Action
        id="chart-range"
        variant="quiet"
        size="compact"
        label={props.start ? tr("重置区间") : tr("从这天开始测量")}
        disabled={!props.start && (!props.current || props.disabled)}
        run={() => props.anchor.set(props.start ? null : (props.current ?? null))}
      />
    </View>
  );
}

/** Vertical scroll belongs to the page. On a windowed plot, drag pans;
 * hold first to inspect. A pinch must never finish as a tap or pan. */
export function InspectionLayer(props: {
  testID: string;
  onInspect: (fraction: number) => void;
  onAnchor?: (fraction: number) => void;
  onPan?: (earlier: boolean, fraction: number) => void;
  onZoom?: (factor: number) => void;
  /** Two quick taps in one place. */
  onReset?: () => void;
}) {
  let width = 0;
  let tapped = { at: 0, x: 0 };
  let origin: { x: number; y: number; locked: boolean; held: boolean } | null = null;
  let multi = false;
  const fraction = (x: number) => Math.max(0, Math.min(1, x / width));
  function inspect(x: number) {
    if (width > 0 && !multi) {
      props.onInspect(fraction(x));
    }
  }
  const inspecting = () => !props.onPan || origin?.held;
  return (
    <View
      testID={props.testID}
      focusable={false}
      style={{ position: "absolute", top: 0, bottom: 0, left: 0, right: 0 }}
      onLayout={(e) => {
        width = e.bounds.size.width;
      }}
      pinch={props.onZoom ? {} : undefined}
      onPinchStart={() => {
        multi = true;
        origin = null;
      }}
      onPinchEnd={(e) => {
        if (e.scale > 1.12 || e.scale < 0.89) {
          props.onZoom?.(e.scale);
        }
      }}
      onPress={(e) => {
        // A double tap has already reset the range; its press must not reselect.
        if (!props.onReset || tapped.at !== 0) {
          inspect(e.position.x);
        }
      }}
      onLongPress={(e) => {
        if (!origin || multi || width <= 0) {
          return;
        }
        origin.held = true;
        inspect(e.position.x);
        props.onAnchor?.(fraction(e.position.x));
      }}
      onTouchStart={(e) => {
        multi = false;
        origin = { x: e.locationX, y: e.locationY, locked: false, held: false };
      }}
      onMoveShouldSetResponder={(_, g) =>
        !multi &&
        g.numberActiveTouches === 1 &&
        Math.abs(g.dx) > 4 &&
        Math.abs(g.dx) > Math.abs(g.dy) * 1.5
      }
      onResponderGrant={(e) => {
        if (origin) {
          origin.locked = true;
        }
        if (inspecting()) {
          inspect(e.locationX);
        }
        return true;
      }}
      onResponderMove={(e) => {
        if (inspecting()) {
          inspect(e.locationX);
        }
      }}
      onResponderRelease={(e) => {
        if (origin && !multi && width > 0) {
          const dx = e.locationX - origin.x;
          if (!inspecting() && Math.abs(dx) > 24) {
            props.onPan?.(dx > 0, Math.abs(dx) / width);
          } else {
            inspect(e.locationX);
          }
        }
        origin = null;
      }}
      onResponderTerminate={() => {
        origin = null;
      }}
      onTouchEnd={(e) => {
        if (origin && !origin.locked) {
          if (
            !origin.held &&
            Math.abs(e.locationX - origin.x) < 8 &&
            Math.abs(e.locationY - origin.y) < 8
          ) {
            const again = Date.now() - tapped.at < 320 && Math.abs(e.locationX - tapped.x) < 32;
            tapped = again ? { at: 0, x: 0 } : { at: Date.now(), x: e.locationX };
            if (again && props.onReset) {
              props.onReset();
            } else {
              inspect(e.locationX);
            }
          }
          origin = null;
        }
      }}
      onTouchCancel={() => {
        origin = null;
      }}
    />
  );
}

/** Keep the selected civil day, including an explicit missing observation, after release.
 * Native Plot supplies keyboard/screen-reader inspection; the touch layer claims only
 * horizontal gestures, so vertical scrolling remains owned by the containing page. */
export function InteractiveTrend(props: InspectionProps) {
  const p = palette();
  const model = usePlotModel(props);
  const selection =
    props.headline ?? seriesSelection<Inspection | null>(() => props.selectionKey, null);
  const latest = () => (props.latestObserved && model().observed.at(-1)) || model().rows.at(-1);
  const byDay = computed(() => new Map(model().rows.map((row) => [row.day, row])));
  const selected = computed(() => {
    const current = selection();
    return (
      (current?.key === props.selectionKey ? byDay().get(current?.day ?? "") : undefined) ??
      latest()
    );
  });
  const anchor = props.anchor ?? seriesSelection<string | null>(() => props.selectionKey, null);
  const start = () => byDay().get(anchor() ?? "");
  const active = computed(() => {
    const point = selected();
    return point ? model().rows.indexOf(point) : -1;
  });
  const difference = () => {
    const a = start()?.exact,
      b = selected()?.exact;
    return a == null || b == null
      ? undefined
      : props.formatDifference?.((BigInt(b) - BigInt(a)).toString());
  };
  const step = (n: number) => (
    <IconAction
      id={n < 0 ? "chart-prev" : "chart-next"}
      label={n < 0 ? tr("上一个数据点") : tr("下一个数据点")}
      icon={n < 0 ? "back" : "chevron"}
      disabled={!model().rows[active() + n]}
      run={() => select(active() + n)}
    />
  );
  const historical = () => selected()?.day !== latest()?.day;
  // Without a single observed value the axis has nothing to label: the plot
  // shows only its status line, never placeholder dashes around it.
  const empty = () => model().observed.length === 0;
  // Keep the text line boxes (including their font-scaled height) when data
  // disappears, without painting a placeholder or moving the plot.
  const blank = "\u00a0";
  const status = () => props.status ?? (empty() ? tr("暂无可用数据") : null);
  const tick = dragHaptic();
  function select(index: number) {
    const row = model().rows[index];
    if (
      !empty() &&
      row &&
      (row.day !== selection()?.day || props.selectionKey !== selection()?.key)
    ) {
      if (row.day !== selected()?.day) {
        tick();
      }
      selection.set({ day: row.day, key: props.selectionKey });
    }
  }
  function inspect(target: number) {
    select(nearestRow(model().rows, model().xDomain, target));
  }
  const dateLabel = (day: string) => {
    const rows = model().rows;
    return rows[0]?.day.slice(0, 4) === rows.at(-1)?.day.slice(0, 4)
      ? civilDate(day, locale())
      : civilDate(day, locale(), false, true);
  };
  const readout = (compact: boolean) => (
    <View style={{ gap: 2, flex: 1, minWidth: 0, alignItems: compact ? "flex-end" : "flex-start" }}>
      <DesignText
        testID={props.readoutTestID ?? "extension-trend-readout"}
        accessibilityLabel={empty() ? undefined : (selected()?.amount ?? "—")}
        variant={compact ? "callout" : "lead"}
        numeric
        tone={historical() ? "accent" : "ink"}
      >
        {empty() ? blank : displayMoneyLabel(selected()?.amount ?? "—")}
      </DesignText>
      <DesignText
        testID="trend-date"
        accessibilityLabel={empty() ? undefined : selected()?.day}
        tone="muted"
        variant="caption"
      >
        {empty() ? blank : selected() ? dateLabel(selected()?.day ?? "") : "—"}
      </DesignText>
    </View>
  );
  // The range labels name themselves and sit on the leading edge, so they
  // never stack against the trailing selected readout in compact charts.
  // Keep the same line heights for a flat series, but let its selected
  // readout show the amount once rather than labelling identical extremes.
  const hasRange = () => model().high?.value !== model().low?.value;
  const extreme = (name: string, amount: string | null | undefined) => (
    <View style={{ flexDirection: "row", alignItems: "baseline", gap: 4 }}>
      {hasRange() && (
        <DesignText tone="muted" variant="caption">
          {name}
        </DesignText>
      )}
      <DesignText tone="muted" variant="caption">
        {hasRange() ? displayMoneyLabel(amount ?? "—") : blank}
      </DesignText>
    </View>
  );
  const reset = () => (
    <Action
      id="trend-reset"
      label={tr("回到最新")}
      variant="ghost"
      run={() => {
        anchor.set(null);
        const row = latest();
        if (row) {
          select(model().rows.indexOf(row));
        }
      }}
    />
  );
  return (
    <View testID="extension-sparkline" style={{ gap: 4 }}>
      {!props.compact && (
        <>
          <DesignText variant="subhead" tone="muted">
            {props.label}
          </DesignText>
          <View style={{ flexDirection: "row", alignItems: "center", gap: 8, minHeight: 48 }}>
            {readout(false)}
            {!empty() && historical() && reset()}
          </View>
        </>
      )}
      {!props.headline && (
        <View
          style={{
            flexDirection: "row",
            justifyContent: "space-between",
            alignItems: "baseline",
            gap: 6,
          }}
        >
          {extreme(tr("最高"), model().high?.amount)}
          {props.reference && (
            <DesignText tone="muted" variant="caption">
              {[props.reference.label, props.reference.amount].filter(Boolean).join(" · ")}
            </DesignText>
          )}
        </View>
      )}
      <View style={{ height: props.height ?? (props.compact ? 104 : 144), position: "relative" }}>
        <TrendMarks
          color={props.health ? p().bodyMark : p().accent}
          model={model()}
          interactive={true}
          label={props.label}
          reference={props.reference}
          selected={empty() ? undefined : selected()}
          anchor={start()}
          historical={historical()}
          onInspect={select}
        />
        <If when={!!status()}>
          <View
            style={{
              pointerEvents: "none",
              position: "absolute",
              top: model().observed.length === 0 ? 0 : 4,
              bottom: model().observed.length === 0 ? 0 : undefined,
              left: 0,
              right: 0,
              alignItems: model().observed.length === 0 ? "center" : "flex-end",
              justifyContent: "center",
              paddingHorizontal: 8,
            }}
          >
            <DesignText tone="muted" variant="caption" testID="trend-status">
              {status()}
            </DesignText>
          </View>
        </If>
        <InspectionLayer
          testID="trend-inspector"
          onInspect={inspect}
          onAnchor={() => {
            const point = selected();
            if (point && point.value !== null && model().observed.length > 1) {
              anchor.set(point.day);
            }
          }}
        />
      </View>
      {!props.headline && (
        <View style={{ alignItems: "flex-start" }}>{extreme(tr("最低"), model().low?.amount)}</View>
      )}
      <View
        style={{
          flexDirection: "row",
          justifyContent: "space-between",
          alignItems: "center",
          gap: 8,
          minHeight: props.headline ? 24 : props.compact ? 48 : undefined,
        }}
      >
        <DesignText tone="muted" variant="caption">
          {model().rows[0] && !empty() ? dateLabel(model().rows[0].day) : blank}
        </DesignText>
        {props.headline && historical() && <View style={{ marginVertical: -12 }}>{reset()}</View>}
        {props.compact && !props.headline ? (
          <>
            {props.dayAction && !empty() ? (
              <Button
                testID={`extension-action-${props.dayAction.id}`}
                accessibilityLabel={[props.dayAction.label, selected()?.day, selected()?.amount]
                  .filter(Boolean)
                  .join(" · ")}
                disabled={props.dayAction.disabled}
                onPress={() => {
                  const row = selected();
                  if (row) {
                    props.dayAction?.open(row.day);
                  }
                }}
                style={{
                  flex: 1,
                  minWidth: 0,
                  minHeight: 48,
                  flexDirection: "row",
                  alignItems: "center",
                  gap: 4,
                  backgroundColor: "transparent",
                }}
                activeStyle={pressed("row")}
              >
                {readout(true)}
                <DesignIcon icon="chevron" size={16} tone="accent" />
              </Button>
            ) : (
              readout(true)
            )}
            {!empty() && historical() && reset()}
          </>
        ) : (
          <DesignText tone="muted" variant="caption">
            {model().rows.at(-1) && !empty() ? dateLabel(model().rows.at(-1)?.day ?? "") : blank}
          </DesignText>
        )}
      </View>
      {(!!start() ||
        (selection()?.key === props.selectionKey && byDay().has(selection()?.day ?? ""))) &&
        model().observed.length > 1 && (
          <View
            style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}
          >
            {step(-1)}
            <RangeAction
              anchor={anchor}
              start={start()}
              difference={difference()}
              current={selected()?.day}
              disabled={selected()?.value == null}
            />
            {step(1)}
          </View>
        )}
    </View>
  );
}
