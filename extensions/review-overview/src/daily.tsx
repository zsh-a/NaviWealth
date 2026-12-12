import { InspectionLayer } from "naviwealth-sdk/assets/trend";
import { civilDate } from "naviwealth-sdk/format";
import { Action, DesignText, IconAction, palette } from "naviwealth-sdk/ui";
import { computed, signal, View } from "nsh";
import { tr } from "./i18n";

export type Observation = { day: string; value: number | null; amount: string | null };

/** One column per civil day. The amount is exact text; coordinates are only for drawing. */
export function DailyPlot(props: {
  points: Observation[];
  dots?: boolean;
  marks?: string[];
  goal?: number | null;
  onDay?: (day: string) => void;
}) {
  const p = palette();
  const day = signal("");
  const points = () => props.points;
  const marked = (d: string) => props.marks?.includes(d);
  const recorded = (point: Observation) => point.value !== null || marked(point.day);
  const active = computed(() => {
    const i = points().findIndex((point) => point.day === day());
    if (i >= 0) {
      return i;
    }
    return points().reduce((last, point, at) => (recorded(point) ? at : last), 0);
  });
  const selected = () => points()[active()];
  const choose = (index: number) => day.set(points()[index]?.day ?? "");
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
  return (
    <View testID={props.onDay ? "review-intake-week" : "review-daily-plot"}>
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
          onInspect={(x) => choose(Math.min(points().length - 1, Math.floor(x * points().length)))}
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
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "row",
            alignItems: "baseline",
            justifyContent: "center",
            flexWrap: "wrap",
            columnGap: 10,
          }}
        >
          <DesignText
            variant="subhead"
            tone="muted"
            testID="review-day"
            accessibilityLabel={selected()?.day}
          >
            {selected() && civilDate(selected().day)}
          </DesignText>
          <DesignText variant="callout" numeric testID="review-day-value">
            {selected()?.amount ?? tr("未记录")}
          </DesignText>
        </View>
        {step(1)}
      </View>
      {props.onDay && (
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            columnGap: 6,
          }}
        >
          <DesignText variant="caption" tone="muted">
            {[
              props.goal == null ? null : tr("目标 %{v} kcal", { v: props.goal }),
              marked(selected()?.day) ? tr("有体重记录") : null,
            ]
              .filter(Boolean)
              .join(" · ")}
          </DesignText>
          <Action
            id="open-intake-day"
            variant="quiet"
            size="compact"
            disabled={!selected() || !recorded(selected())}
            label={tr("查看当天记录")}
            run={() => props.onDay?.(selected().day)}
          />
        </View>
      )}
    </View>
  );
}
