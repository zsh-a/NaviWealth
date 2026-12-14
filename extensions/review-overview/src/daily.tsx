import { InspectionLayer } from "naviwealth-sdk/assets/trend";
import { civilDate } from "naviwealth-sdk/format";
import {
  Action,
  DesignIcon,
  DesignText,
  IconAction,
  palette,
  selectionHaptic,
} from "naviwealth-sdk/ui";
import { computed, reduceMotion, View } from "nsh";
import { Button } from "nsh/base";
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
      disabled={!available()}
      onPress={() => props.point && props.onDay(props.point.day)}
      activeStyle={{ opacity: 0.65 }}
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
  const active = computed(() => dayIndex(points(), props.day, props.marks));
  const selected = () => points()[active()];
  let lastTick = 0;
  const choose = (index: number) => {
    const point = points()[index];
    if (point) {
      const now = Date.now();
      if (active() !== index && now - lastTick >= 80) {
        selectionHaptic();
        lastTick = now;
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
  const step = (n: number) => (
    <IconAction
      id={n < 0 ? "previous-day" : "next-day"}
      label={n < 0 ? tr("前一天") : tr("后一天")}
      icon={n < 0 ? "back" : "chevron"}
      disabled={!points()[active() + n]}
      run={() => choose(active() + n)}
    />
  );
  return () =>
    points().length === 1 ? (
      <Action
        variant="quiet"
        id={props.intake ? "open-intake-day" : "open-plot-day"}
        label={tr("查看当天记录")}
        run={() => props.onDay(points()[0].day)}
      />
    ) : (
      <View testID={props.intake ? "review-intake-week" : "review-daily-plot"}>
        <View style={{ flexDirection: "row", position: "relative" }}>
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
            points().map((point, i) => {
              const missing = point.value === null;
              const dot = props.dots || missing;
              const { base, y } = axis();
              const height = missing
                ? 4
                : dot
                  ? 8
                  : Math.max(3, Math.abs(base - y(point.value ?? 0)));
              const top = missing
                ? 83
                : dot
                  ? y(point.value ?? 0) - 4
                  : (point.value ?? 0) < 0
                    ? base
                    : base - height;
              const focused = () => i === active();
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
                      backgroundColor: focused() ? p().accentSoft : "transparent",
                      transitionProperty: "backgroundColor",
                      transitionDuration: reduceMotion() ? 0 : 120,
                    }}
                  >
                    <View
                      style={{
                        marginTop: top,
                        width: missing ? 4 : dot ? 8 : "64%",
                        maxWidth: 22,
                        height,
                        borderRadius: 4,
                        backgroundColor: missing
                          ? p().faint
                          : props.goal != null && (point.value ?? 0) > props.goal
                            ? p().caution
                            : props.intake || props.dots
                              ? p().bodyMark
                              : p().accent,
                        opacity: focused() ? 1 : 0.56,
                      }}
                    />
                  </View>
                  {points().length <= 7 && (
                    <DesignText variant="caption" tone={focused() ? "accent" : "muted"} numeric>
                      {Number(point.day.slice(-2))}
                    </DesignText>
                  )}
                  {props.marks && (
                    <View
                      style={{
                        height: 4,
                        width: 4,
                        borderRadius: 2,
                        backgroundColor: marked(point.day) ? p().accent : "transparent",
                      }}
                    />
                  )}
                </View>
              );
            })
          }
          <InspectionLayer
            testID="review-day-inspector"
            onInspect={(x) =>
              choose(Math.min(points().length - 1, Math.floor(x * points().length)))
            }
          />
        </View>
        {points().length > 7 && (
          <View
            accessibilityElementsHidden
            style={{ flexDirection: "row", justifyContent: "space-between", paddingTop: 4 }}
          >
            {() =>
              [0, 1, 2, 3, 4].map((tick) => {
                const i = Math.round((tick * (points().length - 1)) / 4);
                return (
                  <DesignText variant="caption" tone={i === active() ? "accent" : "muted"} numeric>
                    {Number(points()[i]?.day.slice(-2))}
                  </DesignText>
                );
              })
            }
          </View>
        )}
        <View style={{ flexDirection: "row", alignItems: "center" }}>
          {step(-1)}
          <DayLink
            point={selected()}
            linked={!!props.reset}
            id={props.intake ? "open-intake-day" : "open-plot-day"}
            marked={marked(selected()?.day)}
            onDay={props.onDay}
          />
          {props.reset && (
            <Action variant="quiet" size="compact" label={tr("回到本期")} run={props.reset} />
          )}
          {step(1)}
        </View>
        {props.intake && (props.goal != null || marked(selected()?.day)) && (
          <DesignText variant="caption" tone="muted">
            {[
              props.goal == null ? null : tr("目标 %{v} kcal", { v: props.goal }),
              marked(selected()?.day) ? tr("有体重记录") : null,
            ]
              .filter(Boolean)
              .join(" · ")}
          </DesignText>
        )}
      </View>
    );
}
