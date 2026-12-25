import { type JSX, keyboardFrame, Scroll, safeArea, View, windowSize } from "nsh";
import { Sheet } from "nsh/base";
import { IconAction } from "./actions";
import { Hairline } from "./layout";
import { DesignText, palette } from "./primitives";

export function TaskSheet(props: {
  open: boolean;
  id: string;
  title: string;
  closeLabel: string;
  mode: "compact" | "detail" | "editor";
  close: () => void;
  children?: JSX.Element;
  footer?: JSX.Element;
}) {
  const p = palette();
  // NSH lifts the surface; constrain its body only by the remaining viewport.
  const compact = () => props.mode === "compact";
  const limit = () => {
    const { height } = windowSize();
    const inset = safeArea();
    const lift = Math.max(0, keyboardFrame().height - inset.bottom);
    return Math.min(height * 0.76, Math.max(0, height - inset.top - lift - 4));
  };
  return (
    <Sheet
      open={props.open}
      accessibilityLabel={props.title}
      onOpenChange={({ open }) => {
        if (!open) {
          props.close();
        }
      }}
      closeOnSwipe
      detents={compact() ? undefined : props.mode === "detail" ? ["medium", "large"] : ["large"]}
      grabber
      grabberContent={
        <View style={{ width: 36, height: 4, borderRadius: 2, backgroundColor: p().lineStrong }} />
      }
      grabberStyle={{ height: 20, alignItems: "center", justifyContent: "center" }}
      backdropStyle={{ backgroundColor: "#00000055" }}
      popupStyle={{
        maxHeight: compact() ? limit() : undefined,
        backgroundColor: p().surface,
        borderTopLeftRadius: p().sheetRadius,
        borderTopRightRadius: p().sheetRadius,
      }}
      footer={
        props.footer ? (
          <View
            style={{
              paddingHorizontal: p().gutter,
              paddingTop: 8,
              paddingBottom: safeArea().bottom + 12,
            }}
          >
            {props.footer}
          </View>
        ) : undefined
      }
    >
      <View
        style={{
          flexShrink: 0,
          paddingHorizontal: p().gutter,
          paddingBottom: 6,
          flexDirection: "row",
          alignItems: "center",
        }}
      >
        <View style={{ flex: 1 }}>
          <DesignText variant="title">{props.title}</DesignText>
        </View>
        <IconAction
          icon="close"
          label={props.closeLabel}
          id={`close-${props.id}`}
          run={props.close}
        />
      </View>
      <Hairline />
      <Scroll
        testID={props.id}
        style={compact() ? { flexShrink: 1, minHeight: 0 } : { flex: 1 }}
        contentStyle={{
          paddingHorizontal: p().gutter,
          paddingTop: 12,
          paddingBottom: props.footer ? 12 : safeArea().bottom + 20,
          gap: 12,
        }}
      >
        {props.children}
      </Scroll>
    </Sheet>
  );
}
