import { View } from "nsh";
import { Input } from "nsh/base";
import { DesignText, palette, textStyle } from "./primitives";

/** A single native-style baseline, including the unit. Text areas and search
 * controls retain their own surfaces. */
export function LineInput(props: {
  testID?: string;
  label: string;
  placeholder: string;
  value: string;
  maxLength: number;
  numeric?: boolean;
  unit?: string;
  onChange: (value: string) => void;
}) {
  const p = palette();
  return (
    <View
      style={{
        flexDirection: "row",
        alignItems: "center",
        minHeight: 52,
        borderBottomWidth: 1,
        borderColor: p().lineStrong,
      }}
      focusWithinStyle={{ borderColor: p().accent }}
    >
      <Input
        testID={props.testID}
        accessibilityLabel={props.label}
        placeholder={props.placeholder}
        maxLength={props.maxLength}
        keyboardType={props.numeric ? "decimal-pad" : "default"}
        value={props.value}
        onChange={(event) => props.onChange(event.value)}
        style={{
          ...textStyle("body"),
          flex: 1,
          minWidth: 0,
          minHeight: 50,
          paddingHorizontal: 0,
          backgroundColor: "transparent",
          color: p().ink,
          placeholderColor: p().muted,
          caretColor: p().accentInk,
          ...(props.numeric
            ? { textAlign: "right" as const, fontVariant: ["tabular-nums" as const] }
            : {}),
        }}
      />
      {props.unit && (
        <DesignText tone="muted" variant="callout">
          {props.unit}
        </DesignText>
      )}
    </View>
  );
}
