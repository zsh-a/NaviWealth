import {
  fontScale,
  type JSX,
  Keyboard,
  keyboardFrame,
  Scroll,
  safeArea,
  signal,
  View,
  windowSize,
} from "nsh";
import { AlertDialog, Button, Sheet } from "nsh/base";
import { Hairline } from "./layout";
import { pressed } from "./motion";
import { DesignIcon, DesignText, palette } from "./primitives";

/** Use the same exit for the close button, system Back, backdrop and swipe. */
export function useDraftExit(options: {
  dirty: () => boolean;
  busy: () => boolean;
  close: () => void;
  title: string;
  keep: string;
  discard: string;
}) {
  const asking = signal(false);
  const blocked = () => options.busy() || asking();
  async function cancel() {
    if (blocked()) {
      return;
    }
    Keyboard.dismiss();
    if (options.dirty()) {
      asking.set(true);
      try {
        const answer = await AlertDialog.show({
          title: options.title,
          actions: [
            { id: "keep", role: "cancel", label: options.keep },
            { id: "discard", role: "destructive", label: options.discard },
          ],
        });
        if (answer.action !== "discard") {
          return;
        }
      } finally {
        asking.set(false);
      }
    }
    options.close();
  }
  return { blocked, cancel };
}

export function TaskSheet(props: {
  open: boolean;
  id: string;
  title: string;
  closeLabel: string;
  mode: "compact" | "detail" | "editor";
  /** Optional in-place navigation, e.g. a calendar with previous/next controls. */
  heading?: JSX.Element;
  /** A nested step uses the leading Back control instead of closing the form. */
  step?: boolean;
  onBack?: () => void;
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
  const tight = () => keyboardFrame().height > safeArea().bottom && limit() / fontScale() < 460;
  return (
    <Sheet
      open={props.open}
      accessibilityLabel={props.title}
      onOpenChange={({ open, reason }) => {
        if (!open) {
          if (reason === "cancel" && props.onBack) {
            props.onBack();
          } else {
            props.close();
          }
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
              paddingTop: tight() ? 4 : 8,
              paddingBottom: safeArea().bottom + (tight() ? 6 : 12),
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
          paddingTop: tight() ? 0 : 4,
          paddingBottom: tight() ? 4 : 8,
          gap: 12,
          flexDirection: props.step ? "row-reverse" : "row",
          alignItems: "center",
        }}
      >
        <View style={{ flex: 1, minWidth: 0 }}>
          {props.heading ?? <DesignText variant="title">{props.title}</DesignText>}
        </View>
        <Button
          testID={`extension-action-close-${props.id}`}
          accessibilityLabel={props.closeLabel}
          hitSlop={(p().touch - 32) / 2}
          onPress={props.close}
          activeStyle={pressed("icon")}
          style={{
            width: 32,
            height: 32,
            flexShrink: 0,
            alignItems: "center",
            justifyContent: "center",
            borderWidth: 0.5,
            borderColor: p().line,
            borderRadius: 16,
          }}
        >
          <DesignIcon icon={props.step ? "back" : "close"} size={17} />
        </Button>
      </View>
      <Hairline />
      <Scroll
        testID={props.id}
        keyboardShouldPersistTaps="handled"
        keyboardDismissMode="interactive"
        style={compact() ? { flexShrink: 1, minHeight: 0 } : { flex: 1 }}
        contentStyle={{
          paddingHorizontal: p().gutter,
          paddingTop: tight() ? 8 : 12,
          paddingBottom: props.footer ? (tight() ? 8 : 12) : safeArea().bottom + 20,
          gap: 12,
        }}
      >
        {props.children}
      </Scroll>
    </Sheet>
  );
}
