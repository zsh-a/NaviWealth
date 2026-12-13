import { fontScale, windowSize } from "nsh";
import { Tab, Tabs as Tabs_ } from "nsh/base";
import { Haptics } from "nsh/mobile";
import { DesignText, palette } from "./primitives";

type TabOption<T extends string> = {
  value: T;
  label: string;
  detail?: string;
  id?: string;
  testID?: string;
  accessibilityLabel?: string;
  disabled?: boolean;
};
/** A tonal selection moving along a single quiet track. */
export function PillSwitch<T extends string>(props: {
  label: string;
  options: readonly { value: T; label: string; accessibilityLabel?: string }[];
  selected: T;
  onChange: (value: T) => void;
  idPrefix: string;
  stretch?: boolean;
}) {
  return (
    <Tabs
      options={props.options.map((o) => ({ ...o, id: `${props.idPrefix}-${o.value}` }))}
      label={props.label}
      selected={props.selected}
      onChange={props.onChange}
      compact={!props.stretch}
    />
  );
}

/** Both dense switches and full-width filters use one native sliding lens. */
export function Tabs<T extends string>(props: {
  options: readonly TabOption<T>[];
  selected: T;
  onChange: (value: T) => void;
  label?: string;
  compact?: boolean;
}) {
  const p = palette();

  // Keep the labels on one baseline instead of shrinking only the longest tab.
  const compactLabels = () =>
    windowSize().width / fontScale() < props.options.length * 64 &&
    props.options.some((item) => item.label.length >= 5);
  return (
    <Tabs_
      orientation="horizontal"
      accessibilityLabel={props.label}
      style={{
        flexDirection: "row",
        alignSelf: props.compact ? "center" : "stretch",
        backgroundColor: p().well,
        borderRadius: 999,
      }}
      indicatorStyle={{
        top: 3,
        bottom: 3,
        marginHorizontal: 3,
        borderRadius: 999,
        backgroundColor: p().lens,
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
            flex: props.compact ? undefined : 1,
            minWidth: props.compact ? p().touch : 0,
            paddingHorizontal: props.compact ? 10 : 2,
            minHeight: p().touch,
            alignItems: "center",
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

export function selectionHaptic() {
  try {
    Haptics.selection();
  } catch {
    // Desktop previews and headless tests have no haptic engine.
  }
}
