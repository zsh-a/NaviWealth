import { type AnimatedNode, computed, fontScale, linkedSignal, Text, View, windowSize } from "nsh";
import { BackHandler } from "nsh/mobile";
import type { GestureResponderEvent, JSX, ResponderGestureState } from "nsh/types";
import { kindNames, recordDisplayValues, recordSubtitle, recordValue } from "../format";
import { messages } from "../i18n";
import type { NaviExtension } from "../index";
import { DesignText, palette, textStyle } from "../ui";
import { type SwipeAction, SwipeActions } from "../ui/swipe-actions";
import { en } from "./en";

const tr = messages("journal", en);
type JournalAction = "open" | "photos" | "edit" | "delete";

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
    // The native parent owns the vertical scroll. Observe intent without
    // claiming the gesture or publishing scroll offsets to every row.
    dismissOnScroll: (_: GestureResponderEvent, g: ResponderGestureState) => {
      if (tray() && Math.abs(g.dy) > 9 && Math.abs(g.dy) > Math.abs(g.dx)) {
        tray.set(null);
      }
      return false;
    },
    expanded: (row: NaviExtension.RecordRow) => tray() === row.record,
    toggle: (row: NaviExtension.RecordRow, open: boolean) => tray.set(open ? row.record : null),
    run: (row: NaviExtension.RecordRow, action: JournalAction) => {
      tray.set(null);
      dispatch({ type: "record-action", record: row.record, action });
    },
  };
}

// Keep the natural line count when the actions settle. Clipping the original
// lines alone would drop words in the middle of a multi-line title.
function JournalLabel(props: {
  text: string;
  caption?: boolean;
  counter: AnimatedNode;
  inset: number;
}) {
  const p = palette();
  const style = () => textStyle(props.caption ? "caption" : "callout");
  let height: number | undefined;
  let lines: number | undefined;
  return (
    <View
      onLayout={(e) => {
        if (!props.inset) {
          height = e.bounds.size.height;
          const line = style().lineHeight;
          lines = line && Math.max(1, Math.round(height / (line * fontScale())));
        }
      }}
      style={{ overflow: "hidden", height: props.inset ? height : undefined }}
    >
      <View style={{ transform: [{ translateX: props.counter }], paddingRight: props.inset }}>
        <Text
          style={{
            ...style(),
            color: props.caption ? p().muted : p().ink,
            numberOfLines: props.inset ? lines : undefined,
          }}
        >
          {props.text}
        </Text>
      </View>
    </View>
  );
}

export function JournalRow(props: {
  row: NaviExtension.RecordRow;
  id: string;
  last: boolean;
  compact?: boolean;
  payment?: NaviExtension.RecordRow;
  actions: ReturnType<typeof useJournalActions>;
  inset?: number;
  /** The date replaces the time rail when this row is all its day holds. */
  day?: { date: string; weekday: string; relative: string | null };
  children?: JSX.Element;
}) {
  const run = (action: JournalAction) => props.actions.run(props.row, action);
  const actions = computed(() => {
    const items: SwipeAction[] = [];
    if (props.row.actions.includes("photos")) {
      items.push({
        id: "extension-action-record-photos",
        label: tr("照片"),
        icon: "photo",
        run: () => run("photos"),
      });
    }
    if (props.row.actions.includes("edit")) {
      items.push({
        id: "extension-action-record-edit",
        label: tr("编辑"),
        icon: "pencil",
        run: () => run("edit"),
      });
    }
    if (props.row.actions.includes("delete")) {
      items.push({
        id: "extension-action-record-delete",
        label: tr("删除"),
        icon: "trash",
        danger: true,
        run: () => run("delete"),
      });
    }
    return items;
  });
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
  const values = computed(() => {
    const summary = props.row.summary;
    if (props.payment) {
      return [...recordDisplayValues(props.payment), recordValue(props.row)];
    }
    if (summary.type === "garmin" && !recordValue(props.row)) {
      const { sleep_seconds, sleep_score, resting_hr, body_battery_high } = summary.summary;
      if (sleep_seconds != null) {
        const mins = Math.round(sleep_seconds / 60);
        return [`${Math.floor(mins / 60)}h ${mins % 60}m`];
      }
      if (sleep_score != null) {
        return [tr("睡眠评分 %{v}", { v: sleep_score })];
      }
      if (resting_hr != null) {
        return [`${resting_hr} bpm`];
      }
      if (body_battery_high != null) {
        return [tr("身体电量 %{v}", { v: body_battery_high })];
      }
      return [recordSubtitle(props.row)];
    }
    return recordDisplayValues(props.row);
  });
  const title = () => props.row.title || kindNames[kind()];
  const positive = () => {
    const s = props.row.summary;
    return s.type === "transaction" && s.posting_count === 1 && BigInt(s.postings[0].minor) > 0n;
  };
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
    if (props.compact || (kind() !== "meal" && kind() !== "transaction")) {
      return "";
    }
    const value = recordSubtitle(props.row, true);
    return value === title() ? "" : value;
  });
  return (
    <View
      testID={props.day && `extension-timeline-day-${props.row.record.day}`}
      style={{
        paddingHorizontal: props.inset ?? 0,
        paddingBottom: props.last && props.inset && !props.day ? 12 : 0,
      }}
    >
      <SwipeActions
        id={`extension-action-${props.id}`}
        label={[
          props.day?.date,
          title(),
          props.payment && recordValue(props.payment),
          recordValue(props.row) || values().join(" · "),
          props.row.time?.slice(0, 5),
          recordSubtitle(props.row),
        ]
          .filter(Boolean)
          .join(" · ")}
        hint={tr("长按或左滑显示操作")}
        actions={actions()}
        open={props.actions.expanded(props.row)}
        onChange={(open) => props.actions.toggle(props.row, open)}
        onPress={props.row.actions.includes("open") ? () => run("open") : undefined}
      >
        {(offset, counter, inset) => (
          <View
            style={{
              flexDirection: "row",
              alignItems: "stretch",
              gap: 9,
              // The 48 pt swipe targets start 3 pt below the top edge.
              minHeight: props.day || props.compact ? 54 : 60,
            }}
          >
            <If
              when={props.day}
              else={
                <>
                  <View style={{ width: timeWidth(), paddingTop: 12, flexShrink: 0 }}>
                    <DesignText variant="caption" tone="muted" numeric>
                      {props.row.time?.slice(0, 5) ?? ""}
                    </DesignText>
                  </View>
                  <View style={{ width: 8, alignItems: "center" }} accessibilityElementsHidden>
                    <View
                      style={{ width: 1, height: 8 + 9 * fontScale(), backgroundColor: p().line }}
                    />
                    <View
                      style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: mark() }}
                    />
                    {!props.last && (
                      <View style={{ width: 1, flex: 1, backgroundColor: p().line }} />
                    )}
                  </View>
                </>
              }
            >
              {(day) => (
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "baseline",
                    flexWrap: "wrap",
                    columnGap: 8,
                    paddingVertical: 10,
                    maxWidth: "50%",
                  }}
                >
                  <DesignText variant="headline">{day().date}</DesignText>
                  <DesignText variant="caption" tone={day().relative ? "accent" : "muted"}>
                    {day().relative ?? day().weekday}
                  </DesignText>
                </View>
              )}
            </If>
            <View style={{ flex: 1, minWidth: 0, paddingVertical: 10 }}>
              {/* The amount slides as one column. Counter-translate the title inside
                  its moving clip to keep the first character and time rail fixed. */}
              <View style={{ overflow: "hidden" }}>
                <View
                  style={{
                    transform: [{ translateX: offset }],
                    flexDirection: stacked() ? "column" : "row",
                    alignItems: stacked() ? "stretch" : "baseline",
                    gap: stacked() ? 2 : 6,
                  }}
                >
                  <View style={{ flex: stacked() ? undefined : 1, minWidth: 0, gap: 2 }}>
                    <JournalLabel
                      caption={!!props.day}
                      text={title()}
                      counter={counter}
                      inset={inset()}
                    />
                    {!stacked() && !!subtitle() && (
                      <JournalLabel caption text={subtitle()} counter={counter} inset={inset()} />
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
                      <View style={{ flex: 1, minWidth: 0 }}>
                        <JournalLabel caption text={subtitle()} counter={counter} inset={inset()} />
                      </View>
                    )}
                    <View
                      style={{
                        flexGrow: stacked() && subtitle() ? 0 : 1,
                        alignItems: "flex-end",
                        maxWidth: "100%",
                        gap: 2,
                      }}
                    >
                      {values().map((value, i) => (
                        <DesignText
                          variant={props.payment && i > 0 ? "caption" : "amount"}
                          tone={props.payment && i > 0 ? "muted" : positive() ? "accent" : "ink"}
                          numeric
                        >
                          {value}
                        </DesignText>
                      ))}
                    </View>
                  </View>
                </View>
              </View>
              {props.children}
            </View>
          </View>
        )}
      </SwipeActions>
    </View>
  );
}
