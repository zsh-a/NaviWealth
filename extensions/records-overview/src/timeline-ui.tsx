import { displayAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, palette } from "naviwealth-sdk/ui";
import { computed, fontScale, View } from "nsh";
import { tr } from "./i18n";
import { dateLabel } from "./presentation";
import type { Kind } from "./queries";

/** Daily energy is an estimate: whole kilocalories, grouped like money. */
function groupedKcal(kcal: number) {
  return Math.round(kcal)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

export function DateTitle(props: { day: string; current?: string }) {
  const label = computed(() => dateLabel(props.day, props.current));
  return (
    <View
      style={{
        flexDirection: "row",
        alignItems: "baseline",
        flexShrink: 0,
        maxWidth: "100%",
        flexWrap: fontScale() > 1.3 ? "wrap" : "nowrap",
        gap: 8,
      }}
    >
      <DesignText variant="headline">{label().relative ?? label().date}</DesignText>
      <DesignText variant="caption" tone="muted">
        {label().relative ? label().date : label().weekday}
      </DesignText>
    </View>
  );
}

export function DateBand(props: {
  day: NaviExtension.RecordDay;
  focused?: boolean;
  kind: Kind;
  filtered: boolean;
  current?: string;
}) {
  const totals = computed(() =>
    [
      ...(props.kind === "transaction" || props.kind === "all" ? props.day.spending : []).map(
        (item) => tr("净支出 %{v}", { v: displayAmount(item.minor, item.currency) }),
      ),
      ((props.kind === "all" && !props.day.spending.length) || props.kind === "meal") &&
      props.day.kcal !== null
        ? tr("饮食 %{v} kcal", { v: groupedKcal(props.day.kcal) })
        : null,
      (props.kind === "body" ||
        props.kind === "weight" ||
        (props.kind === "all" && !props.day.spending.length && props.day.kcal === null)) &&
      props.day.weight_kg !== null
        ? tr("体重 %{weight_kg} kg", { weight_kg: props.day.weight_kg })
        : null,
      (props.kind === "body" || props.kind === "garmin") && props.day.garmin
        ? tr("有 Garmin 记录")
        : null,
    ].filter((value): value is string => value !== null),
  );
  const p = palette();
  const single = () => props.day.records === 1 && !props.filtered;
  const inline = () => !single() && !props.filtered && totals().length === 1;
  return (
    <View
      testID={`extension-timeline-day-${props.day.day}`}
      style={{
        ...(props.focused ? p().glass.date : {}),
        paddingHorizontal: p().gutter,
      }}
    >
      <View
        style={{
          paddingTop: props.focused ? 4 : 16,
          paddingBottom: 6,
          gap: 4,
        }}
      >
        <View
          style={{
            flexDirection: "row",
            alignItems: "baseline",
            justifyContent: "space-between",
            flexWrap: "wrap",
            gap: 4,
          }}
        >
          {props.focused ? (
            !props.filtered &&
            inline() && (
              <DesignText variant="caption" tone="muted">
                {tr("%{records} 条记录", { records: props.day.records })}
              </DesignText>
            )
          ) : (
            <DateTitle day={props.day.day} current={props.current} />
          )}
          {!single() && (props.filtered || totals().length <= 1) && (
            <DesignText variant="caption" tone="muted" numeric>
              {inline()
                ? totals()[0]
                : props.filtered
                  ? tr("匹配 %{records} 条", { records: props.day.records })
                  : tr("%{records} 条记录", { records: props.day.records })}
            </DesignText>
          )}
        </View>
        {props.day.records > 1 && !inline() && totals().length > 0 && (
          <View
            style={{
              flexDirection: fontScale() > 1.3 ? "column" : "row",
              flexWrap: "wrap",
              gap: 8,
              minWidth: 0,
            }}
          >
            {totals().map((value) => (
              <View style={{ maxWidth: "100%", flexShrink: 1 }}>
                <DesignText variant="caption" tone="muted">
                  {value}
                </DesignText>
              </View>
            ))}
          </View>
        )}
      </View>
    </View>
  );
}
