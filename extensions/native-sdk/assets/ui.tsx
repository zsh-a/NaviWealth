import type { JSX } from "nsh";
import { context, fontScale, signal, View } from "nsh";
import { Button } from "nsh/base";
import { Area, Line, Plot, Sankey } from "nsh/base/plot";
import {
  Action,
  DesignIcon,
  Metric as DesignMetric,
  ActionRow as DesignRow,
  DesignText,
  IconAction,
  type IconName,
  palette,
  Row,
  Screen,
  Section,
  Surface,
  Tabs,
} from "../ui";
import { formatNativeAmount, minorParts } from "./money";

// This layer transfers the asset route's action context into ordinary SDK
// controls. The design system owns all visuals; only charts and financial
// formatting belong to the asset family.
type AssetAction = (id: string, payload?: NaviExtension.Json) => void;
export const AssetActions = context<AssetAction>(() => {
  throw new Error("Missing asset action owner");
});
export const AssetContributions = context<JSX.Element>(undefined);
export function Contributions() {
  return AssetContributions();
}

type Children = { children?: JSX.Element };
export function Stack(props: Children & { testID?: string; gap?: number }) {
  return (
    <View testID={props.testID} style={{ gap: props.gap ?? 12 }}>
      {props.children}
    </View>
  );
}
export { Row, Section };
export function Glass(props: Children & { padding?: number; gap?: number; radius?: number }) {
  return (
    <Surface padding={props.padding ?? 18} gap={props.gap ?? 12} radius={props.radius}>
      {props.children}
    </Surface>
  );
}
export function Card(props: Children & { title: string }) {
  return (
    <Glass>
      <DesignText variant="headline">{props.title}</DesignText>
      {props.children}
    </Glass>
  );
}
export function Caption(props: { text?: string | null }) {
  return (
    <DesignText variant="subhead" tone="muted">
      {props.text}
    </DesignText>
  );
}

/** Use explicit currency symbols in large figures, while retaining exact
 * integer-minor-unit strings and the full currency code for accessibility. */
export function MoneyMetric(props: {
  minor: string | null;
  currency: string;
  label?: string;
  caption?: string;
  scale?: "display" | "lead" | "tile" | "compact";
  testID?: string;
  signed?: boolean;
}) {
  return () => {
    const { minor, currency, label, caption, scale, testID, signed } = props;
    if (minor === null) {
      return (
        <DesignMetric value="—" label={label} caption={caption} scale={scale} testID={testID} />
      );
    }
    const { sign, decimal } = minorParts(minor);
    const [whole, fraction] = decimal.split(".");
    const symbol =
      currency === "CNY"
        ? "¥"
        : currency === "USD"
          ? "US$"
          : currency === "HKD"
            ? "HK$"
            : `${currency} `;
    return (
      <DesignMetric
        value={`${signed && BigInt(minor) > 0n ? "+" : sign}${symbol}${whole}`}
        fraction={`.${fraction}`}
        label={label}
        caption={caption}
        scale={scale}
        testID={testID}
        accessibilityLabel={
          signed && BigInt(minor) > 0n
            ? `${currency} +${decimal}`
            : formatNativeAmount(minor, currency)
        }
      />
    );
  };
}
export function Metric(props: { value: string; caption?: string }) {
  return <DesignMetric value={props.value} caption={props.caption} scale="lead" />;
}

type ActionProps = { label: string; action: string; payload?: NaviExtension.Json; icon?: IconName };
export function ActionButton(
  props: ActionProps & { variant?: "primary" | "tonal" | "ghost" | "glass" },
) {
  const action = AssetActions();
  return (
    <Action
      id={props.action}
      label={props.label}
      variant={props.variant ?? "tonal"}
      leading={
        props.icon ? (
          <DesignIcon
            icon={props.icon}
            size={17}
            tone={props.variant === "primary" ? "onAction" : "ink"}
          />
        ) : undefined
      }
      run={() => action(props.action, props.payload)}
    />
  );
}
export function ActionRow(
  props: ActionProps & { subtitle?: string; time?: string; value?: string; key?: string },
) {
  const action = AssetActions();
  return (
    <DesignRow
      id={props.action}
      label={props.label}
      subtitle={[props.subtitle, props.time].filter(Boolean).join(" · ") || undefined}
      value={props.value}
      leading={
        props.icon === undefined ? undefined : (
          <Surface kind="control" padding={8} radius={18}>
            <DesignIcon icon={props.icon} size={18} />
          </Surface>
        )
      }
      run={() => action(props.action, props.payload)}
    />
  );
}
export function Facts(props: { items: { title: string; sub?: string; value: string }[] }) {
  const p = palette();
  return (
    <Stack gap={0}>
      {props.items.map((item, index) => (
        <View
          style={{
            paddingVertical: 11,
            borderTopWidth: index === 0 ? 0 : 0.5,
            borderColor: p().line,
            flexDirection: fontScale() > 1.3 ? "column" : "row",
            justifyContent: "space-between",
            alignItems: fontScale() > 1.3 ? "stretch" : "baseline",
            gap: 8,
          }}
        >
          <View style={{ flex: 1, gap: 3, minWidth: 0 }}>
            <Caption text={item.title} />
            <If when={item.sub}>
              <Caption text={item.sub} />
            </If>
          </View>
          <View style={{ maxWidth: fontScale() > 1.3 ? "100%" : "62%", flexShrink: 1 }}>
            <DesignText variant="body">{item.value}</DesignText>
          </View>
        </View>
      ))}
    </Stack>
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
  const action = AssetActions();
  return (
    <Tabs
      label={props.label}
      selected={props.options.find((item) => item.selected)?.action ?? ""}
      options={props.options.map((item) => ({
        value: item.action,
        label: item.label,
        detail: item.detail,
        id: item.action,
      }))}
      onChange={(value) => {
        const item = props.options.find((candidate) => candidate.action === value);
        if (item) {
          action(item.action, item.payload);
        }
      }}
    />
  );
}
export function Choice(props: {
  controlKey: string;
  label: string;
  value: string;
  options: readonly { value: string; label: string; shortLabel?: string }[];
}) {
  const action = AssetActions();
  return (
    <View testID={`extension-control-${props.controlKey}`}>
      <Tabs
        label={props.label}
        selected={props.value}
        options={props.options.map((item) => ({
          value: item.value,
          label: item.shortLabel ?? item.label,
          accessibilityLabel: `${props.label}: ${item.label}`,
          testID: `extension-control-${props.controlKey}-${item.value}`,
        }))}
        onChange={(value) => {
          if (value !== props.value) {
            action(props.controlKey, value);
          }
        }}
      />
    </View>
  );
}
export function Page(props: Children & { title: string; toolbar?: ActionProps[] }) {
  const action = AssetActions();
  return (
    <Screen
      title={props.title}
      actions={props.toolbar?.map((item) => (
        <IconAction
          icon={item.icon ?? "more"}
          id={item.action}
          label={item.label}
          run={() => action(item.action, item.payload)}
        />
      ))}
    >
      {props.children}
    </Screen>
  );
}

type RibbonItem = {
  label: string;
  value: number;
  share: string;
  amount: string;
  action?: string;
  payload?: NaviExtension.Json;
  selected?: boolean;
};
export function Ribbon(props: { items: RibbonItem[] }) {
  const p = palette();
  const action = AssetActions();
  const color = (index: number) => p().allocation[index % p().allocation.length];
  const label = (item: RibbonItem) => `${item.label} · ${item.share} · ${item.amount}`;
  const entry = (item: RibbonItem, i: number) => (
    <View style={{ flexDirection: "row", gap: 8, minWidth: 0, flex: 1 }}>
      <View
        style={{ width: 8, height: 8, borderRadius: 4, marginTop: 6, backgroundColor: color(i) }}
      />
      <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
        <View
          style={{
            flexDirection: "row",
            justifyContent: "space-between",
            flexWrap: "wrap",
            alignItems: "baseline",
            gap: 4,
          }}
        >
          <Caption text={item.label} />
          <DesignText variant="body">{item.share}</DesignText>
        </View>
        <DesignText tone="muted" variant="caption">
          {item.amount}
        </DesignText>
      </View>
    </View>
  );
  return (
    <Stack gap={12}>
      <View style={{ flexDirection: "row", height: 10, gap: 3 }}>
        {props.items.map((item, i) => (
          <View
            style={{
              flexGrow: Math.max(0, item.value),
              flexBasis: 0,
              backgroundColor: color(i),
              borderRadius: 5,
            }}
          />
        ))}
      </View>
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 8 }}>
        {props.items.map((item, i) =>
          item.action ? (
            <Button
              testID={`extension-action-${item.action}`}
              accessibilityLabel={label(item)}
              selected={item.selected}
              onPress={() => action(item.action ?? "", item.payload)}
              activeStyle={{ opacity: 0.72 }}
              style={{
                width: fontScale() > 1.2 ? "100%" : "48%",
                minHeight: 44,
                paddingVertical: 4,
                paddingHorizontal: 3,
                backgroundColor: item.selected ? p().accentSoft : "transparent",
                borderRadius: 10,
              }}
            >
              {entry(item, i)}
            </Button>
          ) : (
            <View
              accessibilityLabel={label(item)}
              style={{ width: fontScale() > 1.2 ? "100%" : "48%", minWidth: 0 }}
            >
              {entry(item, i)}
            </View>
          ),
        )}
      </View>
    </Stack>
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
  endpoints?: { first?: { day: string; amount: string }; last?: { day: string; amount: string } };
}) {
  const p = palette();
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
  const stroke = () => p().ink;
  const last = () => rows().slice(-1);
  return (
    <Stack gap={6} testID="extension-sparkline">
      {!props.compact && <Caption text={props.label} />}
      <Plot<Observation>
        accessibilityLabel={props.label}
        data={rows()}
        x="x"
        y="value"
        xScale={{ type: "linear" }}
        interactive={props.inspect === true}
        onHoverChange={(event) => hovered.set(event.index)}
        style={{ height: props.compact ? 92 : 140 }}
        crossLineStyle={{ backgroundColor: p().lineStrong, width: 1 }}
      >
        {segments().map((part) => (
          <Area<Observation>
            data={part}
            x="x"
            y1="value"
            curve="linear"
            backgroundStyle={{
              backgroundImage: `linear-gradient(to bottom,${stroke().slice(0, 7)}30,${stroke().slice(0, 7)}00)`,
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
        <Line<Observation>
          data={last()}
          x="x"
          y="value"
          dot={true}
          dotStyle={{ width: 6, height: 6, backgroundColor: stroke(), borderRadius: 3 }}
          style={{ stroke: stroke() }}
        />
      </Plot>
      <View style={{ flexDirection: "row", justifyContent: "space-between", gap: 8 }}>
        <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
          <DesignText tone="muted" variant="caption">
            {(props.endpoints?.first?.day ?? props.points[0]?.day)?.slice(5) ?? ""}
          </DesignText>
          {props.endpoints?.first && (
            <DesignText tone="muted" variant="caption">
              {props.endpoints.first.amount}
            </DesignText>
          )}
        </View>
        <View style={{ alignItems: "flex-end", flex: 1, minWidth: 0, gap: 2 }}>
          <DesignText tone="muted" variant="caption">
            {(props.endpoints?.last?.day ?? props.points.at(-1)?.day)?.slice(5) ?? ""}
          </DesignText>
          {props.endpoints?.last && (
            <DesignText variant="caption">{props.endpoints.last.amount}</DesignText>
          )}
        </View>
      </View>
      {() => {
        const index = hovered();
        const row = index === null ? undefined : rows()[index];
        return row ? (
          <DesignText variant="caption">{`${row.day}: ${props.unit} ${row.value}`}</DesignText>
        ) : null;
      }}
    </Stack>
  );
}
export function FlowChart(props: {
  label: string;
  unit: string;
  currency?: string;
  columns: NaviExtension.FlowNode[][];
  links: NaviExtension.FlowLink[];
}) {
  const p = palette();
  const nodes = () => props.columns.flat();
  const color = (index: number) => p().allocation[Math.max(0, index - 1) % p().allocation.length];
  const amount = (value: number) =>
    props.currency === undefined
      ? `${value} ${props.unit}`
      : formatNativeAmount(Math.round(value).toString(), props.currency);
  const links = () =>
    props.links.map((link) => ({
      source: nodes().findIndex((node) => node.key === link.from),
      target: nodes().findIndex((node) => node.key === link.to),
      value: link.value,
    }));
  return (
    <Stack gap={8} testID="extension-sankey">
      <Caption text={props.label} />
      <Plot<NaviExtension.FlowNode>
        data={nodes()}
        style={{ height: 224, marginHorizontal: 88 }}
        accessibilityLabel={props.label}
        interactive={false}
      >
        <Sankey<NaviExtension.FlowNode>
          links={links()}
          nodeWidth={7}
          nodeCornerRadius={3}
          nodePadding={8}
          nodeClass={(_, index) => `fill-[${color(index)}]`}
          linkClass={(link) => `fill-[${color(link.target).slice(0, 7)}40]`}
          nodeLabel="label"
          valueLabel={(_, value) => amount(value)}
          nodeLabelClass="max-w-[84px] truncate"
          nodeLabelStyle={{ color: p().muted, fontSize: 11 }}
          valueLabelStyle={{ color: p().ink, fontSize: 11 }}
        />
      </Plot>
      <Facts
        items={nodes().map((node) => ({
          title: node.label,
          value: amount(node.value),
        }))}
      />
    </Stack>
  );
}
