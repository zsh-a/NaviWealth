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
