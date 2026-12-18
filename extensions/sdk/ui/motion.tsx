import { effect, type JSX, reduceMotion, View } from "nsh";
import { Collapsible } from "nsh/base";
import type { ViewRef } from "nsh/types";
import { DesignIcon } from "./primitives";

const motion = { press: 90, control: 160, chart: 180, disclosure: 240 };

export function duration(kind: keyof typeof motion) {
  return reduceMotion() ? 0 : motion[kind];
}

/** Animate only the layout displaced by this group. A structural key keeps
 * first paint, scrolling, text input and value-only refreshes immediate. */
export function reflowOnChange(shape: () => string) {
  let node: ViewRef | undefined;
  let previous: string | undefined;
  effect(() => {
    const next = shape();
    if (previous !== undefined && next !== previous && !reduceMotion()) {
      node?.animateLayout({ type: "easeOut", duration: duration("control") });
    }
    previous = next;
  });
  return (view: ViewRef) => {
    node = view;
  };
}

export function pressed(kind: "row" | "card" | "button" | "icon") {
  if (kind === "row" || kind === "card") {
    return { opacity: kind === "row" ? 0.68 : 0.78 };
  }
  return {
    opacity: 0.78,
    transform: [{ scale: reduceMotion() ? 1 : kind === "button" ? 0.97 : 0.96 }],
  };
}

export function DisclosureChevron(props: { expanded?: boolean; size?: number }) {
  return (
    <View
      style={{
        transitionProperty: "transform",
        transitionDuration: duration("control"),
        transform: [
          { rotate: props.expanded === undefined ? "0deg" : props.expanded ? "-90deg" : "90deg" },
        ],
      }}
    >
      <DesignIcon icon="chevron" size={props.size ?? 16} tone="muted" />
    </View>
  );
}

// Critically damped. Let the native region measure and clip variable-height
// content, including the closing frames, without a JS animation loop.
const omega = (2 * Math.PI * 1000) / motion.disclosure;
const spring = { stiffness: omega ** 2, damping: 2 * omega, mass: 1 };

export function Reveal(props: {
  open: boolean;
  content: JSX.Element;
  children?: JSX.Element;
  gap?: number;
}) {
  return (
    <Collapsible
      open={props.open}
      reveal={!reduceMotion()}
      revealSpring={spring}
      content={<View style={{ paddingTop: props.gap ?? 0 }}>{props.content}</View>}
    >
      {props.children}
    </Collapsible>
  );
}
