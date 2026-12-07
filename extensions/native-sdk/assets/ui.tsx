import type { Accessor, JSX } from "nsh";
import { colorScheme, context, fontScale, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Area, Line, Plot, Sankey } from "nsh/base/plot";
import type { Palette } from "../palette";
import { formatNativeAmount } from "./money";

// The existing V5 Instrument roles. One glass surface per actual group, not
// per row. Each component here directly creates NSH views under its owner.
function dark() {
  return colorScheme() === "dark";
}
const fills = ["#8189C1", "#A9AEC8", "#829F96", "#C6B69F", "#9993A7", "#9FA5AC"];

type Action = (id: string, payload?: NaviExtension.Json) => void;
export const AssetActions = context<Action>(() => {
  throw new Error("Missing asset action owner");
});
export const AssetContributions = context<JSX.Element>(undefined);
export const AssetPalette = context<Accessor<Palette>>(() => {
  throw new Error("Missing asset palette owner");
});
export function Contributions() {
  return AssetContributions();
}

type Children = { children?: JSX.Element };
export function Stack(props: Children & { testID?: string }) {
  return (
    <View testID={props.testID} style={{ gap: 12 }}>
      {props.children}
    </View>
  );
}
export function Row(props: Children) {
  return (
    <View
      style={{ flexDirection: fontScale() > 1.2 ? "column" : "row", gap: 12, flexWrap: "wrap" }}
    >
      {props.children}
    </View>
  );
}
export function Section(props: Children & { title?: string }) {
  const p = AssetPalette();
  return (
    <View style={{ gap: 10, paddingVertical: 6 }}>
      <If when={props.title}>
        <Text style={{ fontSize: 18, fontWeight: 600, color: p().ink }}>{props.title}</Text>
      </If>
      {props.children}
    </View>
  );
}
export function Glass(props: Children) {
  const p = AssetPalette();
  return (
    <View
      style={{
        padding: 16,
        gap: 16,
        borderRadius: 22,
        borderWidth: 0.5,
        borderColor: p().glassRim,
        backgroundImage: `linear-gradient(to bottom, ${p().glassTop}, ${p().glassBottom} 46%)`,
        backdropFilter: "blur(40px) saturate(2)",
        boxShadow: "0 5px 15px -8px #2A2E6029",
      }}
    >
      {props.children}
    </View>
  );
}
export function Card(props: Children & { title: string }) {
  return (
    <Glass>
      <Section title={props.title}>{props.children}</Section>
    </Glass>
  );
}
export function Caption(props: { text?: string | null }) {
  const p = AssetPalette();
  return <Text style={{ fontSize: 14, lineHeight: 20, color: p().muted }}>{props.text}</Text>;
}
export function Figure(props: {
  label: string;
  value: string;
  scale: "display" | "lead" | "tile";
  caption?: string;
}) {
  const p = AssetPalette();
  return (
    <View
      style={{
        flexGrow: 1,
        flexBasis: props.scale === "tile" ? "40%" : "auto",
        gap: 5,
        minWidth: 0,
      }}
    >
      <Caption text={props.label} />
      <Text
        style={{
          fontSize: props.scale === "display" ? 36 : props.scale === "lead" ? 30 : 22,
          color: p().ink,
          fontWeight: 400,
          fontVariant: ["tabular-nums"],
          letterSpacing: -0.4,
        }}
      >
        {props.value}
      </Text>
      <If when={props.caption}>
        <Caption text={props.caption} />
      </If>
    </View>
  );
}
export function Metric(props: { value: string; caption?: string }) {
  const p = AssetPalette();
  return (
    <View style={{ gap: 5 }}>
      <Text style={{ fontSize: 28, fontVariant: ["tabular-nums"], color: p().ink }}>
        {props.value}
      </Text>
      <If when={props.caption}>
        <Caption text={props.caption} />
      </If>
    </View>
  );
}
type ActionProps = { label: string; action: string; payload?: NaviExtension.Json; icon?: string };
export function ActionButton(props: ActionProps & { variant?: "primary" | "tonal" | "ghost" }) {
  const p = AssetPalette();
  const action = AssetActions();
  const primary = () => props.variant === "primary";
  return (
    <Button
      testID={`extension-action-${props.action}`}
      accessibilityLabel={props.label}
      onPress={() => action(props.action, props.payload)}
      style={{
        minHeight: 44,
        alignItems: "center",
        justifyContent: "center",
        paddingHorizontal: 14,
        borderRadius: 14,
        backgroundColor: primary()
          ? p().action
          : props.variant === "ghost"
            ? "transparent"
            : p().accentSoft,
      }}
      activeStyle={{ opacity: 0.72 }}
    >
      <Text
        style={{ fontSize: 15, fontWeight: 500, color: primary() ? p().onAction : p().accentInk }}
      >
        {props.label}
      </Text>
    </Button>
  );
}
export function ActionRow(
  props: ActionProps & { subtitle?: string; time?: string; value?: string; key?: string },
) {
  const p = AssetPalette();
  const action = AssetActions();
  const large = () => fontScale() > 1.3;
  return (
    <Button
      testID={`extension-action-${props.action}`}
      accessibilityLabel={props.label}
      onPress={() => action(props.action, props.payload)}
      activeStyle={{ opacity: 0.65 }}
      style={{
        minHeight: 48,
        flexDirection: large() ? "column" : "row",
        alignItems: large() ? "stretch" : "center",
        gap: 12,
        paddingVertical: 9,
        borderBottomWidth: 0.5,
        borderColor: p().lineStrong,
      }}
    >
      <View style={{ flex: large() ? 0 : 1, gap: 4, minWidth: 0 }}>
        <Text style={{ fontSize: 15, fontWeight: 500, color: p().ink }}>{props.label}</Text>
        <If when={props.subtitle}>
          <Caption text={props.subtitle} />
        </If>
        <If when={props.time}>
          <Caption text={props.time} />
        </If>
      </View>
      <If when={props.value}>
        <Text
          style={{
            color: p().ink,
            fontSize: 15,
            fontVariant: ["tabular-nums"],
            flexShrink: 0,
            maxWidth: large() ? "100%" : "48%",
            textAlign: large() ? "left" : "right",
          }}
        >
          {props.value}
        </Text>
      </If>
      <View
        style={{
          alignSelf: large() ? "flex-end" : "auto",
          width: 7,
          height: 7,
          borderRightWidth: 1.5,
          borderTopWidth: 1.5,
          borderColor: p().muted,
          transform: [{ rotate: "45deg" }],
        }}
      />
    </Button>
  );
}
export function Facts(props: { items: { title: string; sub?: string; value: string }[] }) {
  const p = AssetPalette();
  return (
    <View style={{ gap: 8 }}>
      {props.items.map((item) => (
        <View
          style={{
            flexDirection: fontScale() > 1.3 ? "column" : "row",
            alignItems: "baseline",
            justifyContent: "space-between",
            gap: 10,
          }}
        >
          <View style={{ flex: 1, gap: 3 }}>
            <Caption text={item.title} />
            <If when={item.sub}>
              <Caption text={item.sub} />
            </If>
          </View>
          <Text
            style={{ color: p().ink, fontSize: 15, fontVariant: ["tabular-nums"], flexShrink: 1 }}
          >
            {item.value}
          </Text>
        </View>
      ))}
    </View>
  );
}
export function Segments(props: {
  label?: string;
  options: {
    label: string;
    selected: boolean;
    action: string;
    detail?: string;
    payload?: NaviExtension.Json;
  }[];
}) {
  const p = AssetPalette();
  const action = AssetActions();
  return (
    <View style={{ gap: 5 }}>
      <If when={props.label}>
        <Caption text={props.label} />
      </If>
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
        {props.options.map((item) => (
          <Button
            accessibilityLabel={props.label ? `${props.label}: ${item.label}` : item.label}
            testID={`extension-action-${item.action}`}
            selected={item.selected}
            onPress={() => action(item.action, item.payload)}
            style={{
              minHeight: 44,
              flexGrow: 1,
              justifyContent: "center",
              alignItems: "center",
              gap: 3,
              paddingHorizontal: 10,
              borderRadius: 14,
              borderWidth: 0.5,
              borderColor: p().lineStrong,
              backgroundColor: item.selected ? p().accentSoft : "transparent",
            }}
          >
            <Text
              style={{
                color: item.selected ? p().accentInk : p().muted,
                fontSize: 14,
                fontWeight: item.selected ? 600 : 400,
              }}
            >
              {item.label}
            </Text>
            <If when={item.detail}>
              <Caption text={item.detail} />
            </If>
          </Button>
        ))}
      </View>
    </View>
  );
}
export function Choice(props: {
  controlKey: string;
  label: string;
  value: string;
  options: readonly { value: string; label: string }[];
}) {
  const p = AssetPalette();
  const action = AssetActions();
  return (
    <View testID={`extension-control-${props.controlKey}`} style={{ gap: 6 }}>
      <Caption text={props.label} />
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
        {props.options.map((item) => (
          <Button
            testID={`extension-control-${props.controlKey}-${item.value}`}
            accessibilityLabel={`${props.label}: ${item.label}`}
            selected={item.value === props.value}
            disabled={item.value === props.value}
            onPress={() => action(props.controlKey, item.value)}
            style={{
              minHeight: 44,
              paddingHorizontal: 12,
              justifyContent: "center",
              borderWidth: 0.5,
              borderColor: p().lineStrong,
              borderRadius: 12,
              backgroundColor: item.value === props.value ? p().accentSoft : "transparent",
            }}
          >
            <Text
              style={{
                fontSize: 14,
                color: item.value === props.value ? p().accentInk : p().muted,
              }}
            >
              {item.label}
            </Text>
          </Button>
        ))}
      </View>
    </View>
  );
}
export function Page(props: Children & { title: string; toolbar?: ActionProps[] }) {
  return (
    <View style={{ gap: 12 }}>
      <If when={props.toolbar}>
        <View
          style={{ flexDirection: "row", flexWrap: "wrap", justifyContent: "flex-end", gap: 8 }}
        >
          {props.toolbar?.map((action) => (
            <ActionButton {...action} variant="ghost" />
          ))}
        </View>
      </If>
      {props.children}
    </View>
  );
}
type BarItem = { label: string; value: number; max: number; display: string };
export function Ribbon(props: { items: BarItem[] }) {
  const p = AssetPalette();
  return (
    <View style={{ gap: 9 }}>
      <View
        style={{ flexDirection: "row", height: 12, borderRadius: 6, overflow: "hidden", gap: 2 }}
      >
        {props.items.map((item, i) => (
          <View
            style={{
              flexGrow: Math.max(0, item.value),
              flexBasis: 0,
              backgroundColor: fills[i % fills.length],
            }}
          />
        ))}
      </View>
      {props.items.map((item, i) => (
        <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
          <View
            style={{
              width: 8,
              height: 8,
              borderRadius: 4,
              backgroundColor: fills[i % fills.length],
            }}
          />
          <Text style={{ flex: 1, fontSize: 14, color: p().muted }}>{item.label}</Text>
          <Text style={{ color: p().ink, fontSize: 14, fontVariant: ["tabular-nums"] }}>
            {item.display}
          </Text>
        </View>
      ))}
    </View>
  );
}
export function Bars(props: { items: BarItem[] }) {
  const p = AssetPalette();
  return (
    <View style={{ gap: 12 }}>
      {props.items.map((item, i) => (
        <View style={{ gap: 5 }}>
          <View style={{ flexDirection: "row", justifyContent: "space-between", gap: 8 }}>
            <Caption text={item.label} />
            <Caption text={item.display} />
          </View>
          <View
            style={{
              height: 6,
              borderRadius: 3,
              backgroundColor: p().lineStrong,
              overflow: "hidden",
            }}
          >
            <View
              style={{
                height: 6,
                width: `${Math.min(100, Math.max(0, (item.value / item.max) * 100))}%`,
                backgroundColor: fills[i % fills.length],
              }}
            />
          </View>
        </View>
      ))}
    </View>
  );
}
type ChartPoint = { day: string; value: number | null };
type Observation = { day: string; value: number; x: number };
export function Sparkline(props: {
  label: string;
  unit: string;
  points: ChartPoint[];
  compact?: boolean;
  inspect?: boolean;
  sparse?: boolean;
  connect_observed?: boolean;
}) {
  const p = AssetPalette();
  const hovered = signal<number | null>(null);
  const rows = () =>
    props.points.flatMap((point, index) =>
      point.value === null
        ? []
        : [
            {
              ...point,
              value: point.value,
              x: props.sparse ? Date.parse(point.day) / 86400000 : index,
            },
          ],
    );
  const segments = () => {
    const result: Observation[][] = [];
    let run: Observation[] = [];
    props.points.forEach((point, index) => {
      if (point.value === null) {
        if (!props.connect_observed && run.length) {
          result.push(run);
          run = [];
        }
      } else {
        run.push({
          day: point.day,
          value: point.value,
          x: props.sparse ? Date.parse(point.day) / 86400000 : index,
        });
      }
    });
    if (run.length) {
      result.push(run);
    }
    return result;
  };
  const stroke = () => (dark() ? "#BFC4D9" : "#6D728F");
  return (
    <View testID="extension-sparkline" style={{ gap: 6 }}>
      <Text style={{ fontSize: 13, color: p().muted }}>{props.label}</Text>
      <Plot<Observation>
        accessibilityLabel={props.label}
        data={rows()}
        x="x"
        y="value"
        xScale={{ type: "linear" }}
        interactive={props.inspect === true}
        onHoverChange={(event) => hovered.set(event.index)}
        style={{ height: props.compact ? 88 : 140 }}
        crossLineStyle={{ backgroundColor: p().lineStrong, width: 1 }}
      >
        {segments().map((part) => (
          <Area<Observation>
            data={part}
            x="x"
            y1="value"
            curve="linear"
            backgroundStyle={{
              backgroundImage: dark()
                ? "linear-gradient(to bottom,#BFC4D940,#BFC4D900)"
                : "linear-gradient(to bottom,#6D728F32,#6D728F00)",
            }}
          />
        ))}
        {segments().map((part) => (
          <Line<Observation>
            data={part}
            x="x"
            y="value"
            curve="linear"
            dot={part.length === 1}
            style={{ stroke: stroke(), strokeWidth: 1.5 }}
          />
        ))}
      </Plot>
      <View style={{ flexDirection: "row", justifyContent: "space-between", gap: 5 }}>
        <Caption text={props.points[0]?.day.slice(5) ?? ""} />
        {() => {
          const index = hovered();
          const row = index === null ? undefined : rows()[index];
          return row ? (
            <Text
              style={{ color: p().ink, fontVariant: ["tabular-nums"] }}
            >{`${row.day}: ${props.unit} ${row.value}`}</Text>
          ) : null;
        }}
        <Caption text={props.points.at(-1)?.day.slice(5) ?? ""} />
      </View>
    </View>
  );
}
export function FlowChart(props: {
  label: string;
  unit: string;
  currency?: string;
  columns: NaviExtension.FlowNode[][];
  links: NaviExtension.FlowLink[];
}) {
  const nodes = () => props.columns.flat();
  const links = () =>
    props.links.map((link) => ({
      source: nodes().findIndex((node) => node.key === link.from),
      target: nodes().findIndex((node) => node.key === link.to),
      value: link.value,
    }));
  return (
    <View testID="extension-sankey" style={{ gap: 8 }}>
      <Caption text={props.label} />
      <Plot<NaviExtension.FlowNode>
        data={nodes()}
        style={{ height: 180 }}
        accessibilityLabel={props.label}
        interactive={false}
      >
        <Sankey
          links={links()}
          nodeWidth={12}
          nodeCornerRadius={3}
          nodePadding={6}
          nodeStyle={{ fill: "#8189C1" }}
          linkStyle={{ fill: "#8189C140" }}
        />
      </Plot>
      <Facts
        items={nodes().map((node) => ({
          title: node.label,
          value:
            props.currency === undefined
              ? `${node.value} ${props.unit}`
              : formatNativeAmount(Math.round(node.value).toString(), props.currency),
        }))}
      />
    </View>
  );
}
