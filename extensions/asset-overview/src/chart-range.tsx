import { DesignText, duration, palette, pressed, selectionHaptic } from "naviwealth-sdk/ui";
import { signal, View } from "nsh";
import { Button } from "nsh/base";

/** Equal tap areas with a smaller moving selection behind the labels. */
export function ChartRange<T extends string>(props: {
  controlKey: string;
  label: string;
  value: string;
  options: readonly { value: T; label: string; shortLabel?: string }[];
  onChange: (value: T) => void;
}) {
  const p = palette();
  const width = signal(0);
  const slot = () => width() / props.options.length;
  const index = () => props.options.findIndex((item) => item.value === props.value);
  const marker = () => Math.min(68, slot() - 4);
  return (
    <View
      testID={`extension-control-${props.controlKey}`}
      onLayout={(event) => width.set(event.bounds.size.width)}
      style={{ flexDirection: "row", alignItems: "center", position: "relative", minHeight: 48 }}
    >
      <If when={index() >= 0 && marker() > 0}>
        <View
          accessibilityElementsHidden
          style={{
            position: "absolute",
            pointerEvents: "none",
            left: 0,
            width: marker(),
            height: 30,
            borderRadius: 9,
            backgroundColor: p().accentSoft,
            transform: [{ translateX: slot() * (index() + 0.5) - marker() / 2 }],
            transitionProperty: "transform",
            transitionDuration: duration("chart"),
          }}
        />
      </If>
      {props.options.map((item) => {
        const selected = () => item.value === props.value;
        return (
          <Button
            testID={`extension-control-${props.controlKey}-${item.value}`}
            accessibilityLabel={`${props.label}: ${item.label}`}
            accessibilityState={{ selected: selected() }}
            onPress={() => {
              if (!selected()) {
                selectionHaptic();
                props.onChange(item.value);
              }
            }}
            activeStyle={pressed("row")}
            style={{
              flex: 1,
              minWidth: 0,
              minHeight: 48,
              alignItems: "center",
              justifyContent: "center",
              backgroundColor: "transparent",
            }}
          >
            <DesignText variant="label" tone={selected() ? "accent" : "muted"} fit>
              {item.shortLabel ?? item.label}
            </DesignText>
          </Button>
        );
      })}
    </View>
  );
}
