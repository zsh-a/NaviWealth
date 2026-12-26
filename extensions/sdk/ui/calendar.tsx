import { DesignCalendar } from "naviwealth/native";
import { Canvas, computed, Text, View } from "nsh";
import { Button } from "nsh/base";
import { tr } from "../copy";
import { calendarMonth } from "../format";
import { calendarColumn, sundayFirst } from "../i18n";
import { useDay } from "../runtime";
import { selectionHaptic } from "./haptics";
import { Stack } from "./layout";
import { pressed } from "./motion";
import { DesignText, palette, type Tone, textStyle, toneColor } from "./primitives";

/** A bounded civil calendar. The caller owns its draft and decides when to
 * apply it: a period jumps immediately, a range waits for the filter action. */
export function Calendar(props: {
  mode: "range" | "week" | "month" | "day";
  value?: string;
  through?: string;
  earliest: string;
  latest?: string;
  onChange: (day: string) => void;
}) {
  return (
    <DesignCalendar
      mode={props.mode}
      value={props.value ?? ""}
      through={props.through ?? ""}
      earliest={props.earliest}
      latest={props.latest ?? ""}
      onChange={({ value }) => props.onChange(value)}
    />
  );
}

export type HeatPoint = {
  day: string;
  value: number | null;
  label?: string;
  caution?: boolean;
  tone?: Tone;
};
function Weekdays(props: { start: number }) {
  const days = () => [tr("日"), tr("一"), tr("二"), tr("三"), tr("四"), tr("五"), tr("六")];
  return (
    <View testID="calendar-weekdays" style={{ flexDirection: "row", gap: 4 }}>
      {Array.from({ length: 7 }, (_, i) => (
        <View style={{ flex: 1, minWidth: 0, alignItems: "center" }}>
          <DesignText fit variant="subhead" tone="muted">
            {days()[(props.start + i) % 7]}
          </DesignText>
        </View>
      ))}
    </View>
  );
}

export function Heatmap(props: {
  label: string;
  unit: string;
  points: HeatPoint[];
  max: number;
  goal?: number;
  marks?: { days: string[]; label: string };
  actionPrefix?: string;
  selected?: string;
  /** A trailing or upcoming week starts on its actual first day. */
  rolling?: boolean;
  onDay: (day: string) => void;
}) {
  const colors = palette();
  const { day: today } = useDay();
  const strip = () => props.rolling && props.points.length === 7;
  const cells = computed(() => {
    const offset = props.points.length && !strip() ? calendarColumn(props.points[0].day) : 0;
    const result = [...Array<null>(offset).fill(null), ...props.points];
    while (result.length % 7 !== 0) {
      result.push(null);
    }
    return result;
  });
  const start = () =>
    strip() ? new Date(`${props.points[0].day}T00:00:00Z`).getUTCDay() : sundayFirst() ? 0 : 1;
  const label = () => [props.label, props.unit].filter(Boolean).join(" · ");
  const dot = () => (
    <View style={{ backgroundColor: colors().accent, borderRadius: 3, width: 5, height: 5 }} />
  );
  function cell(point: HeatPoint) {
    const marked = () => props.marks?.days.includes(point.day);
    const active = () => point.value !== null || !!marked();
    const selected = () => props.selected === point.day;
    const first = point.day.endsWith("-01") && point.day !== props.points[0].day;
    const intensity = () => {
      if (point.value === null) {
        return 0;
      }
      if (props.goal != null && props.goal > 0) {
        return 0.15 + Math.min(0.4, (Math.abs(point.value - props.goal) / props.goal) * 0.8);
      }
      return Math.min(0.34, (Math.abs(point.value) / Math.max(props.max, Number.EPSILON)) * 0.34);
    };
    return (
      <Button
        testID={
          active() ? `extension-action-${props.actionPrefix ?? "day"}-${point.day}` : undefined
        }
        accessibilityLabel={`${point.day} ${point.label ?? (point.value === null ? tr("未记录") : `${point.value} ${props.unit}`)}`}
        accessibilityState={{ selected: selected() }}
        disabled={!active()}
        onPress={() => {
          if (!selected()) {
            selectionHaptic();
          }
          props.onDay(point.day);
        }}
        activeStyle={pressed("row")}
        style={{
          flex: 1,
          minWidth: 0,
          minHeight: 48,
          padding: 0,
          borderRadius: 10,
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
            borderRadius: 10,
            backgroundColor: point.tone
              ? toneColor(colors(), point.tone)
              : point.caution ||
                  (props.goal != null && point.value != null && point.value > props.goal)
                ? colors().caution
                : colors().accent,
            opacity: intensity(),
          }}
        />
        {first && (
          <DesignText fit variant="caption" tone={active() ? "ink" : "muted"}>
            {calendarMonth(point.day)}
          </DesignText>
        )}
        <Text
          style={{
            ...textStyle("subhead"),
            fontWeight: point.day === today() || selected() ? 600 : 400,
            fontVariant: ["tabular-nums"],
            color:
              point.day === today() ? colors().accentInk : active() ? colors().ink : colors().muted,
          }}
        >
          {Number(point.day.slice(-2))}
        </Text>
        {marked() && <View style={{ position: "absolute", bottom: 5 }}>{dot()}</View>}
        {selected() && (
          <View
            style={{
              pointerEvents: "none",
              position: "absolute",
              top: 0,
              right: 0,
              bottom: 0,
              left: 0,
              borderWidth: 1.5,
              borderRadius: 10,
              borderColor: colors().ink,
            }}
          />
        )}
      </Button>
    );
  }
  return () => (
    <Stack gap={5} testID="extension-heatmap">
      {(label() || !!props.marks?.days.length) && (
        <View
          style={{
            flexDirection: "row",
            gap: 10,
            justifyContent: "space-between",
            alignItems: "center",
            flexWrap: "wrap",
          }}
        >
          {!!label() && (
            <DesignText variant="subhead" tone="muted">
              {label()}
            </DesignText>
          )}
          {!!props.marks?.days.length && (
            <View style={{ flexDirection: "row", gap: 5, alignItems: "center" }}>
              {dot()}
              <DesignText variant="subhead" tone="muted">
                {props.marks?.label}
              </DesignText>
            </View>
          )}
        </View>
      )}
      <Weekdays start={start()} />
      {Array.from({ length: cells().length / 7 }, (_, week) => (
        <View style={{ flexDirection: "row", gap: 4 }}>
          {cells()
            .slice(week * 7, week * 7 + 7)
            .map((point) => (point ? cell(point) : <View style={{ flex: 1 }} />))}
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
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "center",
          flexWrap: "wrap",
          columnGap: 5,
          maxWidth: "100%",
        }}
      >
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
          const offset = calendarColumn(first);
          points.forEach((point) => {
            const cell = Number(point.day.slice(-2)) - 1 + offset;
            c.beginPath();
            c.roundRect((cell % 7) * 11, Math.floor(cell / 7) * 9, 9, 7, 2);
            c.fillStyle = point.value !== null ? colors().accent : colors().line;
            c.globalAlpha =
              point.value !== null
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
