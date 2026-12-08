import type { JSX } from "nsh";
import { context, fontScale, View } from "nsh";
import { Button } from "nsh/base";
import type { NaviExtension } from "../index";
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
  type Tone,
} from "../ui";
import { currencySymbol, displayMoneyLabel, formatNativeAmount, minorParts } from "./money";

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
    const symbol = currencySymbol(currency);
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

type ActionProps = {
  label: string;
  action: string;
  payload?: NaviExtension.Json;
  icon?: IconName;
  disabled?: boolean;
};
export function ActionButton(
  props: ActionProps & { variant?: "primary" | "tonal" | "ghost" | "glass" },
) {
  const action = AssetActions();
  return (
    <Action
      id={props.action}
      label={props.label}
      disabled={props.disabled}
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
  props: ActionProps & {
    subtitle?: string;
    time?: string;
    value?: string;
    valueDetail?: string;
    valueTone?: Tone;
    valueDetailTone?: Tone;
    badge?: string;
    accessibilityLabel?: string;
    key?: string;
  },
) {
  const action = AssetActions();
  const p = palette();
  return (
    <DesignRow
      id={props.action}
      label={props.label}
      disabled={props.disabled}
      subtitle={[props.subtitle, props.time].filter(Boolean).join(" · ") || undefined}
      value={props.value ? displayMoneyLabel(props.value) : undefined}
      valueAccessibilityLabel={props.value}
      valueDetail={props.valueDetail}
      valueTone={props.valueTone}
      valueDetailTone={props.valueDetailTone}
      accessibilityLabel={props.accessibilityLabel}
      leading={
        props.icon || props.badge ? (
          <View
            style={{
              width: 32,
              height: 32,
              borderRadius: 16,
              backgroundColor: p().well,
              alignItems: "center",
              justifyContent: "center",
              flexShrink: 0,
            }}
          >
            {props.badge ? (
              <DesignText variant="caption">{props.badge}</DesignText>
            ) : (
              props.icon && <DesignIcon icon={props.icon} size={18} tone="muted" />
            )}
          </View>
        ) : undefined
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
            minHeight: 44,
            paddingVertical: 8,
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
            <DesignText variant="body" accessibilityLabel={item.value}>
              {displayMoneyLabel(item.value)}
            </DesignText>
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
  const focused = () => props.items.some((item) => item.selected);
  const entry = (item: RibbonItem, i: number) => (
    <View
      style={{
        flexDirection: "row",
        gap: 8,
        minWidth: 0,
        flex: 1,
        opacity: focused() && !item.selected ? 0.58 : 1,
      }}
    >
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
          {displayMoneyLabel(item.amount)}
        </DesignText>
      </View>
    </View>
  );
  return (
    <Stack gap={2}>
      <View style={{ flexDirection: "row", alignItems: "center", height: 38, gap: 3 }}>
        {props.items.map((item, i) => {
          const band = () => (
            <View
              style={{
                height: 9,
                width: "100%",
                backgroundColor: color(i),
                borderRadius: 5,
                opacity: focused() && !item.selected ? 0.35 : 1,
              }}
            />
          );
          const shape = {
            flexGrow: Math.max(0, item.value),
            flexBasis: 0,
            minWidth: 0,
            justifyContent: "center" as const,
            height: 38,
          };
          return item.action ? (
            <Button
              testID={`extension-ribbon-${item.action}`}
              accessibilityLabel={label(item)}
              onPress={() => action(item.action ?? "", item.payload)}
              style={{ ...shape, backgroundColor: "transparent" }}
            >
              {band()}
            </Button>
          ) : (
            <View style={shape}>{band()}</View>
          );
        })}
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

export { FlowChart } from "./flow";
export { InteractiveTrend, Sparkline } from "./trend";
