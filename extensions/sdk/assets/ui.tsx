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
  type IconName,
  palette,
  Row,
  Screen,
  Section,
  Surface,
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
  return () => {
    const { minor, currency, label, caption, scale, testID, signed } = props;
    return (
      <DesignMetric
        value={minor === null ? "—" : displayAmount(minor, currency, signed)}
        label={label}
        caption={caption}
        scale={scale}
        testID={testID}
        accessibilityLabel={
          minor === null ? undefined : formatNativeAmount(minor, currency, signed)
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
  props: ActionProps & {
    variant?: "primary" | "tonal" | "ghost" | "glass" | "quiet";
    size?: "regular" | "compact";
  },
) {
  const action = AssetActions();
  const variant = () => props.variant ?? "tonal";
  return (
    <Action
      id={props.action}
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
      run={() => action(props.action, props.payload)}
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
      pinTitle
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
export function Ribbon(props: { items: RibbonItem[]; detailed?: boolean }) {
  const p = palette();
  const action = AssetActions();
  const color = (index: number) => p().allocation[index % p().allocation.length];
  const label = (item: RibbonItem) => `${item.label} · ${item.share} · ${item.amount}`;
  const focused = () => props.items.some((item) => item.selected);
  const fullWidth = () =>
    props.detailed ||
    fontScale() > 1.1 ||
    props.items.length === 1 ||
    props.items.some((item) => item.label.length > 14);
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
        {props.detailed && <DesignText variant="body">{displayMoneyLabel(item.amount)}</DesignText>}
      </View>
      <DesignText
        variant={props.detailed ? "headline" : "subhead"}
        tone={item.selected ? "accent" : "ink"}
      >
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
                height: props.detailed ? 14 : 10,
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
              activeStyle={pressed("row")}
              style={{
                width: fullWidth() ? "100%" : "48%",
                minHeight: p().touch,
                paddingVertical: 4,
                paddingHorizontal: props.detailed ? 10 : 0,
                backgroundColor: item.selected ? p().accentSoft : "transparent",
                borderRadius: 10,
                justifyContent: "center",
              }}
            >
              {entry(item, i)}
            </Button>
          ) : (
            <View
              accessibilityLabel={label(item)}
              style={{ width: fullWidth() ? "100%" : "48%", minWidth: 0 }}
            >
              {entry(item, i)}
            </View>
          ),
        )}
      </View>
    </Stack>
  );
}

export function SelectableTile(props: {
  title: string;
  value: string;
  meta?: string | null;
  selected: boolean;
  action: string;
  payload?: NaviExtension.Json;
  disabled?: boolean;
  accessibilityLabel?: string;
}) {
  const p = palette();
  const action = AssetActions();
  return (
    <Button
      testID={`extension-action-${props.action}`}
      accessibilityLabel={
        props.accessibilityLabel ??
        `${props.title} ${props.value}${props.meta ? ` · ${props.meta}` : ""}${props.selected ? tr("（已选）") : ""}`
      }
      selected={props.selected}
      disabled={props.disabled}
      onPress={() => action(props.action, props.payload)}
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
        <ActionButton
          variant="primary"
          icon={props.primary.icon}
          label={props.primary.label}
          action={props.primary.action}
          payload={props.primary.payload}
          disabled={props.primary.disabled}
        />
      </View>
      <If when={props.secondary != null}>
        <View style={{ flex: 1 }}>
          <ActionButton
            variant="tonal"
            icon={props.secondary?.icon}
            label={props.secondary?.label ?? ""}
            action={props.secondary?.action ?? ""}
            payload={props.secondary?.payload}
            disabled={props.secondary?.disabled}
          />
        </View>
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
