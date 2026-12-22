import { civilDate } from "naviwealth-sdk/format";
import { DesignIcon, DesignText, pressed } from "naviwealth-sdk/ui";
import { locale, View } from "nsh";
import { Button } from "nsh/base";
import { grouped, measure, type Summary, type TodayActions } from "./format";
import { tr } from "./i18n";

/** One line of the latest observations. The weigh-in's own page has the rest. */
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
    const facts = [
      b?.body_fat_percent != null && {
        label: tr("体脂率"),
        value: `${b.body_fat_percent.toFixed(1)}%`,
      },
      minutes !== null && {
        label: tr("昨夜睡眠"),
        value: tr("%{v} 时 %{v1} 分", { v: Math.floor(minutes / 60), v1: minutes % 60 }),
      },
      day?.burned_kcal !== undefined && {
        label: tr("总消耗"),
        value: `${grouped(day.burned_kcal)} kcal`,
      },
    ].filter((fact) => !!fact);
    return (
      <View testID="today-body">
        <Button
          testID="extension-action-body"
          accessibilityLabel={[
            b ? tr("查看身体指标") : tr("身体"),
            b && measure(b.kg, "kg", 1),
            measuredOn,
            trend,
            ...facts.map((fact) => `${fact.label} ${fact.value}`),
          ]
            .filter(Boolean)
            .join(", ")}
          disabled={!b}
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
          <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
            <View
              style={{
                flexDirection: "row",
                flexWrap: "wrap",
                alignItems: "baseline",
                columnGap: 8,
              }}
            >
              <DesignText variant="headline">{b ? tr("体重") : tr("身体")}</DesignText>
              {b && (
                <>
                  <DesignText variant="headline" numeric>
                    {measure(b.kg, "kg", 1)}
                  </DesignText>
                  {b.weekly_change_kg !== null && (
                    <DesignText variant="caption" tone="muted" numeric accessibilityLabel={trend}>
                      {tr("7 天 %{v}%{v1}", {
                        v: b.weekly_change_kg > 0 ? "+" : "",
                        v1: measure(b.weekly_change_kg, "kg", 1),
                      })}
                    </DesignText>
                  )}
                  <DesignText variant="caption" tone="muted" accessibilityLabel={measuredOn}>
                    {b.day === props.day
                      ? tr("今天")
                      : civilDate(
                          b.day,
                          locale(),
                          false,
                          b.day.slice(0, 4) !== props.day.slice(0, 4),
                        )}
                  </DesignText>
                </>
              )}
            </View>
            {facts.length > 0 && (
              <View style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 14, rowGap: 2 }}>
                {facts.map((fact) => (
                  <View style={{ flexDirection: "row", gap: 4 }}>
                    <DesignText variant="caption" tone="muted">
                      {fact.label}
                    </DesignText>
                    <DesignText variant="caption" numeric>
                      {fact.value}
                    </DesignText>
                  </View>
                ))}
              </View>
            )}
          </View>
          {b && <DesignIcon icon="chevron" size={15} tone="muted" />}
        </Button>
      </View>
    );
  };
}
