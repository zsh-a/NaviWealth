import { InteractiveTrend } from "naviwealth-sdk/assets/trend";
import type { QueryResource } from "naviwealth-sdk/runtime";
import {
  Action,
  ActionGroup,
  ContextHeader,
  DesignText,
  FocusBand,
  Footnote,
  PageStack,
  palette,
  QueryContent,
  RowList,
  type RowListItem,
  SelectRow,
} from "naviwealth-sdk/ui";
import { type Accessor, computed, locale, localeSettings, View } from "nsh";
import { Button } from "nsh/base";
import type { JSX } from "nsh/types";
import { tr } from "./i18n";

export { ActionGroup, ContextHeader, Footnote, PageStack, SelectRow };
export type RowItem = RowListItem;
export const Rows = RowList;

// Review owns the composition and visualisation of its domain. Shared SDK
// primitives own the optical finish, text roles and interaction styling.
export const colors = palette();

export function Stack(props: { children?: JSX.Element; gap?: number; testID?: string }) {
  return (
    <View testID={props.testID} style={{ gap: props.gap ?? 10 }}>
      {props.children}
    </View>
  );
}

export function Label(props: { children?: JSX.Element; muted?: boolean; small?: boolean }) {
  return (
    <DesignText variant={props.small ? "subhead" : "body"} tone={props.muted ? "muted" : "body"}>
      {props.children}
    </DesignText>
  );
}

/** One continuous report, including the optional reading. */
export function Panel(props: {
  title?: string;
  trailing?: JSX.Element;
  children?: JSX.Element;
  first?: boolean;
  focus?: boolean;
}) {
  if (props.focus) {
    return (
      <FocusBand>
        {props.title && <ContextHeader title={props.title} trailing={props.trailing} />}
        {props.children}
      </FocusBand>
    );
  }
  return (
    <View
      style={{
        gap: 10,
        paddingTop: props.first ? 0 : 16,
        borderTopWidth: props.first ? 0 : 0.5,
        borderColor: colors().line,
      }}
    >
      {props.title && <ContextHeader title={props.title} trailing={props.trailing} />}
      {props.children}
    </View>
  );
}

export function MoreLink(props: { id: string; label: string; text: string; onPress: () => void }) {
  return (
    <Action
      id={props.id}
      accessibilityLabel={props.label}
      variant="quiet"
      label={props.text}
      run={props.onPress}
    />
  );
}

export type Point = { day: string; value: number | null };
export function Trend(props: {
  health?: boolean;
  label: string;
  unit: string;
  points: Point[];
  reference?: { value: number; label: string };
  connectObserved?: boolean;
  status?: string | null;
  selectionKey?: string;
}) {
  const points = computed(() =>
    props.points.map(({ day, value }) => ({
      day,
      value,
      amount: value === null ? null : `${value} ${props.unit}`,
    })),
  );
  return (
    <InteractiveTrend
      health={props.health}
      label={props.label}
      points={points()}
      status={props.status}
      selectionKey={props.selectionKey}
      reference={
        props.reference
          ? { ...props.reference, amount: `${props.reference.value} ${props.unit}` }
          : undefined
      }
      observations={props.health && props.connectObserved}
      connect_observed={props.connectObserved}
      readoutTestID="trend-value"
    />
  );
}

export function Heatmap(props: {
  label: string;
  unit: string;
  points: Point[];
  max: number;
  goal?: number;
  marks?: string[];
  actionPrefix?: string;
  selected?: string;
  onDay: (day: string) => void;
}) {
  const sunday = () =>
    !locale().toLowerCase().startsWith("zh") && localeSettings().firstDayOfWeek === 7;
  const cells = computed(() => {
    const offset = props.points.length
      ? (new Date(`${props.points[0].day}T00:00:00Z`).getUTCDay() + (sunday() ? 0 : 6)) % 7
      : 0;
    const result = [...Array<null>(offset).fill(null), ...props.points];
    while (result.length % 7 !== 0) {
      result.push(null);
    }
    return result;
  });
  return (
    <Stack gap={6} testID="extension-heatmap">
      <Label>
        {props.label} · {props.unit}
      </Label>
      <View style={{ flexDirection: "row", gap: 4 }}>
        {(sunday()
          ? [tr("日"), tr("一"), tr("二"), tr("三"), tr("四"), tr("五"), tr("六")]
          : [tr("一"), tr("二"), tr("三"), tr("四"), tr("五"), tr("六"), tr("日")]
        ).map((day) => (
          <View style={{ flex: 1, alignItems: "center" }}>
            <Label small muted>
              {day}
            </Label>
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
                  accessibilityLabel={`${point.day} ${point.value === null ? tr("未记录") : `${point.value} ${props.unit}`}`}
                  disabled={point.value === null && !props.marks?.includes(point.day)}
                  onPress={() => props.onDay(point.day)}
                  style={{
                    flex: 1,
                    minHeight: 44,
                    borderWidth: props.selected === point.day ? 2 : 0,
                    borderColor: colors().accentInk,
                    borderRadius: 6,
                    padding: 0,
                    backgroundColor: point.value === null ? colors().line : colors().accentSoft,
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
                      borderRadius: 6,
                      backgroundColor:
                        props.goal != null && point.value != null && point.value > props.goal
                          ? colors().caution
                          : colors().accent,
                      opacity:
                        point.value === null
                          ? 0
                          : props.goal != null && props.goal > 0
                            ? 0.15 +
                              Math.min(0.4, (Math.abs(point.value - props.goal) / props.goal) * 0.8)
                            : Math.min(0.55, (Math.abs(point.value) / props.max) * 0.55),
                    }}
                  />
                  <DesignText variant="subhead">{Number(point.day.slice(-2))}</DesignText>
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
          <Label small muted>
            {tr("颜色越深偏差越大")}
          </Label>
        </View>
      )}
    </Stack>
  );
}

/** Share the SDK's mounted resource boundary; the render function receives a
 * live accessor rather than rebuilding its chapter on every result. */
export function Resource<T>(props: {
  query: QueryResource<T>;
  children: (value: Accessor<T>) => JSX.Element;
}) {
  return <QueryContent query={props.query} render={props.children} />;
}
