import type { JSX } from "nsh";
import { context, fontScale, Text, View } from "nsh";
import { Button } from "nsh/base";
import { tr } from "../copy";
import { civilDate } from "../format";
import type { NaviExtension } from "../index";
import {
  Action,
  DesignIcon,
  InfoRow as DesignInfoRow,
  Metric as DesignMetric,
  ActionRow as DesignRow,
  DesignText,
  IconAction,
  IconMenu,
  type IconName,
  palette,
  Row,
  Screen,
  Section,
  Stack,
  Surface,
  selectionHaptic,
  Tabs,
  type Tone,
  textStyle,
} from "../ui";
import { DisclosureChevron, pressed, Reveal } from "../ui/motion";
import { displayAmount, displayMoneyLabel, formatNativeAmount } from "./money";

export const ASSET_PERIODS: readonly {
  value: NaviExtension.HoldingPeriod;
  label: string;
  shortLabel: string;
}[] = [
  { value: "week", label: tr("近 7 天"), shortLabel: tr("7天") },
  { value: "month", label: tr("近 30 天"), shortLabel: tr("30天") },
  { value: "quarter", label: tr("近 90 天"), shortLabel: tr("90天") },
  { value: "year", label: tr("近 1 年"), shortLabel: tr("1年") },
  { value: "year-to-date", label: tr("今年以来"), shortLabel: tr("今年") },
  { value: "all", label: tr("全部"), shortLabel: tr("全部") },
];

export function formatValuationSource(source: string | null): string {
  switch (source) {
    case "manual":
      return tr("手动录入");
    case "manual_retracted":
      return tr("已撤回手动价");
    case "base":
      return tr("本位币");
    case "cost":
      return tr("按成本");
    case "tencent":
    case "tencent:raw":
      return tr("腾讯行情");
    case "frankfurter:ecb":
      return tr("ECB 参考汇率");
    case "dated":
      return tr("来源未知");
    default:
      return source ?? tr("来源未记录");
  }
}

export function assetDate(day: string) {
  return civilDate(day, undefined, false, day.slice(0, 4) !== String(new Date().getFullYear()));
}

export function formatObservedTime(raw: string): string {
  const match = /^(\d{4}-\d{2}-\d{2})[T ](\d{2}:\d{2})/.exec(raw.trim());
  if (!match) {
    return raw;
  }
  if (/(Z|[+-]\d\d:\d\d)$/.test(raw.trim())) {
    const time = new Date(raw.trim().replace(" ", "T"));
    if (!Number.isNaN(time.getTime())) {
      const pad = (n: number) => String(n).padStart(2, "0");
      const day = [time.getFullYear(), pad(time.getMonth() + 1), pad(time.getDate())].join("-");
      return `${assetDate(day)} ${pad(time.getHours())}:${pad(time.getMinutes())}`;
    }
  }
  return `${assetDate(match[1])} ${match[2]}`;
}

// This layer transfers the asset route's action context into ordinary SDK
// controls. The design system owns all visuals; only charts and financial
// formatting belong to the asset family.
export type AssetIntent = NaviExtension.Command | (() => void);
type AssetAction = (intent: AssetIntent) => void;
export const AssetActions = context<AssetAction>(() => {
  throw new Error("Missing asset action owner");
});
export const AssetContributions = context<JSX.Element>(undefined);
export function Contributions() {
  return AssetContributions();
}

type Children = { children?: JSX.Element };

export { Row, Section, Stack };
export function Glass(props: Children & { padding?: number; gap?: number; radius?: number }) {
  return (
    <Surface padding={props.padding ?? 16} gap={props.gap ?? 12} radius={props.radius}>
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
  // Keep the measured text box when the chart cursor changes the amount.
  return (
    <DesignMetric
      value={props.minor === null ? "—" : displayAmount(props.minor, props.currency, props.signed)}
      label={props.label}
      caption={props.caption}
      scale={props.scale}
      testID={props.testID}
      accessibilityLabel={
        props.minor === null
          ? undefined
          : formatNativeAmount(props.minor, props.currency, props.signed)
      }
    />
  );
}
export function Metric(props: { value: string; caption?: string }) {
  return <DesignMetric value={props.value} caption={props.caption} scale="lead" />;
}

export type ActionProps = {
  label: string;
  id: string;
  run: AssetIntent;
  icon?: IconName;
  disabled?: boolean;
};
export function ActionButton(
  props: ActionProps & {
    variant?: "primary" | "tonal" | "ghost" | "glass" | "quiet";
    size?: "regular" | "compact";
  },
) {
  const action = AssetActions();
  const variant = () => props.variant ?? "tonal";
  return (
    <Action
      id={props.id}
      label={props.label}
      disabled={props.disabled}
      variant={variant()}
      size={props.size}
      leading={
        props.icon ? (
          <DesignIcon
            icon={props.icon}
            size={props.size === "compact" ? 15 : 17}
            tone={
              props.disabled
                ? "faint"
                : variant() === "primary"
                  ? "onAction"
                  : variant() === "tonal" || variant() === "quiet"
                    ? "accent"
                    : "ink"
            }
          />
        ) : undefined
      }
      run={() => action(props.run)}
    />
  );
}
export function ActionRow(
  props: ActionProps & {
    sharedTitle?: string;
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
  return (
    <DesignRow
      sharedTitle={props.sharedTitle}
      id={props.id}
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
      run={() => action(props.run)}
    />
  );
}
export function InfoRow(props: {
  label: string;
  subtitle?: string;
  value?: string;
  valueTone?: Tone;
}) {
  return (
    <DesignInfoRow
      label={props.label}
      subtitle={props.subtitle}
      value={props.value === undefined ? undefined : displayMoneyLabel(props.value)}
      valueAccessibilityLabel={props.value}
      valueTone={props.valueTone}
    />
  );
}
export function Facts(props: { items: { title: string; sub?: string; value: string }[] }) {
  const p = palette();
  return (
    <Stack gap={0}>
      {props.items.map((item, index) => (
        <View style={{ borderTopWidth: index === 0 ? 0 : 0.5, borderColor: p().line }}>
          <InfoRow label={item.title} subtitle={item.sub} value={item.value} />
        </View>
      ))}
    </Stack>
  );
}
export function Choice<T extends string>(props: {
  onChange: (value: T) => void;
  controlKey: string;
  label: string;
  value: string;
  options: readonly { value: T; label: string; shortLabel?: string }[];
  /** Plain labels under a chart, where a full track would outweigh the curve. */
  quiet?: boolean;
}) {
  const p = palette();
  const labels = () => (
    <View
      testID={`extension-control-${props.controlKey}`}
      style={{
        flexDirection: "row",
        justifyContent: "space-between",
        flexWrap: "wrap",
        // The touch height already sets the labels apart from the chart.
        marginVertical: -8,
      }}
    >
      {props.options.map((item) => {
        const selected = () => item.value === props.value;
        return (
          <Button
            testID={`extension-control-${props.controlKey}-${item.value}`}
            accessibilityLabel={`${props.label}: ${item.label}`}
            accessibilityState={{ selected: selected() }}
            onPress={() => {
              if (!selected()) {
                props.onChange(item.value);
              }
            }}
            activeStyle={pressed("row")}
            style={{
              minHeight: p().touch,
              minWidth: p().touch,
              paddingHorizontal: 6,
              alignItems: "center",
              justifyContent: "center",
              backgroundColor: "transparent",
            }}
          >
            <DesignText variant="label" tone={selected() ? "accent" : "muted"}>
              {item.shortLabel ?? item.label}
            </DesignText>
          </Button>
        );
      })}
    </View>
  );
  if (props.quiet) {
    return labels();
  }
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
            const selected = props.options.find((option) => option.value === value);
            if (selected) {
              props.onChange(selected.value);
            }
          }
        }}
      />
    </View>
  );
}
export type ToolbarItem = ActionProps | { menu: ActionProps[]; label: string; id: string };
export function Page(props: Children & { title: string; toolbar?: ToolbarItem[] }) {
  const action = AssetActions();
  return (
    <Screen
      pinTitle
      tab="assets"
      title={props.title}
      actions={props.toolbar?.map((item) =>
        "menu" in item ? (
          <IconMenu
            icon="more"
            id={item.id}
            label={item.label}
            items={item.menu.map((entry) => ({ ...entry, run: () => action(entry.run) }))}
          />
        ) : (
          <IconAction
            icon={item.icon ?? "more"}
            id={item.id}
            label={item.label}
            run={() => action(item.run)}
          />
        ),
      )}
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
  id: string;
  run: AssetIntent;
  selected?: boolean;
};
const allocationColor = (colors: readonly string[], index: number) => colors[index % colors.length];

/** Shares at a glance: one bar and its named parts, opening the full breakdown. */
export function DistributionBar(props: {
  label: string;
  id: string;
  run: AssetIntent;
  items: { label: string; value: number; share: string }[];
}) {
  const p = palette();
  const action = AssetActions();
  return (
    <Button
      testID={`extension-action-${props.id}`}
      accessibilityLabel={[props.label, ...props.items.map((i) => `${i.label} ${i.share}`)].join(
        " · ",
      )}
      onPress={() => action(props.run)}
      activeStyle={pressed("row")}
      style={{ minHeight: p().touch, paddingVertical: 6, gap: 8, backgroundColor: "transparent" }}
    >
      <View style={{ flexDirection: "row", gap: 3 }}>
        {props.items.map((item, i) => (
          <View
            style={{
              flexGrow: Math.max(0, item.value),
              flexBasis: 0,
              minWidth: 0,
              height: 8,
              borderRadius: 4,
              backgroundColor: allocationColor(p().allocation, i),
            }}
          />
        ))}
      </View>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
        <View style={{ flex: 1, flexDirection: "row", flexWrap: "wrap", columnGap: 12, rowGap: 4 }}>
          {props.items.map((item, i) => (
            <View style={{ flexDirection: "row", alignItems: "center", gap: 5 }}>
              <View
                style={{
                  width: 7,
                  height: 7,
                  borderRadius: 4,
                  backgroundColor: allocationColor(p().allocation, i),
                }}
              />
              <DesignText variant="caption" tone="muted">
                {item.label} {item.share}
              </DesignText>
            </View>
          ))}
        </View>
        <DesignIcon icon="chevron" size={15} tone="muted" />
      </View>
    </Button>
  );
}

export function Ribbon(props: { items: RibbonItem[] }) {
  const p = palette();
  const action = AssetActions();
  const color = (index: number) => allocationColor(p().allocation, index);
  const label = (item: RibbonItem) => `${item.label} · ${item.share} · ${item.amount}`;
  const focused = () => props.items.some((item) => item.selected);
  const entry = (item: RibbonItem, i: number) => (
    <View
      style={{
        flexDirection: "row",
        gap: 8,
        minWidth: 0,
        flex: 1,
        alignItems: "center",
        flexWrap: "wrap",
      }}
    >
      <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: color(i) }} />
      <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
        <DesignText variant="caption" tone="muted">
          {item.label}
        </DesignText>
        <DesignText variant="body">{displayMoneyLabel(item.amount)}</DesignText>
      </View>
      <DesignText variant="headline" tone={item.selected ? "accent" : "ink"}>
        {item.share}
      </DesignText>
    </View>
  );
  return (
    <Stack gap={2}>
      <View style={{ flexDirection: "row", alignItems: "center", height: p().touch, gap: 3 }}>
        {props.items.map((item, i) => {
          const band = () => (
            <View
              style={{
                height: 14,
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
            height: p().touch,
          };
          return (
            <Button
              testID={`extension-ribbon-${item.id}`}
              accessibilityLabel={label(item)}
              onPress={() => action(item.run)}
              style={{ ...shape, backgroundColor: "transparent" }}
            >
              {band()}
            </Button>
          );
        })}
      </View>
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 8 }}>
        {props.items.map((item, i) => (
          <Button
            testID={`extension-action-${item.id}`}
            accessibilityLabel={label(item)}
            selected={item.selected}
            onPress={() => action(item.run)}
            activeStyle={pressed("row")}
            style={{
              width: "100%",
              minHeight: p().touch,
              paddingVertical: 4,
              paddingHorizontal: 10,
              backgroundColor: item.selected ? p().accentSoft : "transparent",
              borderRadius: 10,
              justifyContent: "center",
            }}
          >
            {entry(item, i)}
          </Button>
        ))}
      </View>
    </Stack>
  );
}

export function SelectableTile(props: {
  title: string;
  value: string;
  meta?: string | null;
  selected: boolean;
  id: string;
  run: AssetIntent;
  disabled?: boolean;
  accessibilityLabel?: string;
}) {
  const p = palette();
  const action = AssetActions();
  return (
    <Button
      testID={`extension-action-${props.id}`}
      accessibilityLabel={
        props.accessibilityLabel ??
        `${props.title} ${props.value}${props.meta ? ` · ${props.meta}` : ""}${props.selected ? tr("（已选）") : ""}`
      }
      selected={props.selected}
      disabled={props.disabled}
      onPress={() => {
        if (!props.selected) {
          selectionHaptic();
        }
        action(props.run);
      }}
      activeStyle={pressed("card")}
      style={{
        flex: 1,
        minWidth: 0,
        minHeight: 88,
        paddingVertical: 12,
        paddingHorizontal: 14,
        borderRadius: 14,
        borderWidth: props.selected ? 1 : 0.5,
        borderColor: props.selected ? p().accent : p().line,
        backgroundColor: props.selected ? p().accentSoft : p().surface,
        gap: 6,
      }}
    >
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 6,
        }}
      >
        <DesignText variant="caption" tone={props.selected ? "accent" : "muted"}>
          {props.title}
        </DesignText>
        <If when={props.selected}>
          <View
            style={{
              width: 6,
              height: 6,
              borderRadius: 3,
              backgroundColor: p().accent,
            }}
          />
        </If>
      </View>
      <Text
        style={{
          ...textStyle("figure"),
          fontVariant: ["tabular-nums"],
          color: p().ink,
        }}
      >
        {props.value}
      </Text>
      <If when={props.meta}>
        <DesignText variant="caption" tone="muted">
          {props.meta}
        </DesignText>
      </If>
    </Button>
  );
}

export function KeyValueGrid(props: { items: { label: string; value: string; tone?: Tone }[] }) {
  const p = palette();
  return (
    <View
      style={{
        flexDirection: "row",
        flexWrap: "wrap",
        gap: 10,
      }}
    >
      {props.items.map((item) => (
        <View
          style={{
            width: fontScale() > 1.25 ? "100%" : "47%",
            minWidth: 0,
            paddingVertical: 10,
            gap: 3,
          }}
        >
          <DesignText variant="caption" tone="muted">
            {item.label}
          </DesignText>
          <Text
            accessibilityLabel={item.value}
            style={{
              ...textStyle("callout"),
              fontVariant: ["tabular-nums"],
              color:
                item.tone === "positive"
                  ? p().positive
                  : item.tone === "gain"
                    ? p().gain
                    : item.tone === "loss"
                      ? p().loss
                      : item.tone === "danger"
                        ? p().danger
                        : item.tone === "caution"
                          ? p().caution
                          : item.tone === "muted"
                            ? p().muted
                            : p().ink,
            }}
          >
            {displayMoneyLabel(item.value)}
          </Text>
        </View>
      ))}
    </View>
  );
}

export function ActionPair(props: { primary: ActionProps; secondary?: ActionProps | null }) {
  return (
    <View style={{ flexDirection: fontScale() > 1.2 ? "column" : "row", gap: 8 }}>
      <View style={{ flex: 1 }}>
        <ActionButton variant="primary" {...props.primary} />
      </View>
      <If when={props.secondary}>
        {(secondary) => (
          <View style={{ flex: 1 }}>
            <ActionButton variant="tonal" {...secondary()} />
          </View>
        )}
      </If>
    </View>
  );
}

/** Related history stays available without expanding every observation on arrival. */
export function HistoryDisclosure(props: {
  title: string;
  subtitle?: string;
  value?: string;
  id: string;
  children: JSX.Element;
  expanded: boolean;
  toggle: () => void;
}) {
  return (
    <Reveal open={props.expanded} content={props.children}>
      <Button
        testID={`extension-action-${props.id}`}
        accessibilityLabel={[props.title, props.subtitle, props.value].filter(Boolean).join(" ")}
        accessibilityState={{ expanded: props.expanded }}
        onPress={props.toggle}
        activeStyle={pressed("row")}
        style={{
          minHeight: 52,
          flexWrap: "wrap",
          flexDirection: "row",
          alignItems: "center",
          gap: 10,
          paddingVertical: 8,
          backgroundColor: "transparent",
        }}
      >
        <View style={{ flexGrow: 1, flexBasis: 120, minWidth: 0, gap: 3 }}>
          <DesignText variant="body">{props.title}</DesignText>
          {props.subtitle && (
            <DesignText variant="caption" tone="muted">
              {props.subtitle}
            </DesignText>
          )}
        </View>
        {props.value && (
          <DesignText variant="callout" numeric>
            {props.value}
          </DesignText>
        )}
        <DisclosureChevron expanded={props.expanded} size={18} />
      </Button>
    </Reveal>
  );
}

export function StatusBanner(props: {
  title: string;
  detail?: string | null;
  tone?: "caution" | "muted" | "danger";
}) {
  const p = palette();
  const tone = () => props.tone ?? "caution";
  const background = () =>
    tone() === "danger" ? p().dangerSoft : tone() === "caution" ? p().cautionSoft : p().well;
  const fg = () => (tone() === "danger" ? "danger" : tone() === "caution" ? "caution" : "muted");
  return (
    <View
      style={{
        paddingVertical: 10,
        paddingHorizontal: 14,
        borderRadius: 12,
        backgroundColor: background(),
        gap: 3,
      }}
    >
      <DesignText variant="subhead" tone={fg()}>
        {props.title}
      </DesignText>
      <If when={props.detail}>
        <DesignText variant="caption" tone="muted">
          {props.detail}
        </DesignText>
      </If>
    </View>
  );
}

export { FlowChart } from "./flow";
export { InteractiveTrend, Sparkline } from "./trend";
