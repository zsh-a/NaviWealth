import { fontScale, View, windowSize } from "nsh";
import type { JSX } from "nsh/types";
import { type TextRole, textStyle } from "../ui/primitives";

/** A chart's gesture surface must not follow the size of the selected value.
 * Base the line box on the requested type, not the smaller type used to fit a
 * long amount. Callers choose the row count from the layout, never the cursor. */
export function ReadoutSlot(props: { variant: TextRole; lines?: number; children?: JSX.Element }) {
  return (
    <View
      style={{
        height:
          Math.ceil(Number(textStyle(props.variant).lineHeight) * fontScale()) * (props.lines ?? 1),
        justifyContent: "center",
        minWidth: 0,
      }}
    >
      {props.children}
    </View>
  );
}

export function narrowReadout() {
  return windowSize().width / fontScale() < 360;
}
