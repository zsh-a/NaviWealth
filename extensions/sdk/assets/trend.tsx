import { computed, effect, locale, type Signal, signal, View } from "nsh";
import { Button } from "nsh/base";
import { Area, Grid, Line, Plot } from "nsh/base/plot";
import { tr } from "../copy";
import { civilDate } from "../format";
import { Action, DesignIcon, DesignText, palette } from "../ui";
import { selectionHaptic } from "../ui/selection";
import { displayMoneyLabel } from "./money";

/** Numeric values are chart coordinates only; the caller owns each exact label. */
export type ChartPoint = {
  day: string;
  value: number | null;
  amount: string | null;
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
  const min = Math.min(low?.value ?? 0, reference ?? low?.value ?? 0);
  const max = Math.max(high?.value ?? 0, reference ?? high?.value ?? 0);
  const yPad =
    max === min ? Math.max(Math.abs(min) * 0.01, 0.001) : (max - min) * (isolated ? 0.48 : 0.1);
  const yDomain: [number, number] = [min - yPad, max + yPad];
  return { rows, observed, segments, xDomain, yDomain, low, high };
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
            point.day === other.day && point.value === other.value && point.amount === other.amount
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
function fractionX(x: number, model: Model) {
  return (x - model.xDomain[0]) / (model.xDomain[1] - model.xDomain[0]);
}
function fractionY(y: number, model: Model) {
  return 1 - (y - model.yDomain[0]) / (model.yDomain[1] - model.yDomain[0]);
}
function position(fraction: number): `${number}%` {
  return `${fraction * 100}%`;
}

function TrendMarks(props: {
  model: Model;
  color: string;
  reference?: TrendProps["reference"];
  selected?: Row;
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
      {props.reference && (
        <Grid y={[props.reference.value]} style={{ stroke: p().muted, strokeWidth: 1 }} />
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

/** Tap or drag on a normalized horizontal axis; leave vertical motion to the page. */
export function InspectionLayer(props: { testID: string; onInspect: (fraction: number) => void }) {
  let width = 0;
  let origin: { x: number; y: number; locked: boolean } | null = null;
  function inspect(x: number) {
    if (width > 0) {
      props.onInspect(Math.max(0, Math.min(1, x / width)));
    }
  }
  return (
    <View
      testID={props.testID}
      onLayout={(e) => {
        width = e.bounds.size.width;
      }}
      focusable={false}
      onPress={(event) => inspect(event.position.x)}
      style={{ position: "absolute", top: 0, bottom: 0, left: 0, right: 0 }}
      onTouchStart={(e) => {
        origin = { x: e.locationX, y: e.locationY, locked: false };
      }}
      onMoveShouldSetResponder={(_e, g) =>
        g.numberActiveTouches === 1 && Math.abs(g.dx) > 4 && Math.abs(g.dx) > Math.abs(g.dy) * 1.5
      }
      onResponderGrant={(e) => {
        if (origin) {
          origin.locked = true;
        }
        inspect(e.locationX);
        return true;
      }}
      onResponderMove={(e) => inspect(e.locationX)}
      onResponderRelease={(e) => {
        inspect(e.locationX);
        origin = null;
      }}
      onResponderTerminate={() => {
        origin = null;
      }}
      onTouchEnd={(e) => {
        if (
          origin &&
          !origin.locked &&
          Math.abs(e.locationX - origin.x) < 8 &&
          Math.abs(e.locationY - origin.y) < 8
        ) {
          inspect(e.locationX);
        }
        origin = null;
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
  const selection = props.headline ?? signal<Inspection | null>(null);
  let previousKey = props.selectionKey;
  effect(() => {
    const key = props.selectionKey;
    if (key !== previousKey) {
      previousKey = key;
      selection.set(null);
    }
  });
  const latest = () => (props.latestObserved && model().observed.at(-1)) || model().rows.at(-1);
  const selected = computed(() => {
    const current = selection();
    return (
      (current?.key === props.selectionKey
        ? model().rows.find((row) => row.day === current?.day)
        : undefined) ?? latest()
    );
  });
  const historical = () => selected()?.day !== latest()?.day;
  // Without a single observed value the axis has nothing to label: the plot
  // shows only its status line, never placeholder dashes around it.
  const empty = () => model().observed.length === 0;
  // Keep the text line boxes (including their font-scaled height) when data
  // disappears, without painting a placeholder or moving the plot.
  const blank = "\u00a0";
  const status = () => props.status ?? (empty() ? tr("暂无可用数据") : null);
  const selectedX = () => position(fractionX(selected()?.x ?? model().xDomain[1], model()));
  const selectedY = () => position(fractionY(selected()?.value ?? model().yDomain[0], model()));
  let lastTick = 0;
  function select(index: number) {
    const row = model().rows[index];
    if (
      !empty() &&
      row &&
      (row.day !== selection()?.day || props.selectionKey !== selection()?.key)
    ) {
      const now = Date.now();
      if (row.day !== selected()?.day && now - lastTick >= 80) {
        selectionHaptic();
        lastTick = now;
      }
      selection.set({ day: row.day, key: props.selectionKey });
    }
  }
  function inspect(target: number) {
    let nearest = 0;
    for (let i = 1; i < model().rows.length; i++) {
      if (
        Math.abs(fractionX(model().rows[i].x, model()) - target) <
        Math.abs(fractionX(model().rows[nearest].x, model()) - target)
      ) {
        nearest = i;
      }
    }
    select(nearest);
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
          selected={selected()}
          onInspect={select}
        />
        {!empty() && selected() && (
          <View
            style={{
              pointerEvents: "none",
              position: "absolute",
              top: 0,
              bottom: 0,
              left: selectedX(),
              width: 1,
              opacity: 0.58,
              backgroundColor: historical()
                ? props.health
                  ? p().bodyMark
                  : p().accent
                : p().lineStrong,
            }}
          />
        )}
        {selected()?.value != null && (
          <View
            style={{
              pointerEvents: "none",
              position: "absolute",
              top: selectedY(),
              left: selectedX(),
              marginLeft: -7,
              marginTop: -7,
              width: 14,
              height: 14,
              borderRadius: 7,
              backgroundColor: props.health ? p().bodyMark : p().accent,
              borderWidth: historical() ? 2 : 3,
              borderColor: p().canvas,
            }}
          />
        )}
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
        <InspectionLayer testID="trend-inspector" onInspect={inspect} />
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
          minHeight: props.compact ? 48 : undefined,
        }}
      >
        <DesignText tone="muted" variant="caption">
          {model().rows[0] && !empty() ? dateLabel(model().rows[0].day) : blank}
        </DesignText>
        {props.headline && historical() && reset()}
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
                activeStyle={{ opacity: 0.65 }}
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
    </View>
  );
}
