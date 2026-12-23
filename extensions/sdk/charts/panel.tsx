import { View } from "nsh";
import type { JSX } from "nsh/types";

/** Keep controls outside the hit area. ReadoutSlot reserves each changing line. */
export function ChartPanel(props: {
  testID?: string;
  gap?: number;
  readout?: JSX.Element;
  children?: JSX.Element;
  toolbar?: JSX.Element;
}) {
  return (
    <View testID={props.testID} style={{ gap: props.gap ?? 10 }}>
      {props.readout}
      {props.children}
      {props.toolbar}
    </View>
  );
}

export function ChartSurface(props: {
  testID?: string;
  height: number;
  onWidth?: (width: number) => void;
  children?: JSX.Element;
}) {
  return (
    <View
      testID={props.testID}
      style={{ height: props.height, position: "relative" }}
      onLayout={(e) => props.onWidth?.(e.bounds.size.width)}
    >
      {props.children}
    </View>
  );
}

export const chartStroke = { grid: 0.5, line: 2, cursor: 1 };
