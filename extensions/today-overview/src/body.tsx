import { civilDate } from "naviwealth-sdk/format";
import { DesignText, pressed } from "naviwealth-sdk/ui";
import { locale, View } from "nsh";
import { Button } from "nsh/base";
import { grouped, measure, type Summary, type TodayActions, wideMetrics } from "./format";
import { tr } from "./i18n";

/** Keep the latest weigh-in and today’s wearable record as separate touch targets. */
export function Body(
  props: TodayActions & {
    day: string;
    openWearable?: (day: string) => void;
    body: Summary["body"];
    wearable: Summary["garmin"]["summary"];
  },
) {
  return () => {
    const b = props.body;
    const day = props.wearable;
    const minutes = day?.sleep_seconds === undefined ? null : Math.round(day.sleep_seconds / 60);
    const measuredOn = b ? tr("最近体重 · %{day}", { day: b.day }) : undefined;
    const trend =
      b?.weekly_change_kg != null
        ? tr("近 7 天趋势 %{v}", { v: measure(b.weekly_change_kg, "kg", 1) })
        : undefined;
    const fat =
      b?.body_fat_percent != null ? `${tr("体脂率")} ${b.body_fat_percent.toFixed(1)}%` : undefined;
    const sleep =
      minutes === null
        ? null
        : tr("%{v} 时 %{v1} 分", { v: Math.floor(minutes / 60), v1: minutes % 60 });
    const burned = day?.burned_kcal === undefined ? null : `${grouped(day.burned_kcal)} kcal`;
    const date =
      b && b.day !== props.day
        ? civilDate(b.day, locale(), false, b.day.slice(0, 4) !== props.day.slice(0, 4))
        : "";
    const delta =
      b?.weekly_change_kg != null
        ? tr("7 天 %{v}%{v1}", {
            v: b.weekly_change_kg > 0 ? "+" : "",
            v1: measure(b.weekly_change_kg, "kg", 1),
          })
        : "";
    const metrics = [
      ...(b ? [{ label: tr("体重"), value: measure(b.kg, "kg", 1) }] : []),
      ...(b?.body_fat_percent != null
        ? [{ label: tr("体脂率"), value: `${b.body_fat_percent.toFixed(1)}%` }]
        : []),
    ];
    // Keep at most three columns. With a full row, total burn remains in
    // the saved wearable detail, never behind the weight measurement.
    const wearable = [
      ...(sleep ? [{ label: tr("昨夜睡眠"), value: sleep }] : []),
      ...(burned && (!sleep || metrics.length < 2 || !props.openWearable)
        ? [{ label: tr("总消耗"), value: burned }]
        : []),
    ];
    const count = metrics.length + wearable.length;
    const horizontal = wideMetrics() && count > 1 && count <= 3;
    function reading(item: { label: string; value: string }) {
      return (
        <View
          style={{
            flex: horizontal ? 1 : undefined,
            flexDirection: horizontal ? "column" : "row",
            alignItems: horizontal ? "flex-start" : "baseline",
            flexWrap: horizontal ? "nowrap" : "wrap",
            justifyContent: horizontal ? "flex-start" : "space-between",
            gap: 4,
          }}
        >
          <DesignText
            variant={horizontal ? "caption" : "body"}
            tone={horizontal ? "muted" : "body"}
          >
            {item.label}
          </DesignText>
          <DesignText fit variant="callout" numeric>
            {item.value}
          </DesignText>
        </View>
      );
    }
    const single = !!b && metrics.length === 1 && !wearable.length;
    const footer = [date, delta].filter(Boolean).join(" · ");
    return (
      <View testID="today-body" style={{ gap: 4 }}>
        {!single && <DesignText variant="headline">{tr("身体")}</DesignText>}
        <View style={{ flexDirection: horizontal ? "row" : "column", gap: horizontal ? 12 : 0 }}>
          {b && (
            <Button
              testID="extension-action-body"
              accessibilityLabel={[
                tr("查看身体指标"),
                measure(b.kg, "kg", 1),
                measuredOn,
                trend,
                fat,
              ]
                .filter(Boolean)
                .join(", ")}
              onPress={() => props.action("body")}
              activeStyle={pressed("row")}
              style={{
                flex: horizontal ? metrics.length : undefined,
                minHeight: 48,
                justifyContent: horizontal ? "flex-start" : "center",
                backgroundColor: "transparent",
                gap: 3,
              }}
            >
              <View
                style={{ flexDirection: horizontal ? "row" : "column", gap: horizontal ? 12 : 4 }}
              >
                {metrics.map(reading)}
              </View>
              {!!footer && (
                <DesignText variant="caption" numeric tone="muted">
                  {footer}
                </DesignText>
              )}
            </Button>
          )}
          {wearable.length > 0 && day && (
            <Button
              testID="extension-action-wearable"
              disabled={!props.openWearable}
              onPress={() => props.openWearable?.(day.day)}
              activeStyle={pressed("row")}
              style={{
                flex: horizontal ? wearable.length : undefined,
                minHeight: 48,
                justifyContent: horizontal ? "flex-start" : "center",
                backgroundColor: "transparent",
              }}
            >
              <View
                style={{ flexDirection: horizontal ? "row" : "column", gap: horizontal ? 12 : 4 }}
              >
                {wearable.map(reading)}
              </View>
            </Button>
          )}
        </View>
      </View>
    );
  };
}
