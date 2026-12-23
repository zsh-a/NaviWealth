import { View } from "nsh";

export function horizontalDrag(dx: number, dy: number, held = false) {
  return Math.abs(dx) > 4 && (held || Math.abs(dx) > Math.abs(dy) * 1.5);
}

export function InspectionLayer(props: { testID: string; onInspect: (fraction: number) => void }) {
  let width = 0;
  function inspect(x: number) {
    if (width > 0) {
      props.onInspect(Math.max(0, Math.min(1, x / width)));
    }
  }
  return (
    <View
      testID={props.testID}
      focusable={false}
      style={{ position: "absolute", top: 0, bottom: 0, left: 0, right: 0 }}
      onLayout={(e) => {
        width = e.bounds.size.width;
      }}
      onPress={(e) => inspect(e.position.x)}
      onLongPress={(e) => inspect(e.position.x)}
      onMoveShouldSetResponder={(_, g) => g.numberActiveTouches === 1 && horizontalDrag(g.dx, g.dy)}
      onResponderGrant={(e) => {
        inspect(e.locationX);
        return true;
      }}
      onResponderMove={(e) => inspect(e.locationX)}
      onResponderRelease={(e) => inspect(e.locationX)}
    />
  );
}
