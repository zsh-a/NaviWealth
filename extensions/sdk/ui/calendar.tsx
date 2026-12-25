import { Canvas, computed, locale, localeSettings, View } from "nsh";
import { Button } from "nsh/base";
import { tr } from "../copy";
import { selectionHaptic } from "./haptics";
import { Stack } from "./layout";
import { pressed } from "./motion";
import { DesignText, palette, type Tone, toneColor } from "./primitives";

export type HeatPoint = {
  day: string;
  value: number | null;
  label?: string;
  caution?: boolean;
  tone?: Tone;
};
function sunday() {
  return !locale().toLowerCase().startsWith("zh") && localeSettings().firstDayOfWeek === 7;
}

export function Heatmap(props: {
  label: string;
  unit: string;
  points: HeatPoint[];
  max: number;
  goal?: number;
  marks?: string[];
  actionPrefix?: string;
  selected?: string;
  onDay: (day: string) => void;
}) {
  const colors = palette();
  const cells = computed(() => {
    const offset = props.points.length ? column(props.points[0].day) : 0;
    const result = [...Array<null>(offset).fill(null), ...props.points];
    while (result.length % 7 !== 0) {
      result.push(null);
    }
    return result;
  });
  return () => (
    <Stack gap={6} testID="extension-heatmap">
      <DesignText>{props.unit ? `${props.label} · ${props.unit}` : props.label}</DesignText>
      <View style={{ flexDirection: "row", gap: 4 }}>
        {(sunday()
          ? [tr("日"), tr("一"), tr("二"), tr("三"), tr("四"), tr("五"), tr("六")]
          : [tr("一"), tr("二"), tr("三"), tr("四"), tr("五"), tr("六"), tr("日")]
        ).map((day) => (
          <View style={{ flex: 1, alignItems: "center" }}>
            <DesignText variant="subhead" tone="muted">
              {day}
            </DesignText>
          </View>
        ))}
      </View>
      {Array.from({ length: cells().length / 7 }, (_, week) => (
        <View style={{ flexDirection: "row", gap: 4 }}>
          {cells()
            .slice(week * 7, week * 7 + 7)
            .map((point) =>
              point ? (
                <Button
                  testID={
                    point.value !== null || props.marks?.includes(point.day)
                      ? `extension-action-${props.actionPrefix ?? "day"}-${point.day}`
                      : undefined
                  }
                  accessibilityLabel={`${point.day} ${point.label ?? (point.value === null ? tr("未记录") : `${point.value} ${props.unit}`)}`}
                  accessibilityState={{ selected: props.selected === point.day }}
                  disabled={point.value === null && !props.marks?.includes(point.day)}
                  onPress={() => {
                    if (props.selected !== point.day) {
                      selectionHaptic();
                    }
                    props.onDay(point.day);
                  }}
                  style={{
                    flex: 1,
                    minHeight: 44,
                    borderWidth: props.selected === point.day ? 2 : 0,
                    borderColor: colors().ink,
                    borderRadius: 9,
                    padding: 0,
                    backgroundColor: point.value === null ? "transparent" : colors().accentSoft,
                    alignItems: "center",
                    justifyContent: "center",
                  }}
                >
                  <View
                    style={{
                      position: "absolute",
                      top: 0,
                      right: 0,
                      bottom: 0,
                      left: 0,
                      borderRadius: 9,
                      backgroundColor: point.tone
                        ? toneColor(colors(), point.tone)
                        : point.caution ||
                            (props.goal != null && point.value != null && point.value > props.goal)
                          ? colors().caution
                          : colors().accent,
                      opacity:
                        point.value === null
                          ? 0
                          : props.goal != null && props.goal > 0
                            ? 0.15 +
                              Math.min(0.4, (Math.abs(point.value - props.goal) / props.goal) * 0.8)
                            : Math.min(
                                0.34,
                                (Math.abs(point.value) / Math.max(props.max, Number.EPSILON)) *
                                  0.34,
                              ),
                    }}
                  />
                  <DesignText variant="subhead" tone={point.value === null ? "muted" : "ink"}>
                    {point.day.endsWith("-01") && point.day !== props.points[0].day
                      ? `${Number(point.day.slice(5, 7))}/1`
                      : Number(point.day.slice(-2))}
                  </DesignText>
                  {props.marks?.includes(point.day) && (
                    <View
                      style={{
                        backgroundColor: colors().accent,
                        borderRadius: 999,
                        width: 4,
                        height: 4,
                      }}
                    />
                  )}
                </Button>
              ) : (
                <View style={{ flex: 1 }} />
              ),
            )}
        </View>
      ))}
      {props.goal != null && (
        <View style={{ flexDirection: "row", gap: 10, flexWrap: "wrap" }}>
          <DesignText tone="accent" variant="caption">
            {tr("低于或达到目标")}
          </DesignText>
          <DesignText tone="caution" variant="caption">
            {tr("高于目标")}
          </DesignText>
          <DesignText variant="subhead" tone="muted">
            {tr("颜色越深偏差越大")}
          </DesignText>
        </View>
      )}
    </Stack>
  );
}

function column(day: string) {
  return (new Date(`${day}T00:00:00Z`).getUTCDay() + (sunday() ? 0 : 6)) % 7;
}

// One touch target and canvas per month, not hundreds of tiny hit targets.
export function MonthTile(props: {
  id: string;
  label: string;
  caption: string;
  accessibilityLabel: string;
  points: HeatPoint[];
  max: number;
  onPress: () => void;
}) {
  const colors = palette();
  return (
    <Button
      testID={`extension-action-${props.id}`}
      disabled={!props.points.length}
      accessibilityLabel={props.accessibilityLabel}
      activeStyle={pressed("card")}
      onPress={() => {
        selectionHaptic();
        props.onPress();
      }}
      style={{ flex: 1, gap: 4, padding: 4, alignItems: "center", backgroundColor: "transparent" }}
    >
      <View style={{ flexDirection: "row", alignItems: "center", gap: 6 }}>
        <DesignText variant="subhead" tone={props.points.length ? "ink" : "muted"}>
          {props.label}
        </DesignText>
        <DesignText variant="caption" tone="muted">
          {props.caption}
        </DesignText>
      </View>
      <Canvas
        style={{ width: 76, height: 55 }}
        draw={(c) => {
          const points = props.points;
          if (!points.length) {
            return;
          }
          const first = `${points[0].day.slice(0, 7)}-01`;
          const offset = column(first);
          points.forEach((point) => {
            const cell = Number(point.day.slice(-2)) - 1 + offset;
            c.beginPath();
            c.roundRect((cell % 7) * 11, Math.floor(cell / 7) * 9, 9, 7, 2);
            c.fillStyle = point.value ? colors().accent : colors().line;
            c.globalAlpha = point.value
              ? 0.32 + 0.68 * Math.sqrt(Math.min(1, point.value / Math.max(1, props.max)))
              : 1;
            c.fill();
          });
          c.globalAlpha = 1;
        }}
      />
    </Button>
  );
}
