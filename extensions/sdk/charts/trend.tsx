import { computed, locale, type Signal, View } from "nsh";
import { Button } from "nsh/base";
import { Area, Grid, Line, Plot } from "nsh/base/plot";
import { tr } from "../copy";
import { civilDate } from "../format";
import { displayMoneyLabel } from "../money";
import { Action, DesignIcon, DesignText, palette } from "../ui";
import { dragHaptic } from "../ui/haptics";
import { duration, pressed } from "../ui/motion";
import { seriesSelection } from "../ui/selection";
import {
  type Model,
  nearestRow,
  type Observed,
  type Row,
  type TrendProps,
  usePlotModel,
} from "./trend-model";

export { type ChartPoint, nearestRow } from "./trend-model";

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
function TrendMarks(props: {
  model: Model;
  color: string;
  reference?: TrendProps["reference"];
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

/** Tap, hold or drag sideways to read a day. Vertical scroll belongs to the page. */
export function InspectionLayer(props: { testID: string; onInspect: (fraction: number) => void }) {
  let width = 0;
  function inspect(x: number) {
    if (width > 0) {
      props.onInspect(Math.max(0, Math.min(1, x / width)));
    }
  }
  return (
    <View
      testID={props.testID}
      focusable={false}
      style={{ position: "absolute", top: 0, bottom: 0, left: 0, right: 0 }}
      onLayout={(e) => {
        width = e.bounds.size.width;
      }}
      onPress={(e) => inspect(e.position.x)}
      onLongPress={(e) => inspect(e.position.x)}
      onMoveShouldSetResponder={(_, g) =>
        g.numberActiveTouches === 1 && Math.abs(g.dx) > 4 && Math.abs(g.dx) > Math.abs(g.dy) * 1.5
      }
      onResponderGrant={(e) => {
        inspect(e.locationX);
        return true;
      }}
      onResponderMove={(e) => inspect(e.locationX)}
      onResponderRelease={(e) => inspect(e.locationX)}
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
      variant="quiet"
      size="compact"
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
          selected={empty() ? undefined : selected()}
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
    </View>
  );
}
