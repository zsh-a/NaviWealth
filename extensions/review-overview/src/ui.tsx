import { fontScale, locale, localeSettings, signal, View } from "nsh";
import { Button } from "nsh/base";
import { Grid, Line, Plot, Sankey } from "nsh/base/plot";
import type { JSX } from "nsh/types";
import {
  ActionRow,
  Action as DesignAction,
  DesignText,
  Metric,
  palette,
  Surface,
  Tabs,
} from "../../native-sdk/ui";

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
  };
}

export function Stack(props: { children?: JSX.Element; gap?: number; testID?: string }) {
  return (
    <View testID={props.testID} style={{ gap: props.gap ?? 12 }}>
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

export function Heading(props: { children?: JSX.Element }) {
  return <DesignText variant="headline">{props.children}</DesignText>;
}

export function Panel(props: { title?: string; children?: JSX.Element; plain?: boolean }) {
  const content = () => (
    <>
      {props.title && <Heading>{props.title}</Heading>}
      {props.children}
    </>
  );
  return props.plain ? (
    <View style={{ gap: 12, paddingTop: 12, borderTopWidth: 0.5, borderColor: colors().line }}>
      {content()}
    </View>
  ) : (
    <Surface kind="content" padding={18} gap={12} radius={24}>
      {content()}
    </Surface>
  );
}

export function Figure(props: {
  label?: string;
  value: string;
  caption?: string;
  large?: boolean;
}) {
  return (
    <Metric
      label={props.label}
      value={props.value}
      caption={props.caption}
      scale={props.large ? "lead" : "tile"}
    />
  );
}

export function Action(props: {
  label: string;
  onPress: () => void;
  id?: string;
  tonal?: boolean;
  disabled?: boolean;
}) {
  return (
    <DesignAction
      label={props.label}
      id={props.id}
      run={props.onPress}
      disabled={props.disabled}
      variant={props.tonal ? "tonal" : "ghost"}
    />
  );
}

export function Row(props: {
  title: string;
  subtitle?: string;
  value?: string;
  id?: string;
  onPress?: () => void;
}) {
  return props.onPress ? (
    <ActionRow
      label={props.title}
      subtitle={props.subtitle}
      value={props.value}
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
          <DesignText variant="body">{props.value}</DesignText>
        </View>
      )}
    </View>
  );
}

export function Rows(props: { items: { title: string; sub?: string; value: string }[] }) {
  return (
    <View>
      {props.items.map((item, index) => (
        <View style={{ borderTopWidth: index === 0 ? 0 : 0.5, borderColor: colors().line }}>
          <Row title={item.title} subtitle={item.sub} value={item.value} />
        </View>
      ))}
    </View>
  );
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
  return (
    <Stack gap={6}>
      <Label small muted>
        {props.total
          ? `第 ${props.offset + 1}–${props.offset + props.count} / 共 ${props.total} ${props.noun}`
          : `共 0 ${props.noun}`}
      </Label>
      {(props.offset > 0 || props.offset + props.count < props.total) && (
        <View style={{ flexDirection: "row", justifyContent: "space-between" }}>
          {props.offset > 0 && (
            <Action
              label="上一页"
              id={`${props.id ?? "page"}-prev`}
              onPress={() => props.onChange(Math.max(0, props.offset - props.limit))}
            />
          )}
          {props.offset + props.count < props.total && (
            <Action
              label="下一页"
              id={`${props.id ?? "page"}-next`}
              onPress={() => props.onChange(props.offset + props.limit)}
            />
          )}
        </View>
      )}
    </Stack>
  );
}

export type Point = { day: string; value: number | null };
export function Trend(props: {
  label: string;
  unit: string;
  points: Point[];
  reference?: { value: number; label: string };
  connectObserved?: boolean;
  inspect?: boolean;
}) {
  const rows = props.points.map((row, index) => ({ ...row, index }));
  const observed = rows.filter(
    (row): row is typeof row & { value: number } =>
      row.value !== null && Number.isFinite(row.value),
  );
  const hover = signal<number | null>(null);
  // A gap is not a zero observation. Only explicitly observed series may
  // join across missing days; rolling averages keep their real gaps.
  const runs: (typeof observed)[] = [];
  for (const item of observed) {
    const last = runs.at(-1);
    if (last && (props.connectObserved || last[last.length - 1].index + 1 === item.index)) {
      last.push(item);
    } else {
      runs.push([item]);
    }
  }
  const values = observed.map((row) => row.value);
  if (props.reference) {
    values.push(props.reference.value);
  }
  const minimum = Math.min(...values),
    maximum = Math.max(...values);
  const padding = Math.max(0.1, (maximum - minimum) * 0.08);
  return (
    <Stack gap={6}>
      <Label>{props.label}</Label>
      <Label small muted>
        {props.unit}
      </Label>
      <Plot
        testID="extension-sparkline"
        data={rows}
        x="index"
        xScale={{ type: "linear", domain: [0, Math.max(1, rows.length - 1)] }}
        yScale={{ type: "linear", domain: [minimum - padding, maximum + padding] }}
        interactive={props.inspect ?? false}
        onHoverChange={({ index }) => hover.set(index)}
        accessibilityLabel={props.label}
        style={{ height: 128, padding: 8 }}
      >
        <Grid ticks={3} style={{ stroke: colors().line, strokeWidth: 0.5 }} />
        {runs.map((run) => (
          <Line
            data={run}
            x="index"
            y="value"
            curve="linear"
            dot={true}
            dotStyle={{ width: 4, height: 4, backgroundColor: colors().accent }}
            style={{ stroke: colors().accent, strokeWidth: 2 }}
          />
        ))}
        {props.reference && (
          <Line
            data={[
              { index: 0, value: props.reference.value },
              { index: rows.length - 1, value: props.reference.value },
            ]}
            x="index"
            y="value"
            curve="linear"
            style={{ stroke: colors().muted, strokeWidth: 1 }}
          />
        )}
      </Plot>
      {props.reference && (
        <Label small muted>
          {props.reference.label} {props.reference.value} {props.unit}
        </Label>
      )}
      {() => {
        const index = hover();
        const point = index === null ? observed.at(-1) : rows[index];
        return point ? (
          <DesignText testID="trend-value" variant="subhead" tone="muted">
            {point.day} · {point.value === null ? "未记录" : `${point.value} ${props.unit}`}
          </DesignText>
        ) : null;
      }}
      <View style={{ flexDirection: "row", justifyContent: "space-between" }}>
        <Label small muted>
          {rows[0]?.day}
        </Label>
        <Label small muted>
          {rows.at(-1)?.day}
        </Label>
      </View>
    </Stack>
  );
}

export function Heatmap(props: {
  label: string;
  unit: string;
  points: Point[];
  max: number;
  marks?: string[];
  actionPrefix?: string;
  onDay: (day: string) => void;
}) {
  const sunday = !locale().toLowerCase().startsWith("zh") && localeSettings().firstDayOfWeek === 7;
  const offset = props.points.length
    ? (new Date(`${props.points[0].day}T00:00:00Z`).getUTCDay() + (sunday ? 0 : 6)) % 7
    : 0;
  const cells = [...Array<null>(offset).fill(null), ...props.points];
  while (cells.length % 7 !== 0) {
    cells.push(null);
  }
  return (
    <Stack gap={6} testID="extension-heatmap">
      <Label>
        {props.label} · {props.unit}
      </Label>
      <View style={{ flexDirection: "row", gap: 4 }}>
        {(sunday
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
      {Array.from({ length: cells.length / 7 }, (_, week) => (
        <View style={{ flexDirection: "row", gap: 4 }}>
          {cells.slice(week * 7, week * 7 + 7).map((point) =>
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
                    backgroundColor: colors().accent,
                    opacity:
                      point.value === null
                        ? 0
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
              <Label small>{item.label}</Label>
            </View>
            <Label small>{item.display}</Label>
          </View>
          <View style={{ height: 6, borderRadius: 3, backgroundColor: colors().line }}>
            <View
              style={{
                height: 6,
                borderRadius: 3,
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

export function Flow(props: {
  rows: { label: string; value: number }[];
  links: { source: number; target: number; value: number }[];
}) {
  return (
    <Plot
      testID="extension-sankey"
      data={props.rows}
      interactive={false}
      accessibilityLabel="本月资金流向"
      style={{ height: 215 }}
    >
      <Sankey
        links={props.links}
        nodeWidth={12}
        nodePadding={7}
        nodeCornerRadius={3}
        nodeLabel="label"
        nodeLabelStyle={{ color: colors().muted, fontSize: 11, maxWidth: 68 }}
        nodeStyle={{ fill: colors().accent }}
        linkStyle={{ fill: colors().soft }}
      />
    </Plot>
  );
}

export function Resource<T>(props: {
  data: () => T | undefined;
  error: () => string | null;
  loading: () => boolean;
  retry: () => void;
  children: (value: T) => JSX.Element;
}) {
  return (
    <View>
      {() => {
        const error = props.error();
        const value = props.data();
        if (error) {
          return (
            <Stack>
              <DesignText variant="body" tone="danger">
                {error}
              </DesignText>
              <Action label="重试" onPress={props.retry} />
            </Stack>
          );
        }
        if (value === undefined) {
          return <Label muted>正在加载…</Label>;
        }
        return props.children(value);
      }}
    </View>
  );
}
