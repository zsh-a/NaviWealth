import { InspectionLayer, RangeAction } from "naviwealth-sdk/assets/trend";
import { civilDate } from "naviwealth-sdk/format";
import {
  Action,
  DesignIcon,
  DesignText,
  dragHaptic,
  duration,
  palette,
  pressed,
  seriesSelection,
} from "naviwealth-sdk/ui";
import { computed, createAnimatedValue, effect, reduceMotion, View } from "nsh";
import { Button } from "nsh/base";
import { Line, Plot } from "nsh/base/plot";
import { tr } from "./i18n";

export type Observation = { day: string; value: number | null; amount: string | null };

/** Selection and navigation share the same fallback, even on a mixed meal/weight week. */
export function dayIndex(points: Observation[], day?: string, marks?: string[]) {
  const i = points.findIndex((point) => point.day === day);
  return i >= 0
    ? i
    : points.reduce(
        (last, point, at) => (point.value !== null || marks?.includes(point.day) ? at : last),
        0,
      );
}

export function DayLink(props: {
  id: string;
  point?: { day: string; amount: string | null };
  marked?: boolean;
  linked?: boolean;
  onDay: (day: string) => void;
  /** Days are chosen on the plot; assistive technology steps through them here. */
  step?: (by: number) => void;
}) {
  const available = () => props.point?.amount != null || !!props.marked;
  const date = () => props.point && civilDate(props.point.day);
  const value = () => props.point?.amount ?? tr("未记录");
  return (
    <Button
      testID={`extension-action-${props.id}`}
      accessibilityLabel={[date(), value(), available() && tr("查看当天记录")]
        .filter(Boolean)
        .join(" · ")}
      accessibilityActions={
        props.step && [
          { name: "previous-day", label: tr("前一天") },
          { name: "next-day", label: tr("后一天") },
        ]
      }
      onAccessibilityAction={({ actionName }) => props.step?.(actionName === "next-day" ? 1 : -1)}
      disabled={!available()}
      onPress={() => props.point && props.onDay(props.point.day)}
      activeStyle={pressed("row")}
      style={{
        flexGrow: 1,
        flexShrink: 1,
        minWidth: 0,
        minHeight: 48,
        flexDirection: "row",
        flexWrap: "wrap",
        alignItems: "center",
        alignContent: "center",
        justifyContent: "center",
        columnGap: 6,
        backgroundColor: "transparent",
      }}
    >
      <DesignText
        variant="subhead"
        tone="muted"
        testID="review-day"
        accessibilityLabel={props.point?.day}
      >
        {date()}
      </DesignText>
      <DesignText
        variant="callout"
        numeric
        tone={available() ? "accent" : "muted"}
        testID="review-day-value"
      >
        {props.linked && available() ? tr("查看当天记录") : value()}
      </DesignText>
      {available() && <DesignIcon icon="chevron" size={14} tone="accent" />}
    </Button>
  );
}

/** One column per civil day. The amount is exact text; coordinates are only for drawing. */
export function DailyPlot(props: {
  points: Observation[];
  dots?: boolean;
  /** Days that open even without an amount, such as a lone weigh-in. */
  marks?: string[];
  goal?: number | null;
  day?: string;
  onInspect: (day: string) => void;
  onDay: (day: string) => void;
  intake?: boolean;
  reset?: () => void;
}) {
  const p = palette();
  const points = () => props.points;
  const marked = (d: string) => props.marks?.includes(d);
  const count = computed(() => points().length);
  const single = computed(() => count() === 1);
  // Resampling a week as a month has no one-to-one mapping. Settle only
  // the new plot; never interpolate dates, labels or measured amounts.
  const lift = createAnimatedValue(0);
  let prior = count();
  effect(() => {
    const next = count();
    if (reduceMotion()) {
      lift.set(0);
    } else if (prior > 1 && next > 1 && prior !== next) {
      lift.set(3);
      void lift.timing(0, { duration: duration("chart") });
    }
    prior = next;
  });
  // The calendar changes on a period switch, not on every drag sample.
  const byDay = computed(() => new Map(points().map((point, i) => [point.day, i])));
  const fallback = computed(() => dayIndex(points(), undefined, props.marks));
  const active = computed(() => byDay().get(props.day ?? "") ?? fallback());
  const selected = () => points()[active()];
  const anchor = seriesSelection<string | null>(
    () => `${points()[0]?.day}:${points().at(-1)?.day}`,
    null,
  );
  const start = () => points().find((point) => point.day === anchor());
  const indexAt = (x: number) => Math.min(points().length - 1, Math.floor(x * points().length));
  const tick = dragHaptic();
  const choose = (index: number) => {
    const point = points()[index];
    if (point && point.day !== props.day) {
      if (active() !== index) {
        tick();
      }
      props.onInspect(point.day);
    }
  };
  const axis = computed(() => {
    const values = points().flatMap((point) => (point.value === null ? [] : [point.value]));
    if (!props.dots || !values.length) {
      values.push(0);
    }
    if (props.goal != null) {
      values.push(props.goal);
    }
    const high = Math.max(...values);
    const low = Math.min(...values);
    const y = (v: number) =>
      high === low ? (props.dots ? 44 : 85) : 4 + (80 * (high - v)) / (high - low);
    return { y, base: y(0) };
  });
  // Join the readings that exist; a missing day stays an unmarked step.
  const curve = computed(() =>
    points().flatMap((point, i) =>
      point.value === null ? [] : [{ x: i + 0.5, y: 90 - axis().y(point.value) }],
    ),
  );
  return () =>
    single() ? (
      <Action
        variant="quiet"
        id={props.intake ? "open-intake-day" : "open-plot-day"}
        label={tr("查看当天记录")}
        run={() => props.onDay(points()[0].day)}
      />
    ) : (
      <View testID={props.intake ? "review-intake-week" : "review-daily-plot"}>
        <View
          style={{ flexDirection: "row", position: "relative", transform: [{ translateY: lift }] }}
        >
          {props.goal != null && (
            <View
              style={{
                position: "absolute",
                left: 0,
                right: 0,
                top: axis().y(props.goal ?? 0),
                height: 1,
                backgroundColor: p().lineStrong,
              }}
            />
          )}
          {!props.dots && axis().base < 83 && (
            <View
              style={{
                position: "absolute",
                left: 0,
                right: 0,
                top: axis().base,
                height: 1,
                backgroundColor: p().lineStrong,
              }}
            />
          )}
          {() =>
            Array.from({ length: count() }, (_, i) => {
              const point = () => points()[i];
              const mark = computed(() => {
                const value = point()?.value ?? null;
                const missing = value === null;
                const dot = props.dots || missing;
                const { base, y } = axis();
                const height = missing ? 4 : dot ? 8 : Math.max(3, Math.abs(base - y(value ?? 0)));
                const top = missing
                  ? 83
                  : dot
                    ? y(value ?? 0) - 4
                    : (value ?? 0) < 0
                      ? base
                      : base - height;
                // Inset the painted mark inside a fixed track. Both edges can
                // move across zero without re-laying out the axis on every frame.
                return {
                  missing,
                  dot,
                  clip: `inset(${top}px 0px ${90 - top - height}px 0px round 4px)`,
                };
              });
              const focused = computed(() => i === active());
              return (
                <View
                  accessibilityElementsHidden
                  style={{ flex: 1, minWidth: 0, alignItems: "center", gap: 4 }}
                >
                  <View
                    style={{
                      height: 90,
                      width: "100%",
                      alignItems: "center",
                      maxWidth: 36,
                      borderRadius: 6,
                      backgroundColor:
                        focused() || anchor() === point()?.day ? p().accentSoft : "transparent",
                      transitionProperty: "backgroundColor",
                      transitionDuration: duration("control"),
                    }}
                  >
                    <View
                      style={{
                        height: 90,
                        width: mark().missing ? 4 : mark().dot ? 8 : "64%",
                        maxWidth: 22,
                        clipPath: mark().clip,
                        transitionProperty: "clip-path",
                        transitionDuration: duration("chart"),
                        transitionTimingFunction: "ease-out",
                        backgroundColor: mark().missing
                          ? // A month of placeholders would outweigh the readings.
                            count() > 7
                            ? "transparent"
                            : p().faint
                          : props.goal != null && (point()?.value ?? 0) > props.goal
                            ? p().caution
                            : props.intake || props.dots
                              ? p().bodyMark
                              : p().accent,
                        opacity: focused() ? 1 : 0.56,
                      }}
                    />
                  </View>
                  {count() <= 7 && (
                    <DesignText variant="caption" tone={focused() ? "accent" : "muted"} numeric>
                      {Number(point()?.day.slice(-2))}
                    </DesignText>
                  )}
                </View>
              );
            })
          }
          {props.dots && curve().length > 1 && (
            <View
              accessibilityElementsHidden
              style={{ position: "absolute", left: 0, right: 0, top: 0, height: 90 }}
            >
              <Plot
                data={curve()}
                x="x"
                y="y"
                xScale={{ type: "linear", domain: [0, count()] }}
                yScale={{ type: "linear", domain: [0, 90] }}
                interactive={false}
                style={{ height: "100%" }}
              >
                <Line
                  data={curve()}
                  x="x"
                  y="y"
                  curve="linear"
                  style={{ stroke: p().bodyMark, strokeWidth: 1.5, opacity: 0.5 }}
                />
              </Plot>
            </View>
          )}
          <InspectionLayer
            testID="review-day-inspector"
            onInspect={(x) => choose(indexAt(x))}
            onAnchor={(x) => {
              const row = points()[indexAt(x)];
              if (row?.value != null) {
                anchor.set(row.day);
              }
            }}
          />
        </View>
        {count() > 7 && (
          <View
            accessibilityElementsHidden
            style={{ flexDirection: "row", justifyContent: "space-between", paddingTop: 4 }}
          >
            {() =>
              [0, 1, 2, 3, 4].map((tick) => {
                const i = Math.round((tick * (count() - 1)) / 4);
                return (
                  <DesignText variant="caption" tone={i === active() ? "accent" : "muted"} numeric>
                    {Number(points()[i]?.day.slice(-2))}
                  </DesignText>
                );
              })
            }
          </View>
        )}
        <View style={{ flexDirection: "row", alignItems: "center", minHeight: 48 }}>
          <DayLink
            point={selected()}
            linked={!!props.reset}
            id={props.intake ? "open-intake-day" : "open-plot-day"}
            marked={marked(selected()?.day)}
            onDay={props.onDay}
            step={(n) => choose(active() + n)}
          />
          {props.reset && (
            <Action
              variant="quiet"
              size="compact"
              label={tr("回到本期")}
              run={() => {
                anchor.set(null);
                props.reset?.();
              }}
            />
          )}
        </View>
        {(!!start() || !!props.day) && (
          <RangeAction
            anchor={anchor}
            start={start()}
            current={selected()?.day}
            disabled={selected()?.value == null}
          />
        )}
        {props.intake && props.goal != null && (
          <DesignText variant="caption" tone="muted">
            {tr("目标 %{v} kcal", { v: props.goal })}
          </DesignText>
        )}
      </View>
    );
}
