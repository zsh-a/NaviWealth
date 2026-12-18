import { Design } from "naviwealth/native";
import { computed, fontScale, linkedSignal, reduceMotion, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { BackHandler } from "nsh/mobile";
import type { JSX, ViewRef } from "nsh/types";
import { kindNames, recordDisplayValues, recordSubtitle, recordValue } from "../format";
import { messages } from "../i18n";
import type { NaviExtension } from "../index";
import { Action, DesignText, palette, pressed, reflowOnChange, selectionHaptic } from "../ui";
import { en } from "./en";

const tr = messages("journal", en);
type JournalAction = "open" | "edit" | "delete";

/** One tray per page. Do not keep actions from a hidden or replaced result. */
export function useJournalActions(
  active: () => boolean,
  source: () => unknown,
  dispatch: (command: NaviExtension.Command) => void,
) {
  const tray = linkedSignal<NaviExtension.RecordRef | null>(() => {
    active();
    source();
    return null;
  });
  BackHandler.on("press", () => {
    if (!active() || !tray()) {
      return false;
    }
    tray.set(null);
    return true;
  });
  return {
    expanded: (row: NaviExtension.RecordRow) => tray() === row.record,
    toggle: (row: NaviExtension.RecordRow, open: boolean) => tray.set(open ? row.record : null),
    run: (row: NaviExtension.RecordRow, action: JournalAction) => {
      tray.set(null);
      dispatch({ type: "record-action", record: row.record, action });
    },
  };
}

export function JournalRow(props: {
  row: NaviExtension.RecordRow;
  id: string;
  last: boolean;
  actions: ReturnType<typeof useJournalActions>;
  inset?: number;
  children?: JSX.Element;
}) {
  const expanded = () => props.actions.expanded(props.row);
  const run = (action: JournalAction) => props.actions.run(props.row, action);
  let panel: ViewRef | undefined;
  async function revealPanel() {
    const node = panel;
    if (!node) {
      return;
    }
    const [layout, clearance] = await Promise.all([node.measure(), Design.dockClearance()]);
    if (!layout || node !== panel || !expanded()) {
      return;
    }
    const bottom = layout.pagePosition.y + layout.bounds.size.height;
    if (bottom > windowSize().height - clearance) {
      node.reveal({ vertical: "center", animated: !reduceMotion() });
    }
  }
  const allows = (action: "edit" | "delete") => props.row.actions.includes(action);
  const editable = () => allows("edit") || allows("delete");
  function toggle(open: boolean) {
    if (open !== expanded()) {
      selectionHaptic();
      props.actions.toggle(props.row, open);
    }
  }
  const settle = reflowOnChange(() => String(expanded()));
  let origin = 0;
  // Android may dispatch the child press after the parent claimed a swipe
  // or the row handled a hold. Only a fresh tap should open the record.
  let handled = false;
  return (
    <View
      ref={settle}
      onTouchStartCapture={(e) => {
        origin = e.pageX;
        handled = false;
      }}
      onMoveShouldSetResponder={(_, g) =>
        editable() &&
        g.numberActiveTouches === 1 &&
        (expanded() ? g.dx > 12 : g.dx < -12) &&
        Math.abs(g.dx) > 1.8 * Math.abs(g.dy)
      }
      onResponderGrant={() => {
        handled = true;
        return true;
      }}
      onResponderRelease={(e) => {
        const dx = e.pageX - origin;
        if (Math.abs(dx) >= 44) {
          toggle(dx < 0);
        }
      }}
      style={{
        paddingHorizontal: props.inset ?? 0,
        paddingBottom: props.last && props.inset ? 12 : 0,
      }}
    >
      <RowContent
        row={props.row}
        id={props.id}
        last={props.last}
        expanded={editable() ? expanded() : undefined}
        actionsHint={editable() ? tr("长按或左滑显示操作") : undefined}
        onActions={
          editable()
            ? () => {
                if (handled) {
                  return;
                }
                handled = true;
                toggle(!expanded());
              }
            : undefined
        }
        run={() => {
          if (handled) {
            return;
          }
          if (expanded()) {
            toggle(false);
          } else {
            run("open");
          }
        }}
      >
        {props.children}
      </RowContent>
      {expanded() && (
        <View
          ref={(node) => {
            panel = node;
          }}
          onLayout={revealPanel}
          testID="journal-actions"
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "flex-end",
            gap: 12,
            paddingBottom: 4,
          }}
        >
          <Action label={tr("收起")} variant="quiet" run={() => toggle(false)} />
          {allows("edit") && (
            <Action
              id="record-edit"
              label={tr("编辑")}
              variant="tonal"
              size="compact"
              run={() => run("edit")}
            />
          )}
          {allows("delete") && (
            <Button
              testID="extension-action-record-delete"
              onPress={() => run("delete")}
              style={{
                minWidth: 52,
                minHeight: 48,
                alignItems: "center",
                justifyContent: "center",
                backgroundColor: "transparent",
              }}
              activeStyle={pressed("row")}
            >
              <DesignText variant="subhead" tone="danger">
                {tr("删除")}
              </DesignText>
            </Button>
          )}
        </View>
      )}
    </View>
  );
}

/** The same time, kind, title and exact value on Today and the full timeline. */
function RowContent(props: {
  row: NaviExtension.RecordRow;
  id: string;
  run: () => void;
  last: boolean;
  onActions?: () => void;
  actionsHint?: string;
  expanded?: boolean;
  children?: JSX.Element;
}) {
  const p = palette();
  const kind = () => props.row.record.kind;
  const mark = () => {
    switch (kind()) {
      case "transaction":
        return p().moneyMark;
      case "meal":
        return p().mealMark;
      case "event":
        return p().eventMark;
      default:
        return p().bodyMark;
    }
  };
  const timeWidth = () => 38 * fontScale();
  const values = computed(() => recordDisplayValues(props.row));
  const title = () => props.row.title || kindNames[kind()];
  // Reserve the whole value column. A long title or a narrow rail gets
  // its own line(s); the value then aligns with the meal slot or account.
  const stacked = computed(() => {
    const room = (windowSize().width - 2 * p().gutter - timeWidth() - 32) / fontScale();
    const titleWidth = title().replace(/[\u2e80-\uffff]/g, "xx").length * 8.5;
    return values().some(
      (value) =>
        value.replace(/[\u2e80-\uffff]/g, "xx").length * 10 + 10 + Math.max(76, titleWidth) > room,
    );
  });
  // A slot or payment account distinguishes similar rows. The full description
  // stays available to assistive technology and in the record detail.
  const subtitle = computed(() => {
    if (kind() !== "meal" && kind() !== "transaction") {
      return "";
    }
    const value = recordSubtitle(props.row, true);
    return value === title() ? "" : value;
  });
  return (
    <View
      accessible
      role="button"
      testID={`extension-action-${props.id}`}
      accessibilityLabel={[
        title(),
        recordValue(props.row),
        props.row.time?.slice(0, 5),
        recordSubtitle(props.row),
      ]
        .filter(Boolean)
        .join(" · ")}
      accessibilityState={{
        disabled: !props.row.actions.includes("open"),
        expanded: props.expanded,
      }}
      accessibilityHint={props.actionsHint}
      onLongPress={props.onActions}
      onPress={props.row.actions.includes("open") ? props.run : undefined}
      style={{
        flexDirection: "row",
        alignItems: "stretch",
        gap: 9,
        minHeight: 54,
      }}
      activeStyle={{ backgroundColor: p().well }}
    >
      <View style={{ width: timeWidth(), paddingTop: 12, flexShrink: 0 }}>
        <DesignText variant="caption" tone="muted" numeric>
          {props.row.time?.slice(0, 5) ?? "—"}
        </DesignText>
      </View>
      <View style={{ width: 8, alignItems: "center" }} accessibilityElementsHidden>
        <View style={{ width: 1, height: 8 + 9 * fontScale(), backgroundColor: p().line }} />
        <View style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: mark() }} />
        {!props.last && <View style={{ width: 1, flex: 1, backgroundColor: p().line }} />}
      </View>
      <View style={{ flex: 1, minWidth: 0, gap: 8, paddingVertical: 10 }}>
        <View
          style={{
            flexDirection: stacked() ? "column" : "row",
            alignItems: stacked() ? "stretch" : "baseline",
            gap: stacked() ? 2 : 6,
          }}
        >
          <View style={{ flex: stacked() ? undefined : 1, minWidth: 0, gap: 2 }}>
            <DesignText variant="headline">{title()}</DesignText>
            {!stacked() && !!subtitle() && (
              <DesignText variant="caption" tone="muted">
                {subtitle()}
              </DesignText>
            )}
          </View>
          <View
            style={{
              flexDirection: "row",
              flexWrap: "wrap",
              alignItems: "baseline",
              columnGap: 8,
              maxWidth: "100%",
            }}
          >
            {stacked() && !!subtitle() && (
              <DesignText variant="caption" tone="muted">
                {subtitle()}
              </DesignText>
            )}
            <View style={{ flexGrow: 1, alignItems: "flex-end", maxWidth: "100%", gap: 2 }}>
              {values().map((value) => (
                <DesignText variant="amount" numeric>
                  {value}
                </DesignText>
              ))}
            </View>
          </View>
        </View>
        {props.children}
      </View>
    </View>
  );
}
