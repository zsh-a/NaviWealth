import { DesignDateField } from "naviwealth/native";
import { colorScheme, fontScale, signal, Text, View, windowSize } from "nsh";
import { Button, Menu, MenuItem } from "nsh/base";
import type { JSX } from "nsh/types";
import { tr } from "../copy";
import { impactHaptic, selectionHaptic } from "./haptics";
import { Surface } from "./layout";
import { duration, pressed } from "./motion";
import {
  type ActionSize,
  DesignIcon,
  DesignText,
  type IconName,
  palette,
  type Tone,
  textStyle,
  toneColor,
  type Variant,
} from "./primitives";

type Press = {
  run: () => void;
  disabled?: boolean;
  /** Explicit selection for toggles and steppers; none if the handler reports the result. */
  feedback?: "selection" | "none";
};

function press(props: Press, primary: boolean, selected?: boolean) {
  if (props.disabled) {
    return;
  }
  if (props.feedback !== "none") {
    if (props.feedback === "selection" || selected === false) {
      selectionHaptic();
    } else if (primary && selected === undefined) {
      impactHaptic();
    }
  }
  props.run();
}

export type ActionVariant = Variant | "link" | "inline";

export function actionTone(variant: ActionVariant): Tone {
  if (variant === "quiet") {
    return "muted";
  }
  if (variant === "primary") {
    return "onAction";
  }
  return variant === "ghost" || variant === "glass" ? "ink" : "accent";
}

type ActionProps = Press & {
  label: string;
  accessibilityLabel?: string;
  id?: string;
  selected?: boolean;
  primary?: boolean;
  variant?: ActionVariant;
  size?: ActionSize;
  leading?: JSX.Element;
};
export function Action(props: ActionProps) {
  const p = palette();
  const selectedChip = () =>
    props.variant === undefined && !props.primary && props.selected === true;
  const variant = (): ActionVariant =>
    props.variant ?? (props.primary ? "primary" : props.selected ? "tonal" : "ghost");
  const textOnly = () => variant() === "inline" || variant() === "link" || variant() === "quiet";
  const size = (): ActionSize =>
    props.size ?? (selectedChip() || textOnly() ? "compact" : "regular");
  const textRole = () => (size() === "compact" ? "subhead" : "callout");
  const textTone = (): Tone => {
    if (props.disabled) {
      return "faint";
    }
    return actionTone(variant());
  };
  const pillHeight = () => {
    const v = variant();
    if (size() === "compact") {
      return v === "primary" ? 34 : 32;
    }
    return v === "primary" ? 50 : v === "ghost" || textOnly() ? 38 : 44;
  };
  const pillPaddingX = () => {
    const v = variant();
    if (textOnly()) {
      return 0;
    }
    if (v === "ghost") {
      return size() === "compact" ? 8 : 12;
    }
    return size() === "compact" ? 12 : 16;
  };
  const pillBackground = () => {
    const v = variant();
    if (props.disabled) {
      return v === "ghost" || textOnly() ? "transparent" : p().well;
    }
    if (v === "tonal") {
      return p().accentSoft;
    }
    if (v === "primary") {
      return p().action;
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
        borderRadius: 999,
        backgroundColor: variant() === "glass" ? "transparent" : pillBackground(),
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
      {variant() === "link" && <DesignIcon icon="chevron" size={14} tone={textTone()} />}
    </View>
  );
  return (
    <Button
      testID={props.id ? `extension-action-${props.id}` : undefined}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      disabled={props.disabled}
      onPress={() => press(props, variant() === "primary", props.selected)}
      style={{
        minHeight: p().touch,
        minWidth: textOnly() ? p().touch : undefined,
        justifyContent: "center",
        backgroundColor: "transparent",
        transitionProperty: "transform",
        transitionDuration: duration("press"),
      }}
      activeStyle={textOnly() ? { opacity: 0.6 } : pressed("button")}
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

export function IconAction(
  props: Press & {
    icon: IconName;
    label: string;
    id?: string;
    variant?: Variant | "contrast";
  },
) {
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
      onPress={() => press(props, props.variant === "primary")}
      activeStyle={pressed("icon")}
      style={{
        transitionProperty: "transform",
        transitionDuration: duration("press"),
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

/** Occasional tools behind one corner icon, listed beside it. */
export function IconMenu(props: {
  icon: IconName;
  label: string;
  id: string;
  items: { label: string; id: string; icon?: IconName; run: () => void; disabled?: boolean }[];
}) {
  const p = palette();
  return (
    <Menu
      accessibilityLabel={props.label}
      presentation="popover"
      align="end"
      offset={6}
      margin={12}
      popupStyle={{
        minWidth: 208,
        maxWidth: windowSize().width - 24,
        padding: 6,
        borderRadius: 18,
        borderWidth: 0.5,
        borderColor: p().lineStrong,
        backgroundColor: colorScheme() === "dark" ? p().surface2 : p().surface,
        boxShadow: "0 8px 28px rgba(0,0,0,0.18)",
      }}
      trigger={
        <View
          testID={`extension-action-${props.id}`}
          style={{
            width: p().touch,
            height: p().touch,
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <DesignIcon icon={props.icon} size={22} />
        </View>
      }
    >
      {props.items.map((item) => (
        <MenuItem
          testID={`extension-action-${item.id}`}
          accessibilityLabel={item.label}
          disabled={item.disabled}
          onSelect={item.run}
          activeStyle={pressed("row")}
          style={{
            minHeight: p().touch,
            flexDirection: "row",
            alignItems: "center",
            gap: 12,
            paddingHorizontal: 12,
          }}
        >
          {item.icon && <DesignIcon icon={item.icon} size={18} tone="muted" />}
          <View style={{ flexShrink: 1 }}>
            <DesignText variant="body">{item.label}</DesignText>
          </View>
        </MenuItem>
      ))}
    </Menu>
  );
}

// Let a long amount or localized state take the full line instead of
// breaking a currency or unit inside the trailing 46% column.
function stackValue(value?: string, detail?: string, measured?: number) {
  if (!value && !detail) {
    return false;
  }
  const columns = (s = "") => s.replace(/[\u2e80-\uffff]/g, "xx").length;
  // The detail is set in the smaller caption size.
  const width = Math.max(columns(value) * 9, columns(detail) * 7.2);
  const room = measured || windowSize().width - 76;
  return fontScale() > 1.2 || width * fontScale() > room * 0.46;
}

/** Shared compact list anatomy: one touch target, optional identity, description and trailing evidence. */
export function ActionRow(props: {
  label: string;
  sharedTitle?: string;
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
  const width = signal(0);
  const large = () => stackValue(props.value, props.valueDetail, width());
  return (
    <Button
      testID={props.id ? `extension-action-${props.id}` : undefined}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      onPress={props.run}
      disabled={props.disabled}
      activeStyle={pressed("row")}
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
        onLayout={(e) => width.set(e.bounds.size.width)}
        style={{
          flex: 1,
          minWidth: 0,
          gap: large() ? 5 : 10,
          flexDirection: large() ? "column" : "row",
          alignItems: large() ? "stretch" : "center",
        }}
      >
        <View style={{ flex: large() ? undefined : 1, minWidth: 0, gap: 2 }}>
          <View sharedBounds={props.sharedTitle}>
            <DesignText variant="body" tone={props.disabled ? "muted" : "ink"}>
              {props.label}
            </DesignText>
          </View>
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
              alignItems: "flex-end",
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
      <Each
        of={props.items.map((row, index) => ({ row, key: row.id ?? `row:${index}` }))}
        key={(entry) => entry.key}
      >
        {(entry, index) => {
          const item = () => entry().row;
          return (
            <View
              style={{
                borderTopWidth: index() === 0 && !props.topHairline ? 0 : 0.5,
                borderColor: p().line,
              }}
            >
              {item().onPress ? (
                <ActionRow
                  label={item().title}
                  subtitle={item().sub}
                  value={item().value}
                  valueTone={item().valueTone}
                  accessibilityLabel={item().accessibilityLabel}
                  id={item().id}
                  run={() => item().onPress?.()}
                />
              ) : (
                <InfoRow
                  label={item().title}
                  subtitle={item().sub}
                  value={item().value}
                  valueTone={item().valueTone}
                  accessibilityLabel={
                    item().accessibilityLabel ??
                    [item().title, item().value].filter(Boolean).join(", ")
                  }
                />
              )}
            </View>
          );
        }}
      </Each>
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
      onPress={() => {
        if (!props.selected) {
          selectionHaptic();
        }
        props.onPress();
      }}
      activeStyle={pressed("row")}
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
