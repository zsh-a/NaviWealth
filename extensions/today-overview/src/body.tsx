import { civilDate } from "naviwealth-sdk/format";
import { DesignIcon, DesignText, pressed } from "naviwealth-sdk/ui";
import { locale, View } from "nsh";
import { Button } from "nsh/base";
import { grouped, measure, type Summary, type TodayActions } from "./format";
import { tr } from "./i18n";

/** Only the measurement opens weight detail. Wearable facts describe the selected day. */
export function Body(
  props: TodayActions & {
    day: string;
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
    const wearable = [
      minutes !== null && {
        label: tr("昨夜睡眠"),
        value: tr("%{v} 时 %{v1} 分", { v: Math.floor(minutes / 60), v1: minutes % 60 }),
      },
      day?.burned_kcal !== undefined && {
        label: tr("总消耗"),
        value: `${grouped(day.burned_kcal)} kcal`,
      },
    ].filter((fact) => !!fact);
    // One quiet line: when it was measured if not today, then what changed.
    const detail = [
      b &&
        b.day !== props.day &&
        civilDate(b.day, locale(), false, b.day.slice(0, 4) !== props.day.slice(0, 4)),
      b?.weekly_change_kg != null &&
        tr("7 天 %{v}%{v1}", {
          v: b.weekly_change_kg > 0 ? "+" : "",
          v1: measure(b.weekly_change_kg, "kg", 1),
        }),
      fat,
    ].filter((part) => !!part);
    return (
      <View testID="today-body">
        {b ? (
          <Button
            testID="extension-action-body"
            accessibilityLabel={[tr("查看身体指标"), measure(b.kg, "kg", 1), measuredOn, trend, fat]
              .filter(Boolean)
              .join(", ")}
            onPress={() => props.action("body")}
            activeStyle={pressed("row")}
            style={{
              minHeight: 56,
              paddingVertical: 6,
              flexDirection: "row",
              alignItems: "center",
              gap: 10,
              backgroundColor: "transparent",
            }}
          >
            <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
              <DesignText variant="headline">{tr("体重")}</DesignText>
              {detail.length > 0 && (
                <DesignText variant="caption" tone="muted" numeric>
                  {detail.join(" · ")}
                </DesignText>
              )}
            </View>
            <DesignText variant="amount" numeric>
              {measure(b.kg, "kg", 1)}
            </DesignText>
            <DesignIcon icon="chevron" size={15} tone="muted" />
          </Button>
        ) : (
          <DesignText variant="headline">{tr("身体")}</DesignText>
        )}
        {wearable.length > 0 && (
          <View style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 16, rowGap: 4 }}>
            {wearable.map((fact) => (
              <DesignText variant="caption" tone="muted" numeric>
                {`${fact.label} ${fact.value.replaceAll(" ", "\u00a0")}`}
              </DesignText>
            ))}
          </View>
        )}
      </View>
    );
  };
}
