import { InteractiveTrend } from "naviwealth-sdk/assets/ui";
import type { QueryResource } from "naviwealth-sdk/runtime";
import {
  ActionRow,
  Action as DesignAction,
  DesignText,
  Hairline,
  Metric,
  palette,
  QueryContent,
  Surface,
  Tabs,
  type Tone,
} from "naviwealth-sdk/ui";
import { type Accessor, computed, fontScale, locale, localeSettings, signal, View } from "nsh";
import { Button } from "nsh/base";
import type { JSX } from "nsh/types";

// Review owns the composition and visualisation of its domain. Shared SDK
// primitives own the optical finish, text roles and interaction styling.
const designPalette = palette();
export function colors() {
  const p = designPalette();
  return {
    muted: p.muted,
    accent: p.accent,
    soft: p.accentSoft,
    line: p.line,
    track: p.track,
  };
}

export function Stack(props: { children?: JSX.Element; gap?: number; testID?: string }) {
  return (
    <View testID={props.testID} style={{ gap: props.gap ?? 10 }}>
      {props.children}
    </View>
  );
}

/** Page-level vertical rhythm: generous separation between distinct chapters. */
export function PageStack(props: { children?: JSX.Element; testID?: string }) {
  return (
    <View testID={props.testID} style={{ gap: 20 }}>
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

/** Quiet supporting copy: methodology notes, footnotes and secondary metadata. */
export function Footnote(props: { children?: JSX.Element; testID?: string }) {
  return (
    <DesignText variant="caption" tone="muted" testID={props.testID}>
      {props.children}
    </DesignText>
  );
}

export function Heading(props: { children?: JSX.Element }) {
  return <DesignText variant="headline">{props.children}</DesignText>;
}

/** Context header for pushed detail routes without a period switcher. */
export function ContextHeader(props: {
  title: string;
  meta?: string;
  note?: string;
  trailing?: JSX.Element;
}) {
  return (
    <View style={{ gap: 4 }}>
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 8,
        }}
      >
        <View style={{ flex: 1, minWidth: 0 }}>
          <DesignText variant="title">{props.title}</DesignText>
        </View>
        {props.trailing}
      </View>
      {props.meta && <Footnote>{props.meta}</Footnote>}
      {props.note && <Footnote>{props.note}</Footnote>}
    </View>
  );
}

/** Reading chapters are continuous sections, rather than repeated cards.
 * Only a self-contained result (such as a generated reading) needs a surface. */
export function Panel(props: {
  title?: string;
  trailing?: JSX.Element;
  children?: JSX.Element;
  glass?: boolean;
  first?: boolean;
}) {
  const content = () => (
    <>
      {props.title &&
        (props.trailing ? (
          <View
            style={{
              flexDirection: "row",
              flexWrap: "wrap",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 8,
            }}
          >
            <Heading>{props.title}</Heading>
            {props.trailing}
          </View>
        ) : (
          <Heading>{props.title}</Heading>
        ))}
      {props.children}
    </>
  );
  return props.glass ? (
    <Surface kind="content" padding={16} gap={10} radius={18}>
      {content()}
    </Surface>
  ) : (
    <View
      style={{
        gap: 10,
        paddingTop: props.first ? 0 : 16,
        borderTopWidth: props.first ? 0 : 0.5,
        borderColor: colors().line,
      }}
    >
      {content()}
    </View>
  );
}

export function Figure(props: {
  label?: string;
  value: string;
  caption?: string;
  large?: boolean;
  scale?: "lead" | "tile";
  tone?: Tone;
}) {
  return (
    <Metric
      label={props.label}
      value={props.value}
      caption={props.caption}
      scale={props.scale ?? (props.large === false ? "tile" : "lead")}
      tone={props.tone}
    />
  );
}

export function Action(props: {
  label: string;
  onPress: () => void;
  id?: string;
  tonal?: boolean;
  quiet?: boolean;
  size?: "regular" | "compact";
  disabled?: boolean;
}) {
  return (
    <DesignAction
      label={props.label}
      id={props.id}
      run={props.onPress}
      disabled={props.disabled}
      size={props.size}
      variant={props.tonal ? "tonal" : props.quiet ? "quiet" : "ghost"}
    />
  );
}

export function Row(props: {
  title: string;
  subtitle?: string;
  value?: string;
  valueTone?: Tone;
  accessibilityLabel?: string;
  id?: string;
  onPress?: () => void;
}) {
  return props.onPress ? (
    <ActionRow
      label={props.title}
      subtitle={props.subtitle}
      value={props.value}
      valueTone={props.valueTone}
      accessibilityLabel={props.accessibilityLabel}
      id={props.id}
      run={props.onPress}
    />
  ) : (
    <View
      accessibilityLabel={[props.title, props.value].filter(Boolean).join(", ")}
      style={{
        flexDirection: "row",
        minHeight: 38,
        paddingVertical: 8,
        gap: 10,
        alignItems: "center",
      }}
    >
      <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
        <DesignText variant="body">{props.title}</DesignText>
        {props.subtitle && (
          <DesignText variant="subhead" tone="muted">
            {props.subtitle}
          </DesignText>
        )}
      </View>
      {props.value && (
        <View
          style={{
            maxWidth: fontScale() > 1.2 ? "100%" : "46%",
            alignItems: "flex-end",
            flexShrink: 0,
          }}
        >
          <DesignText variant="body" tone={props.valueTone}>
            {props.value}
          </DesignText>
        </View>
      )}
    </View>
  );
}

export type RowItem = {
  title: string;
  sub?: string;
  value?: string;
  valueTone?: Tone;
  accessibilityLabel?: string;
  id?: string;
  onPress?: () => void;
};

export function Rows(props: { items: RowItem[]; topHairline?: boolean }) {
  return (
    <View style={{ gap: 0 }}>
      {props.items.map((item, index) => (
        <View
          style={{
            borderTopWidth: index === 0 && !props.topHairline ? 0 : 0.5,
            borderColor: colors().line,
          }}
        >
          <Row
            title={item.title}
            subtitle={item.sub}
            value={item.value}
            valueTone={item.valueTone}
            accessibilityLabel={item.accessibilityLabel}
            id={item.id}
            onPress={item.onPress}
          />
        </View>
      ))}
    </View>
  );
}

/** Related drill-down actions at the foot of a chapter, separated by one hairline. */
export function ActionGroup(props: { items: RowItem[] }) {
  return props.items.length ? <Rows items={props.items} topHairline /> : null;
}

/** In-page selection row without a drill-down chevron. */
export function SelectRow(props: {
  title: string;
  subtitle?: string;
  value?: string;
  selected: boolean;
  id?: string;
  onPress: () => void;
}) {
  const p = palette();
  return (
    <Button
      testID={props.id ? `extension-action-${props.id}` : undefined}
      accessibilityLabel={`${props.selected ? "已选 · " : ""}${props.title}`}
      accessibilityState={{ selected: props.selected }}
      onPress={props.onPress}
      activeStyle={{ opacity: 0.68 }}
      style={{
        minHeight: 48,
        flexDirection: "row",
        alignItems: "center",
        gap: 10,
        paddingVertical: 8,
        backgroundColor: "transparent",
      }}
    >
      <View
        style={{
          width: 6,
          height: 6,
          borderRadius: 3,
          backgroundColor: props.selected ? p().accent : "transparent",
        }}
      />
      <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
        <DesignText
          variant={props.selected ? "callout" : "body"}
          tone={props.selected ? "accent" : "ink"}
        >
          {props.title}
        </DesignText>
        {props.subtitle && (
          <DesignText variant="caption" tone="muted">
            {props.subtitle}
          </DesignText>
        )}
      </View>
      {props.value && (
        <DesignText variant="callout" tone={props.selected ? "accent" : "ink"}>
          {props.value}
        </DesignText>
      )}
    </Button>
  );
}

export function SectionDivider() {
  return <Hairline />;
}

export function Segments<T extends string>(props: {
  label: string;
  options: { value: T; label: string; detail?: string; accessibilityLabel?: string }[];
  selected: T;
  onChange: (value: T) => void;
  alignment?: "start" | "center";
}) {
  return (
    <Tabs
      label={props.label}
      alignment={props.alignment}
      options={props.options.map((option) => ({
        ...option,
        id: `${props.label === "期间" ? "period-" : ""}${option.value}`,
        accessibilityLabel: option.accessibilityLabel ?? `${props.label}: ${option.label}`,
      }))}
      selected={props.selected}
      onChange={(value) => {
        const option = props.options.find((option) => option.value === value);
        if (option) {
          props.onChange(option.value);
        }
      }}
    />
  );
}

export function Pager(props: {
  offset: number;
  limit: number;
  total: number;
  count: number;
  noun: string;
  onChange: (offset: number) => void;
  id?: string;
}) {
  const hasPrev = () => props.offset > 0;
  const hasNext = () => props.offset + props.count < props.total;
  const summary = () =>
    props.total
      ? `第 ${props.offset + 1}–${props.offset + props.count} / 共 ${props.total} ${props.noun}`
      : `共 0 ${props.noun}`;
  return (
    <View
      style={{
        flexDirection: "row",
        flexWrap: "wrap",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        paddingTop: 4,
      }}
    >
      <DesignText variant="caption" tone="muted">
        {summary()}
      </DesignText>
      {(hasPrev() || hasNext()) && (
        <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
          {hasPrev() && (
            <Action
              label="上一页"
              size="compact"
              id={`${props.id ?? "page"}-prev`}
              onPress={() => props.onChange(Math.max(0, props.offset - props.limit))}
            />
          )}
          {hasNext() && (
            <Action
              label="下一页"
              size="compact"
              id={`${props.id ?? "page"}-next`}
              onPress={() => props.onChange(props.offset + props.limit)}
            />
          )}
        </View>
      )}
    </View>
  );
}

export type Point = { day: string; value: number | null };
export function Trend(props: {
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
      label={props.label}
      points={points()}
      status={props.status}
      selectionKey={props.selectionKey}
      reference={
        props.reference
          ? { ...props.reference, amount: `${props.reference.value} ${props.unit}` }
          : undefined
      }
      connect_observed={props.connectObserved}
      readoutTestID="trend-value"
    />
  );
}

/** The zero line represents the actual calorie goal when one exists. Missing
 * observations are tracks, never zero intake. Tap to inspect; the selected date
 * has its own explicit records action. */
export function IntakeWeek(props: {
  points: Point[];
  marks: string[];
  goal: number | null;
  average: number | null;
  onDay: (day: string) => void;
}) {
  const p = palette();
  const day = signal<string | null>(null);
  const selected = () => props.points.find((point) => point.day === day());
  const value = () => (selected() ? (selected()?.value ?? null) : props.average);
  const deviation = (amount: number) => (props.goal === null ? amount : amount - props.goal);
  const maximum = () =>
    Math.max(
      1,
      ...props.points.flatMap((point) =>
        point.value === null ? [] : [Math.abs(deviation(point.value))],
      ),
    );
  const baseline = () => (props.goal === null ? 80 : 40);
  const offset = (amount: number) =>
    (Math.abs(deviation(amount)) / maximum()) * (props.goal === null ? 80 : 39);
  return (
    <Stack gap={6}>
      <View
        style={{
          flexDirection: "row",
          alignItems: "baseline",
          justifyContent: "space-between",
          flexWrap: "wrap",
          gap: 4,
        }}
      >
        <Label small>
          {selected() ? selected()?.day : "本期日均"} ·{" "}
          {value() === null ? "—" : `${Math.round(value() ?? 0)} kcal`}
        </Label>
        {value() !== null && props.goal !== null && (
          <DesignText variant="subhead" tone={deviation(value() ?? 0) > 0 ? "caution" : "muted"}>
            {deviation(value() ?? 0) > 0 ? "高于" : deviation(value() ?? 0) < 0 ? "低于" : "达到"}
            目标 {Math.round(Math.abs(deviation(value() ?? 0)))} kcal
          </DesignText>
        )}
      </View>
      <View testID="review-intake-week" style={{ flexDirection: "row", position: "relative" }}>
        <View
          style={{
            position: "absolute",
            left: 0,
            right: 0,
            top: baseline(),
            height: 1,
            backgroundColor: p().line,
          }}
        />
        {props.points.map((point) => (
          <Button
            testID={
              point.value !== null || props.marks.includes(point.day)
                ? `extension-action-day-${point.day}`
                : undefined
            }
            accessibilityLabel={`${point.day} · ${point.value === null ? "未记录摄入" : `${point.value} kcal`}${props.marks.includes(point.day) ? " · 有体重记录" : ""}`}
            accessibilityState={{ selected: day() === point.day }}
            disabled={point.value === null && !props.marks.includes(point.day)}
            onPress={() => day.set(day() === point.day ? null : point.day)}
            style={{
              flex: 1,
              minWidth: 0,
              height: 105,
              alignItems: "center",
              justifyContent: "flex-end",
              gap: 2,
              borderRadius: 6,
              backgroundColor: day() === point.day ? p().accentSoft : "transparent",
            }}
          >
            {point.value !== null && (
              <View
                style={{
                  position: "absolute",
                  top:
                    deviation(point.value) >= 0
                      ? baseline() - Math.max(2, offset(point.value))
                      : baseline(),
                  height: Math.max(2, offset(point.value)),
                  left: "26%",
                  right: "26%",
                  borderRadius: 3,
                  backgroundColor:
                    props.goal !== null && deviation(point.value) > 0 ? p().caution : p().accent,
                }}
              />
            )}
            <DesignText variant="caption" tone={day() === point.day ? "accent" : "muted"}>
              {Number(point.day.slice(-2))}
            </DesignText>
            <View
              style={{
                height: 4,
                width: 4,
                borderRadius: 2,
                backgroundColor: props.marks.includes(point.day) ? p().accent : "transparent",
              }}
            />
          </Button>
        ))}
      </View>
      <Label small muted>
        {props.goal === null
          ? "尚未设定热量目标 · 显示实际摄入"
          : `目标 ${props.goal} kcal · 上方超出，下方低于`}
      </Label>
      {selected() && (
        <Row
          title="查看当天记录"
          id="open-intake-day"
          subtitle={selected()?.day}
          onPress={() => {
            const d = selected()?.day;
            if (d) {
              props.onDay(d);
            }
          }}
        />
      )}
    </Stack>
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
  onDay: (day: string) => void;
}) {
  const p = palette();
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
          ? ["日", "一", "二", "三", "四", "五", "六"]
          : ["一", "二", "三", "四", "五", "六", "日"]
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
                  accessibilityLabel={`${point.day} ${point.value === null ? "未记录" : `${point.value} ${props.unit}`}`}
                  disabled={point.value === null && !props.marks?.includes(point.day)}
                  onPress={() => props.onDay(point.day)}
                  style={{
                    flex: 1,
                    minHeight: 42,
                    borderRadius: 6,
                    padding: 0,
                    backgroundColor: point.value === null ? colors().line : colors().soft,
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
                          ? p().caution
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
            低于或达到目标
          </DesignText>
          <DesignText tone="caution" variant="caption">
            高于目标
          </DesignText>
          <Label small muted>
            颜色越深偏差越大
          </Label>
        </View>
      )}
    </Stack>
  );
}

export function Bars(props: {
  items: { label: string; value: number; max: number; display: string }[];
}) {
  return (
    <Stack gap={8}>
      {props.items.map((item) => (
        <Stack gap={4}>
          <View style={{ flexDirection: "row", justifyContent: "space-between", gap: 8 }}>
            <View style={{ flex: 1 }}>
              <Footnote>{item.label}</Footnote>
            </View>
            <Footnote>{item.display}</Footnote>
          </View>
          <View style={{ height: 4, borderRadius: 2, backgroundColor: colors().track }}>
            <View
              style={{
                height: 4,
                borderRadius: 2,
                width: `${Math.min(100, (Math.abs(item.value) / item.max) * 100)}%`,
                backgroundColor: colors().accent,
              }}
            />
          </View>
        </Stack>
      ))}
    </Stack>
  );
}

/** Share the SDK's mounted resource boundary; the render function receives a
 * live accessor rather than rebuilding its chapter on every result. */
export function Resource<T>(
  props: QueryResource<T> & {
    children: (value: Accessor<T>) => JSX.Element;
  },
) {
  return <QueryContent query={props} render={props.children} />;
}
