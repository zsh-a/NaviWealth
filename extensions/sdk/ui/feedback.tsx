import { createAnimatedValue, effect, reduceMotion, View } from "nsh";
import { duration } from "./motion";
import { DesignIcon, DesignText, palette, type TextRole } from "./primitives";

// Animate a single exact, accessible value. No interpolated money or JS frame loop.
export function rollingMotion(key: () => string | null | undefined) {
  const offset = createAnimatedValue(0);
  let previous: string | null | undefined;
  effect(() => {
    const next = key();
    if (reduceMotion()) {
      offset.set(0);
    } else if (previous != null && next != null && next !== previous) {
      offset.set(9);
      void offset.timing(0, { duration: duration("chart"), easing: "easeOut" });
    }
    previous = next;
  });
  return {
    transform: [{ translateY: offset }],
    opacity: offset.interpolate({ inputRange: [0, 9], outputRange: [1, 0.28] }),
  };
}

export function ProgressTrack(props: { ratio: number; over?: boolean; label: string }) {
  const p = palette();
  return (
    <View
      accessibilityLabel={props.label}
      style={{ height: 4, borderRadius: 2, backgroundColor: p().track, overflow: "hidden" }}
    >
      <View
        style={{
          height: 4,
          width: "100%",
          clipPath: `inset(0 ${100 - Math.max(0, Math.min(100, props.ratio * 100))}% 0 0 round 2px)`,
          transitionProperty: "clip-path",
          transitionDuration: duration("chart"),
          transitionTimingFunction: "ease-out",
          backgroundColor: props.over ? p().caution : p().accent,
          borderRadius: 2,
        }}
      />
    </View>
  );
}

export function TaskStatus(props: {
  testID?: string;
  label: string;
  variant?: TextRole;
  state: "idle" | "running" | "success" | "error";
  progress?: { completed: number; total: number } | null;
}) {
  return (
    <View style={{ gap: 6 }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 6 }}>
        <If when={props.state === "success"}>
          <DesignIcon icon="check" size={15} tone="accent" />
        </If>
        <View style={{ flexShrink: 1 }}>
          <DesignText
            testID={props.testID}
            variant={props.variant ?? "callout"}
            tone={
              props.state === "error"
                ? "danger"
                : props.state === "running"
                  ? "accent"
                  : props.variant === "caption"
                    ? "muted"
                    : "ink"
            }
          >
            {props.label}
          </DesignText>
        </View>
      </View>
      <If when={props.state === "running" && (props.progress?.total ?? 0) > 1}>
        <ProgressTrack
          label={props.label}
          ratio={(props.progress?.completed ?? 0) / Math.max(1, props.progress?.total ?? 1)}
        />
      </If>
    </View>
  );
}
