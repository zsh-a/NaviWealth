import {
  Design,
  DesignDateField,
  DesignGlyph,
  DesignNotices,
  DesignSurface,
} from "naviwealth/native";
import {
  type Accessor,
  colorScheme,
  computed,
  effect,
  fontScale,
  List,
  reduceMotion,
  signal,
  Text,
  View,
  windowSize,
} from "nsh";
import { Button, Tab, Tabs as Tabs_ } from "nsh/base";
import { Haptics } from "nsh/mobile";
import type { JSX, ListRef, TextStyle } from "nsh/types";
import { tr } from "./copy";
import { readPalette } from "./palette";
import type { InfiniteQueryResource, QueryResource } from "./runtime";

// Native Rust and TSX resolve the same design roles; feature packages own layout.
const activeTheme = signal("");
let themeSubscribed = false;
function ensureThemeSubscription() {
  if (themeSubscribed) {
    return;
  }
  themeSubscribed = true;
  if (typeof Design.theme === "function") {
    void Design.theme().then((choice) => {
      effect(() => {
        const next = choice();
        if (next) {
          activeTheme.set(next);
        }
      });
    });
  }
}
const palettes = new Map<string, ReturnType<typeof readPalette>>();
export function palette() {
  ensureThemeSubscription();
  return () => {
    const theme = activeTheme();
    const dark = colorScheme() === "dark";
    const key = theme ? `${theme}:${dark}` : "";
    let value = key ? palettes.get(key) : undefined;
    if (!value) {
      value = readPalette(dark);
      const resolved =
        typeof value.theme === "string" && value.theme ? `${value.theme}:${dark}` : key;
      if (resolved) {
        palettes.set(resolved, value);
      }
    }
    return value;
  };
}

export type TextRole =
  | "display"
  | "report"
  | "lead"
  | "largeTitle"
  | "title"
  | "figure"
  | "headline"
  | "amount"
  | "body"
  | "callout"
  | "subhead"
  | "label"
  | "caption";
export type Tone =
  | "ink"
  | "muted"
  | "body"
  | "accent"
  | "positive"
  | "danger"
  | "gain"
  | "loss"
  | "caution"
  | "faint"
  | "onAction"
  | "canvas";
export type IconName =
  | "calendar"
  | "plus"
  | "search"
  | "import"
  | "settings"
  | "chevron"
  | "back"
  | "wallet"
  | "card"
  | "meal"
  | "scale"
  | "chart"
  | "clock"
  | "sparkle"
  | "send"
  | "filter"
  | "more"
  | "photo"
  | "check"
  | "pencil"
  | "bank";
type Children = { children?: JSX.Element };
type Variant = "primary" | "tonal" | "glass" | "ghost" | "quiet";
type ActionSize = "regular" | "compact";
let typeStyles: Record<TextRole, TextStyle> | undefined;
export function textStyle(role: TextRole): TextStyle {
  typeStyles ??= Design.typography() as Record<TextRole, TextStyle>;
  return typeStyles[role];
}
function toneColor(p: ReturnType<typeof readPalette>, tone: Tone) {
  return tone === "accent" ? p.accentInk : p[tone];
}
export function DesignText(
  props: Children & {
    variant?: TextRole;
    tone?: Tone;
    testID?: string;
    accessibilityLabel?: string;
    numeric?: boolean;
    /** Keep one line, shrinking up to a quarter before truncating (CJK titles never orphan a glyph). */
    fit?: boolean;
  },
) {
  const p = palette();
  return (
    <Text
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      adjustsFontSizeToFit={props.fit}
      minimumFontScale={props.fit ? 0.75 : undefined}
      style={{
        ...textStyle(props.variant ?? "body"),
        color: toneColor(p(), props.tone ?? "ink"),
        ...(props.numeric ? { fontVariant: ["tabular-nums"] as ["tabular-nums"] } : {}),
        ...(props.fit ? { numberOfLines: 1, maxWidth: "100%" as const } : {}),
      }}
    >
      {props.children}
    </Text>
  );
}

export function DesignIcon(props: { icon: IconName; size?: number; tone?: Tone }) {
  return <DesignGlyph name={props.icon} size={props.size ?? 20} tone={props.tone ?? "ink"} />;
}

/** The shared optical material is rendered by the same native primitive as the host. */
export function Surface(
  props: Children & {
    kind?: "content" | "control" | "floating" | "date" | "flat";
    padding?: number;
    gap?: number;
    radius?: number;
  },
) {
  const p = palette();
  return (
    <DesignSurface
      kind={props.kind ?? "content"}
      padding={props.padding ?? p().cardInset}
      gap={props.gap ?? 12}
      radius={props.radius ?? p().cardRadius}
      content={props.children}
    />
  );
}

/** A default composition, not a constraint: extensions can render arbitrary NSH views. */
export function Screen(
  props: Children & {
    title: string;
    context?: JSX.Element;
    actions?: JSX.Element;
    testID?: string;
    notices?: "today" | "none";
  },
) {
  const p = palette();
  return (
    <View testID={props.testID} style={{ paddingHorizontal: p().gutter, paddingTop: 4 }}>
      <View style={{ flexDirection: "row", alignItems: "center", minHeight: p().touch, gap: 8 }}>
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "row",
            alignItems: "baseline",
            flexWrap: "wrap",
            columnGap: 12,
            rowGap: 2,
          }}
        >
          <DesignText variant="largeTitle" fit>
            {props.title}
          </DesignText>
          {props.context}
        </View>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 2 }}>{props.actions}</View>
      </View>
      {props.notices !== "none" && <DesignNotices today={props.notices === "today"} />}
      <View style={{ gap: 16, paddingTop: 4 }}>{props.children}</View>
    </View>
  );
}

export function Note(props: Children & { error?: boolean }) {
  return (
    <DesignText variant="subhead" tone={props.error ? "danger" : "muted"}>
      {props.children}
    </DesignText>
  );
}

/** Quiet supporting copy: methodology notes, footnotes and secondary metadata. */
export function Footnote(props: Children & { testID?: string }) {
  return (
    <DesignText variant="caption" tone="muted" testID={props.testID}>
      {props.children}
    </DesignText>
  );
}

/** Page-level vertical rhythm: generous separation between distinct chapters. */
export function PageStack(props: Children & { testID?: string }) {
  return (
    <View testID={props.testID} style={{ gap: 20 }}>
      {props.children}
    </View>
  );
}

/** Context header for pushed detail routes without a top tab bar. */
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

export function Section(props: Children & { title?: string; glass?: boolean }) {
  const content = () => (
    <>
      {props.title && <DesignText variant="headline">{props.title}</DesignText>}
      {props.children}
    </>
  );
  return props.glass ? (
    <Surface>{content()}</Surface>
  ) : (
    <View style={{ gap: 10 }}>{content()}</View>
  );
}

/** Exact strings stay exact: values, decimal fractions and units are styled, never parsed as floats. */
export function Metric(props: {
  label?: string;
  value: string;
  unit?: string;
  caption?: string;
  scale?: "display" | "report" | "lead" | "tile" | "compact";
  labelAfter?: boolean;
  tone?: Tone;
  testID?: string;
  accessibilityLabel?: string;
}) {
  const p = palette();
  // Only style isolated values. Prose, ranges and dates stay untouched.
  const parts = computed(() =>
    /^([+−-]?(?:¥|US\$|HK\$|[A-Z]{3} )?[+−-]?)([0-9,]+)(\.\d+)?( ?(?:kcal|kg|g|%))?$/.exec(
      props.value,
    ),
  );
  const role = computed((): TextRole => {
    const scale = props.scale;
    if (scale === "compact") {
      return "body";
    }
    if (scale === "tile" || !scale) {
      return "figure";
    }
    const width = (windowSize().width - p().gutter * 2) / fontScale();
    const ems = props.value.length * 0.56;
    return ems * Number(textStyle(scale).fontSize) <= width
      ? scale
      : ems * Number(textStyle("lead").fontSize) <= width
        ? "lead"
        : "figure";
  });
  const small = () => role() === "body";
  const label = () =>
    props.label && (
      <DesignText variant="caption" tone="muted">
        {props.label}
      </DesignText>
    );
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      style={{ flex: 1, minWidth: 0, gap: 3 }}
    >
      {!props.labelAfter && label()}
      <Text
        style={{
          ...textStyle(role()),
          fontVariant: ["tabular-nums"],
          color: toneColor(p(), props.tone ?? "ink"),
        }}
      >
        {parts()?.[1] && (
          <Text style={{ fontSize: small() ? "1em" : "0.76em" }}>{parts()?.[1]}</Text>
        )}
        {parts()?.[2] ?? props.value}
        {parts()?.[3] && (
          <Text
            style={{ color: small() ? undefined : p().body, fontSize: small() ? "1em" : "0.74em" }}
          >
            {parts()?.[3]}
          </Text>
        )}
        {(props.unit || parts()?.[4]) && (
          <Text
            style={{
              fontSize: textStyle("caption").fontSize,
              fontWeight: textStyle("caption").fontWeight,
              lineHeight: textStyle(role()).lineHeight,
              letterSpacing: 0,
              color: p().muted,
            }}
          >
            {props.unit ? ` ${props.unit}` : parts()?.[4]}
          </Text>
        )}
      </Text>
      {props.labelAfter && label()}
      {props.caption && (
        <DesignText variant="caption" tone="muted">
          {props.caption}
        </DesignText>
      )}
    </View>
  );
}

export function Figure(props: { label: string; value: string; caption?: string; large?: boolean }) {
  return (
    <Metric
      label={props.label}
      value={props.value}
      caption={props.caption}
      scale={props.large ? "display" : "tile"}
    />
  );
}

export function Row(props: Children) {
  return (
    <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 10, alignItems: "center" }}>
      {props.children}
    </View>
  );
}

export function Hairline() {
  const p = palette();
  return <View style={{ height: 0.5, backgroundColor: p().line }} />;
}

type ActionProps = {
  label: string;
  accessibilityLabel?: string;
  id?: string;
  run: () => void;
  selected?: boolean;
  disabled?: boolean;
  primary?: boolean;
  variant?: Variant;
  size?: ActionSize;
  leading?: JSX.Element;
};
export function Action(props: ActionProps) {
  const p = palette();
  const selectedChip = () =>
    props.variant === undefined && !props.primary && props.selected === true;
  const variant = (): Variant =>
    props.variant ?? (props.primary ? "primary" : props.selected ? "tonal" : "ghost");
  const size = (): ActionSize =>
    props.size ?? (selectedChip() || variant() === "quiet" ? "compact" : "regular");
  const textRole = () => (size() === "compact" ? "subhead" : "callout");
  const textTone = (): Tone => {
    if (props.disabled) {
      return "faint";
    }
    if (selectedChip() || variant() === "quiet") {
      return "accent";
    }
    return variant() === "primary" ? "onAction" : "ink";
  };
  const pillHeight = () => {
    const v = variant();
    if (size() === "compact") {
      return v === "primary" ? 34 : 32;
    }
    return v === "primary" ? 50 : v === "ghost" || v === "quiet" ? 38 : 44;
  };
  const pillPaddingX = () => {
    const v = variant();
    if (v === "quiet") {
      return 4;
    }
    if (v === "ghost") {
      return size() === "compact" ? 8 : 12;
    }
    return size() === "compact" ? 12 : 16;
  };
  const pillBackground = () => {
    const v = variant();
    if (props.disabled) {
      return v === "ghost" || v === "quiet" ? "transparent" : p().well;
    }
    if (selectedChip()) {
      return p().accentSoft;
    }
    if (v === "primary") {
      return p().action;
    }
    if (v === "tonal") {
      return p().surface2;
    }
    return "transparent";
  };
  const face = () => (
    <View
      style={{
        flexDirection: "row",
        gap: size() === "compact" ? 5 : 6,
        alignItems: "center",
        justifyContent: "center",
        minHeight: pillHeight(),
        paddingHorizontal: pillPaddingX(),
        paddingVertical: size() === "compact" ? 4 : 6,
        borderRadius: selectedChip() || size() === "compact" ? 999 : 15,
        backgroundColor: variant() === "glass" ? "transparent" : pillBackground(),
        borderWidth: variant() === "tonal" && !selectedChip() && !props.disabled ? 0.5 : 0,
        borderColor: p().line,
      }}
    >
      {props.leading}
      <Text
        style={{
          ...textStyle(textRole()),
          fontWeight: variant() === "primary" ? 600 : 500,
          textAlign: "center",
          flexShrink: 1,
          color: toneColor(p(), textTone()),
        }}
      >
        {props.label}
      </Text>
    </View>
  );
  return (
    <Button
      testID={props.id ? `extension-action-${props.id}` : undefined}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      disabled={props.disabled}
      onPress={props.run}
      style={{
        minHeight: p().touch,
        justifyContent: "center",
        backgroundColor: "transparent",
        transitionProperty: "transform",
        transitionDuration: reduceMotion() ? 0 : 120,
      }}
      activeStyle={{ opacity: 0.78, transform: [{ scale: reduceMotion() ? 1 : 0.98 }] }}
    >
      {variant() === "glass" ? (
        <Surface kind="control" padding={0} gap={0} radius={999}>
          {face()}
        </Surface>
      ) : (
        face()
      )}
    </Button>
  );
}

export function IconAction(props: {
  icon: IconName;
  label: string;
  id?: string;
  run: () => void;
  disabled?: boolean;
  variant?: Variant | "contrast";
}) {
  const p = palette();
  const glyph = () => (
    <View
      style={{
        width: p().touch,
        height: p().touch,
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      <DesignIcon
        icon={props.icon}
        size={22}
        tone={
          props.variant === "contrast"
            ? "canvas"
            : props.disabled
              ? "faint"
              : props.variant === "primary"
                ? "onAction"
                : props.variant === "tonal"
                  ? "accent"
                  : "ink"
        }
      />
    </View>
  );
  return (
    <Button
      accessibilityLabel={props.label}
      testID={props.id ? `extension-action-${props.id}` : undefined}
      disabled={props.disabled}
      onPress={props.run}
      activeStyle={{ opacity: 0.78, transform: [{ scale: reduceMotion() ? 1 : 0.96 }] }}
      style={{
        transitionProperty: "transform",
        transitionDuration: reduceMotion() ? 0 : 120,
        width: p().touch,
        height: p().touch,
        borderRadius: p().touch / 2,
        alignItems: "center",
        justifyContent: "center",
        opacity: props.variant === "contrast" && props.disabled ? 0.45 : 1,
        backgroundColor:
          props.variant === "contrast"
            ? p().ink
            : props.variant === "primary"
              ? p().action
              : props.variant === "tonal"
                ? p().accentSoft
                : "transparent",
      }}
    >
      {props.variant === "glass" ? (
        <Surface kind="control" padding={0} radius={p().touch / 2}>
          {glyph()}
        </Surface>
      ) : (
        glyph()
      )}
    </Button>
  );
}

// Let a long amount or localized state take the full line instead of
// breaking a currency or unit inside the trailing 46% column.
function stackValue(value?: string, detail?: string) {
  const chars = Math.max(value?.length ?? 0, detail?.length ?? 0);
  return fontScale() > 1.2 || chars * 8 * fontScale() > (windowSize().width - 76) * 0.46;
}

/** Shared compact list anatomy: one touch target, optional identity, description and trailing evidence. */
export function ActionRow(props: {
  label: string;
  subtitle?: string;
  value?: string;
  valueDetail?: string;
  valueAccessibilityLabel?: string;
  valueTone?: Tone;
  valueDetailTone?: Tone;
  accessibilityLabel?: string;
  id?: string;
  run: () => void;
  disabled?: boolean;
  leading?: JSX.Element;
}) {
  const large = () => stackValue(props.value, props.valueDetail);
  return (
    <Button
      testID={props.id ? `extension-action-${props.id}` : undefined}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      onPress={props.run}
      disabled={props.disabled}
      activeStyle={{ opacity: 0.65 }}
      style={{
        minHeight: props.subtitle || props.valueDetail ? 56 : 48,
        flexDirection: "row",
        alignItems: "center",
        gap: 10,
        paddingVertical: 6,
        backgroundColor: "transparent",
      }}
    >
      {props.leading}
      <View
        style={{
          flex: 1,
          minWidth: 0,
          gap: large() ? 5 : 10,
          flexDirection: large() ? "column" : "row",
          alignItems: large() ? "stretch" : "center",
        }}
      >
        <View style={{ flex: large() ? undefined : 1, minWidth: 0, gap: 2 }}>
          <DesignText variant="body" tone={props.disabled ? "muted" : "ink"}>
            {props.label}
          </DesignText>
          {props.subtitle && (
            <DesignText variant="caption" tone="muted">
              {props.subtitle}
            </DesignText>
          )}
        </View>
        {(props.value || props.valueDetail) && (
          <View
            style={{
              maxWidth: large() ? "100%" : "47%",
              minWidth: 0,
              flexShrink: 1,
              alignItems: large() ? "flex-start" : "flex-end",
              gap: 2,
            }}
          >
            {props.value && (
              <DesignText
                variant="callout"
                tone={props.valueTone}
                numeric
                accessibilityLabel={props.valueAccessibilityLabel}
              >
                {props.value}
              </DesignText>
            )}
            {props.valueDetail && (
              <DesignText variant="caption" tone={props.valueDetailTone ?? "muted"}>
                {props.valueDetail}
              </DesignText>
            )}
          </View>
        )}
      </View>
      {!props.disabled && <DesignIcon icon="chevron" size={15} tone="muted" />}
    </Button>
  );
}

export type RowListItem = {
  title: string;
  sub?: string;
  value?: string;
  valueTone?: Tone;
  accessibilityLabel?: string;
  id?: string;
  onPress?: () => void;
};

/** Hairlined list of action or read-only rows with zero outer gap drift. */
export function RowList(props: { items: RowListItem[]; topHairline?: boolean }) {
  const p = palette();
  return (
    <View style={{ gap: 0 }}>
      {props.items.map((item, index) => (
        <View
          style={{
            borderTopWidth: index === 0 && !props.topHairline ? 0 : 0.5,
            borderColor: p().line,
          }}
        >
          {item.onPress ? (
            <ActionRow
              label={item.title}
              subtitle={item.sub}
              value={item.value}
              valueTone={item.valueTone}
              accessibilityLabel={item.accessibilityLabel}
              id={item.id}
              run={item.onPress}
            />
          ) : (
            <InfoRow
              label={item.title}
              subtitle={item.sub}
              value={item.value}
              valueTone={item.valueTone}
              accessibilityLabel={
                item.accessibilityLabel ?? [item.title, item.value].filter(Boolean).join(", ")
              }
            />
          )}
        </View>
      ))}
    </View>
  );
}

/** Related drill-down actions at the foot of a chapter, separated by one hairline. */
export function ActionGroup(props: { items: RowListItem[] }) {
  return props.items.length ? <RowList items={props.items} topHairline /> : null;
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
      accessibilityLabel={`${props.selected ? tr("已选 · ") : ""}${props.title}${props.subtitle ? ` · ${props.subtitle}` : ""}`}
      accessibilityState={{ selected: props.selected }}
      onPress={props.onPress}
      activeStyle={{ opacity: 0.68 }}
      style={{
        minHeight: p().touch,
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

type TabOption<T extends string> = {
  value: T;
  label: string;
  detail?: string;
  id?: string;
  testID?: string;
  accessibilityLabel?: string;
  disabled?: boolean;
};
/** A date field that opens the app's one native date sheet. `immediate`
 * picks which day to look at; leave it off for a date that will be saved,
 * which keeps the sheet's explicit confirmation. */
export function DateField(props: {
  label: string;
  value: string;
  onChange: (day: string) => void;
  earliest?: string | null;
  latest?: string | null;
  noFuture?: boolean;
  immediate?: boolean;
  testID?: string;
}) {
  return (
    <DesignDateField
      testID={props.testID}
      label={props.label}
      value={props.value}
      earliest={props.earliest}
      latest={props.latest}
      noFuture={props.noFuture ?? false}
      immediate={props.immediate ?? false}
      onChange={({ value }) => props.onChange(value)}
    />
  );
}

/** A read-only row: a label (and subtitle) leading, an optional value
 * trailing in tabular figures. Large text stacks the value under the label.
 * Pressable rows use `ActionRow`; both share the same rhythm. */
export function InfoRow(props: {
  label: string;
  subtitle?: string;
  value?: string;
  valueTone?: Tone;
  valueAccessibilityLabel?: string;
  accessibilityLabel?: string;
  testID?: string;
}) {
  const stacked = () => stackValue(props.value);
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      style={{
        minHeight: 44,
        paddingVertical: 8,
        flexDirection: stacked() ? "column" : "row",
        justifyContent: "space-between",
        alignItems: stacked() ? "stretch" : "center",
        gap: stacked() ? 3 : 10,
      }}
    >
      <View style={{ flex: stacked() ? undefined : 1, gap: 3, minWidth: 0 }}>
        <DesignText variant="body">{props.label}</DesignText>
        {props.subtitle && (
          <DesignText variant="subhead" tone="muted">
            {props.subtitle}
          </DesignText>
        )}
      </View>
      {props.value !== undefined && (
        <View
          style={{
            flexShrink: 0,
            maxWidth: stacked() ? "100%" : "46%",
            alignItems: stacked() ? "flex-start" : "flex-end",
          }}
        >
          <DesignText
            variant="body"
            tone={props.valueTone}
            numeric
            accessibilityLabel={props.valueAccessibilityLabel ?? props.value}
          >
            {props.value}
          </DesignText>
        </View>
      )}
    </View>
  );
}

/** A compact pill switch on NSH's Tabs: a sunken track holding a raised
 * pill under the chosen option, for two or three short choices. */
export function PillSwitch<T extends string>(props: {
  label: string;
  options: readonly { value: T; label: string; accessibilityLabel?: string }[];
  selected: T;
  onChange: (value: T) => void;
  idPrefix: string;
  stretch?: boolean;
}) {
  const p = palette();
  return (
    <Tabs_
      orientation="horizontal"
      accessibilityLabel={props.label}
      style={{
        flexDirection: "row",
        padding: 2,
        borderRadius: 16,
        backgroundColor: p().well,
        alignSelf: props.stretch ? "stretch" : "center",
      }}
      indicatorStyle={{
        top: 2,
        bottom: 2,
        borderRadius: 14,
        backgroundColor: p().surface,
      }}
    >
      {props.options.map((option) => (
        <Tab
          testID={`extension-action-${props.idPrefix}-${option.value}`}
          accessibilityLabel={option.accessibilityLabel ?? `${props.label}: ${option.label}`}
          selected={option.value === props.selected}
          onPress={() => {
            if (option.value !== props.selected) {
              selectionHaptic();
              props.onChange(option.value);
            }
          }}
          hitSlop={4}
          style={{
            flex: props.stretch ? 1 : undefined,
            minWidth: 48,
            minHeight: 40,
            paddingHorizontal: props.stretch ? 2 : 12,
            alignItems: "center",
            justifyContent: "center",
            backgroundColor: "transparent",
          }}
        >
          <DesignText
            variant="callout"
            fit
            tone={option.value === props.selected ? "accent" : "muted"}
          >
            {option.label}
          </DesignText>
        </Tab>
      ))}
    </Tabs_>
  );
}

/** Exclusive choices on NSH's own `Tabs`: the same row as the native
 * segmented control (centered semibold labels, accent ink when selected, a
 * hairline track and a 2 pt underline that slides between tabs), with the
 * list's arrow-key navigation and selected-tab semantics. `alignment: "start"`
 * leads each label and its underline from the tab's leading edge. */
export function Tabs<T extends string>(props: {
  options: readonly TabOption<T>[];
  selected: T;
  onChange: (value: T) => void;
  label?: string;
  alignment?: "start" | "center";
}) {
  const p = palette();
  const start = () => props.alignment === "start";
  // Keep the labels on one baseline instead of shrinking only the longest tab.
  const compactLabels = () =>
    windowSize().width / fontScale() < props.options.length * 64 &&
    props.options.some((item) => item.label.length >= 5);
  // Margins resolve against the whole row: a third of a tab on each side
  // centered, or the trailing two thirds when labels lead.
  const inset = () => 100 / (3 * Math.max(1, props.options.length));
  return (
    <Tabs_
      orientation="horizontal"
      accessibilityLabel={props.label}
      style={{
        flexDirection: "row",
        alignItems: "stretch",
        borderBottomWidth: 0.5,
        borderColor: p().line,
      }}
      indicatorStyle={{
        bottom: 0,
        height: 2,
        borderRadius: 1,
        marginLeft: start() ? 0 : `${inset()}%`,
        marginRight: `${start() ? 2 * inset() : inset()}%`,
        backgroundColor: p().accent,
      }}
    >
      {props.options.map((option) => (
        <Tab
          testID={option.testID ?? `extension-action-${option.id ?? option.value}`}
          accessibilityLabel={
            option.accessibilityLabel ??
            (props.label ? `${props.label}: ${option.label}` : option.label)
          }
          disabled={option.disabled}
          selected={option.value === props.selected}
          onPress={() => {
            if (option.value !== props.selected) {
              selectionHaptic();
              props.onChange(option.value);
            }
          }}
          activeStyle={{ opacity: 0.72 }}
          style={{
            flex: 1,
            minWidth: 0,
            minHeight: p().touch,
            alignItems: start() ? "flex-start" : "center",
            justifyContent: "center",
            gap: 2,
            paddingVertical: 8,
            backgroundColor: "transparent",
          }}
        >
          <DesignText
            variant={compactLabels() ? "subhead" : "callout"}
            fit={option.label.length <= 6}
            tone={option.disabled ? "faint" : option.value === props.selected ? "accent" : "muted"}
          >
            {option.label}
          </DesignText>
          {option.detail && (
            <DesignText variant="caption" tone="muted">
              {option.detail}
            </DesignText>
          )}
        </Tab>
      ))}
    </Tabs_>
  );
}

function selectionHaptic() {
  try {
    Haptics.selection();
  } catch {
    // Desktop previews and headless tests have no haptic engine.
  }
}

/** Stable content owner: parameter edits preserve the mounted result subtree
 * while the next authorized projection loads. The callback receives a reactive
 * accessor, not a snapshot that recreates the whole subtree on every update. */
export function QueryContent<T>(props: {
  query: QueryResource<T>;
  render: (value: Accessor<T>) => JSX.Element;
}) {
  const ready = computed(() => props.query.display() !== undefined);
  return (
    <View style={{ gap: 4 }}>
      <If when={ready()}>{props.render(() => props.query.display() as T)}</If>
      <ResourceState resource={props.query} />
    </View>
  );
}

export function ResourceState<T>(props: { resource: QueryResource<T> }) {
  return (
    <>
      <If when={!!props.resource.error()}>
        <View style={{ gap: 4 }}>
          <Note error>{props.resource.error()}</Note>
          <Action label={tr("重试")} run={props.resource.retry} />
        </View>
      </If>
      <If when={props.resource.loading() && props.resource.display() === undefined}>
        <Note>{tr("正在读取…")}</Note>
      </If>
    </>
  );
}

/** One scroll owner for every extension list. Native cells are recycled by
 * the shell's viewport; the resource remains responsible for authorized reads. */
export function ContinuousList<T>(props: {
  items: readonly T[];
  keyExtractor: (item: T, index: number) => string;
  children: (item: Accessor<T>, index: Accessor<number>) => JSX.Element;
  resource?: Pick<
    InfiniteQueryResource<unknown>,
    "loading" | "error" | "hasMore" | "loadMore" | "retry"
  >;
  autoLoad?: boolean;
  estimatedItemSize?: number;
  stickyHeaderIndices?: number[];
  stickyHeaderOffset?: number;
  ref?: ListRef | ((node: ListRef) => void);
  testID?: string;
  empty?: JSX.Element;
  endLabel?: string;
  endContent?: JSX.Element;
  moreLabel?: string;
  loadingLabel?: string;
}) {
  const resource = () => props.resource;
  const id = (suffix: string) => (props.testID ? `${props.testID}-${suffix}` : undefined);
  return (
    <View style={{ gap: 4 }}>
      <List<T>
        viewport="parent"
        testID={props.testID}
        ref={props.ref}
        each={props.items}
        keyExtractor={props.keyExtractor}
        estimatedItemSize={props.estimatedItemSize ?? 60}
        stickyHeaderIndices={props.stickyHeaderIndices}
        stickyHeaderOffset={props.stickyHeaderOffset}
        loadMoreThreshold={1}
        onLoadMore={
          props.autoLoad !== false && resource() ? () => resource()?.loadMore() : undefined
        }
      >
        {(item, index) => props.children(item, index)}
      </List>
      {() => {
        const state = resource();
        if (state?.error()) {
          return (
            <View style={{ gap: 4, alignItems: "center" }}>
              <Note error>{state.error()}</Note>
              <Action label={tr("重试")} id={id("retry")} run={state.retry} />
            </View>
          );
        }
        if (state?.loading()) {
          return (
            <Note>
              {props.items.length ? (props.loadingLabel ?? tr("正在加载…")) : tr("正在读取…")}
            </Note>
          );
        }
        if (!props.items.length) {
          return props.empty;
        }
        if (state?.hasMore()) {
          return (
            <View style={{ alignItems: "center" }}>
              <Action
                label={props.moreLabel ?? tr("加载更多")}
                id={id("more")}
                size="compact"
                run={state.loadMore}
              />
            </View>
          );
        }
        return props.endContent ?? (props.endLabel ? <Footnote>{props.endLabel}</Footnote> : null);
      }}
    </View>
  );
}

/** Keep metadata and list cells mounted while an accepted prefix is refreshed;
 * list-level feedback is rendered alongside the rows, not above the page. */
export function InfiniteContent<T>(props: {
  query: InfiniteQueryResource<T>;
  render: (value: Accessor<T>) => JSX.Element;
}) {
  const ready = computed(() => props.query.first() !== undefined);
  return (
    <View style={{ gap: 4 }}>
      <If when={ready()}>{props.render(() => props.query.first() as T)}</If>
      <If when={!ready() && !!props.query.error()}>
        <Note error>{props.query.error()}</Note>
        <Action label={tr("重试")} run={props.query.retry} />
      </If>
      <If when={!ready() && props.query.loading()}>
        <Note>{tr("正在读取…")}</Note>
      </If>
    </View>
  );
}
