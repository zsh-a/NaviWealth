import { DesignSegments } from "naviwealth/native";
import { computed, linkedSignal } from "nsh";
import { Haptics } from "nsh/mobile";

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
  return (
    <DesignSegments
      label={props.label}
      compact={!!props.compact}
      selected={props.options.findIndex((o) => o.value === props.selected)}
      options={props.options.map((option) => ({
        label: option.label,
        detail: option.detail,
        target: option.testID ?? `extension-action-${option.id ?? option.value}`,
        hint:
          option.accessibilityLabel ??
          (props.label ? `${props.label}: ${option.label}` : option.label),
        disabled: !!option.disabled,
      }))}
      onChange={({ index }) => {
        const option = props.options[index];
        if (option && !option.disabled && option.value !== props.selected) {
          props.onChange(option.value);
        }
      }}
    />
  );
}

export function selectionHaptic() {
  try {
    Haptics.selection();
  } catch {
    // Desktop previews and headless tests have no haptic engine.
  }
}

/** Keep a local cursor across refreshes of the same displayed series. A deep
 * link seeds only the first series, even if the data arrives after mount. */
export function seriesSelection<T>(key: () => string | undefined, reset: T, initial = reset) {
  const series = computed(key);
  return linkedSignal(() => {
    const value = initial;
    if (series() !== undefined) {
      initial = reset;
    }
    return value;
  });
}
