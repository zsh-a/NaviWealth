import { Design } from "naviwealth/native";
import {
  type AnimatedNode,
  computed,
  createAnimatedValue,
  effect,
  reduceMotion,
  signal,
  View,
  windowSize,
} from "nsh";
import { Button } from "nsh/base";
import type { JSX, ViewRef } from "nsh/types";
import { selectionHaptic, thresholdHaptic } from "./haptics";
import { pressed } from "./motion";
import { DesignIcon, type IconName, palette } from "./primitives";

export type SwipeAction = {
  id: string;
  label: string;
  icon: IconName;
  danger?: boolean;
  run: () => void;
};

const target = 48;
const spring = { stiffness: 820, damping: 56, mass: 1 };

/** The pan and all derived transforms run on the UI thread. Only the active
 * row mounts buttons. The parent owns the single committed selection. */
export function SwipeActions(props: {
  id: string;
  label: string;
  hint: string;
  actions: SwipeAction[];
  open: boolean;
  onChange: (open: boolean) => void;
  onPress?: () => void;
  children: (offset: AnimatedNode, counter: AnimatedNode, inset: () => number) => JSX.Element;
}) {
  const p = palette();
  const enabled = () => props.actions.length > 0;
  const width = computed(() => target * props.actions.length + 8);
  const x = createAnimatedValue(0);
  const offset = computed(() =>
    x.interpolate({
      inputRange: [-width() - 120, -width(), 0],
      outputRange: [-width() - 12, -width(), 0],
    }),
  );
  const counter = computed(() => offset().mul(-1));
  const visible = signal(false);
  let panel: ViewRef | undefined;
  let dragging = false;
  let handled = false;
  let ticked = false;
  let origin = 0;

  async function uncover(node: ViewRef) {
    const [layout, clearance] = await Promise.all([node.measure(), Design.dockClearance()]);
    if (!layout || node !== panel || !props.open) {
      return;
    }
    if (layout.pagePosition.y + layout.bounds.size.height > windowSize().height - clearance) {
      node.reveal({ vertical: "center", animated: !reduceMotion() });
    }
  }

  function settle(open: boolean) {
    const to = open ? -width() : 0;
    const motion = reduceMotion() ? x.timing(to, { duration: 0 }) : x.spring(to, spring);
    void motion.then(({ finished }) => {
      if (finished && !open && !dragging && !props.open) {
        panel = undefined;
        visible.set(false);
      }
    });
  }
  let previous = false;
  effect(() => {
    const open = props.open;
    if (open !== previous) {
      previous = open;
      settle(open);
      if (open && panel) {
        void uncover(panel);
      }
    }
  });

  const crossed = (dx: number) => (props.open ? dx : -dx) >= width() * 0.4;
  const toggle = () => {
    if (!ticked) {
      selectionHaptic();
    }
    props.onChange(!props.open);
  };
  return (
    <View
      style={{ overflow: "hidden" }}
      pan={enabled() ? { x } : undefined}
      panActivation={
        enabled()
          ? { activeOffsetX: 12, failOffsetY: 9, direction: props.open ? "right" : "left" }
          : undefined
      }
      onTouchStartCapture={(e) => {
        origin = e.pageX;
        handled = false;
        ticked = false;
      }}
      onTouchMoveCapture={(e) => {
        if (dragging && !ticked && crossed(e.pageX - origin)) {
          ticked = true;
          thresholdHaptic();
        }
      }}
      onPanStart={
        enabled()
          ? () => {
              handled = true;
              dragging = true;
              visible.set(true);
              if (!props.open) {
                props.onChange(false);
              }
            }
          : undefined
      }
      onPanEnd={
        enabled()
          ? (e) => {
              dragging = false;
              if (!e.cancelled && crossed(e.translation.x)) {
                toggle();
              } else {
                settle(props.open);
              }
            }
          : undefined
      }
    >
      <View
        accessible
        role="button"
        testID={props.id}
        accessibilityLabel={props.label}
        accessibilityState={{
          disabled: !props.onPress,
          expanded: enabled() ? props.open : undefined,
        }}
        accessibilityHint={enabled() ? props.hint : undefined}
        accessibilityActions={props.actions.map(({ id, label }) => ({ name: id, label }))}
        onAccessibilityAction={({ actionName }) =>
          props.actions.find((action) => action.id === actionName)?.run()
        }
        onLongPress={
          enabled()
            ? () => {
                if (!handled) {
                  handled = true;
                  visible.set(true);
                  toggle();
                }
              }
            : undefined
        }
        onPress={() => {
          // Android can still deliver the child's press after a drag or hold.
          if (handled) {
            return;
          }
          if (props.open) {
            toggle();
          } else {
            props.onPress?.();
          }
        }}
        activeStyle={{ backgroundColor: p().well }}
      >
        {props.children(offset(), counter(), () => (props.open ? width() : 0))}
      </View>
      {visible() && (
        <View
          ref={(node) => {
            panel = node;
          }}
          onLayout={() => {
            if (panel && props.open) {
              void uncover(panel);
            }
          }}
          testID={props.open ? "journal-actions" : undefined}
          accessibilityElementsHidden={!props.open}
          style={{
            position: "absolute",
            top: 3,
            right: 0,
            flexDirection: "row",
            pointerEvents: props.open ? "auto" : "none",
            opacity: x.interpolate({
              inputRange: [-width(), -width() * 0.4, 0],
              outputRange: [1, 0.72, 0],
            }),
            transform: [
              { translateX: offset().add(width()) },
              {
                scale: reduceMotion()
                  ? 1
                  : x.interpolate({ inputRange: [-width(), 0], outputRange: [1, 0.88] }),
              },
            ],
          }}
        >
          {props.actions.map((action) => (
            <Button
              testID={props.open ? action.id : undefined}
              accessibilityLabel={action.label}
              disabled={!props.open}
              onPress={action.run}
              activeStyle={pressed("icon")}
              style={{
                width: target,
                height: target,
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <View
                style={{
                  width: 40,
                  height: 40,
                  borderRadius: 20,
                  backgroundColor: action.danger ? p().dangerSoft : p().accentSoft,
                  alignItems: "center",
                  justifyContent: "center",
                }}
              >
                <DesignIcon
                  icon={action.icon}
                  size={19}
                  tone={action.danger ? "danger" : "accent"}
                />
              </View>
            </Button>
          ))}
        </View>
      )}
    </View>
  );
}
