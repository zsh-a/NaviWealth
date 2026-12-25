import { EventAction, NativePages } from "naviwealth/native";
import { command } from "naviwealth-sdk/commands";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { useOwnEvents } from "naviwealth-sdk/services";
import { setPreference, usePreference } from "naviwealth-sdk/storage";
import {
  Action,
  DesignIcon,
  DesignText,
  dragHaptic,
  duration,
  IconMenu,
  Note,
  palette,
  pressed,
  reflowOnChange,
  selectionHaptic,
} from "naviwealth-sdk/ui";
import { cleanup, computed, signal, View, windowSize } from "nsh";
import { tr } from "./i18n";
import { entries, type Snapshot, summary, type Tracker } from "./model";
import { compactTrackers, moveTracker, orderedTrackers } from "./order";

const ROW = 52;
type Drag = { from: number; to: number; offset: number };
function displacement(drag: Drag | null, index: number) {
  if (!drag) {
    return 0;
  }
  const { from, to, offset } = drag;
  if (index === from) {
    return offset;
  }
  if (from < index && index <= to) {
    return -ROW;
  }
  if (to <= index && index < from) {
    return ROW;
  }
  return 0;
}

function SortList(props: {
  extension: string;
  items: Tracker[];
  move: (from: number, to: number) => void;
}) {
  const p = palette();
  const drag = signal<Drag | null>(null);
  let origin = 0;
  let pointer = 0;
  let session = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  function stop() {
    session++;
    clearTimeout(timer);
    drag.set(null);
  }
  cleanup(stop);
  async function scroll(token: number) {
    let previous: number | undefined;
    async function step() {
      if (session !== token) {
        return;
      }
      const top = 84;
      const bottom = windowSize().height - 116;
      const delta =
        pointer < top
          ? Math.max(-12, (pointer - top) / 4)
          : pointer > bottom
            ? Math.min(12, (pointer - bottom) / 4)
            : 0;
      try {
        const offset = await NativePages.scrollToday(
          props.extension,
          previous === undefined ? 0 : delta,
        );
        if (session !== token) {
          return;
        }
        if (previous !== undefined && previous !== offset) {
          origin -= offset - previous;
          preview(pointer);
        }
        previous = offset;
        timer = setTimeout(step, delta ? 16 : 60);
      } catch {
        if (session === token) {
          stop();
        }
      }
    }
    await step();
  }
  const tick = dragHaptic();
  function preview(y: number) {
    pointer = y;
    const state = drag();
    if (!state) {
      return;
    }
    const from = state.from;
    const offset = Math.max(
      -from * ROW,
      Math.min(y - origin, (props.items.length - 1 - from) * ROW),
    );
    const to = from + Math.round(offset / ROW);
    if (state.to !== to) {
      tick();
    }
    drag.set({ from, to, offset });
  }
  return (
    <View>
      <Note>{tr("拖动右侧手柄排序。点左侧书签，让项目在收起时也显示。")}</Note>
      <Each of={props.items} key={(item) => item.kind.id}>
        {(item, index) => {
          const moving = () => drag()?.from === index();
          return (
            <View
              style={{
                height: ROW,
                flexDirection: "row",
                alignItems: "center",
                borderRadius: 12,
                zIndex: moving() ? 1 : 0,
                backgroundColor: moving() ? p().accentSoft : "transparent",
                transform: [
                  { translateY: displacement(drag(), index()) },
                  { scale: moving() && duration("control") > 0 ? 1.015 : 1 },
                ],
                transitionProperty: "transform",
                transitionDuration: !drag() || moving() ? 0 : duration("control"),
              }}
            >
              <EventAction extension={props.extension} kind={item().kind.id} pin={true} />
              <View style={{ flex: 1, minWidth: 0 }}>
                <DesignText fit>{item().kind.name}</DesignText>
              </View>
              <View
                testID={`tracker-drag-${item().kind.id}`}
                accessible
                accessibilityLabel={tr("调整%{name}的顺序", { name: item().kind.name })}
                accessibilityActions={[
                  ...(index() > 0 ? [{ name: "up", label: tr("上移") }] : []),
                  ...(index() + 1 < props.items.length
                    ? [{ name: "down", label: tr("下移") }]
                    : []),
                ]}
                onAccessibilityAction={(e) => {
                  selectionHaptic();
                  props.move(index(), index() + (e.actionName === "up" ? -1 : 1));
                }}
                onStartShouldSetResponder={() => true}
                onResponderGrant={(e) => {
                  origin = pointer = e.pageY;
                  void scroll(++session);
                  drag.set({ from: index(), to: index(), offset: 0 });
                  tick();
                  return true;
                }}
                onResponderMove={(e) => preview(e.pageY)}
                onResponderRelease={(e) => {
                  preview(e.pageY);
                  const last = drag();
                  stop();
                  if (last && last.from !== last.to) {
                    props.move(last.from, last.to);
                  }
                }}
                onResponderTerminationRequest={() => false}
                onResponderTerminate={stop}
                style={{
                  width: 56,
                  height: ROW,
                  alignItems: "center",
                  justifyContent: "center",
                  gap: 4,
                }}
              >
                {[0, 1, 2].map(() => (
                  <View
                    style={{
                      width: 18,
                      height: 2,
                      borderRadius: 1,
                      backgroundColor: moving() ? p().accentInk : p().muted,
                    }}
                  />
                ))}
              </View>
            </View>
          );
        }}
      </Each>
    </View>
  );
}

function QuickRow(props: {
  extension: string;
  tracker: Tracker;
  data: Snapshot;
  open: () => void;
  sort?: () => void;
}) {
  const current = computed(() => {
    const data = props.data;
    const kind = props.tracker.kind;
    const rows = entries(data, kind.id);
    return rows[0]?.day === data.today ? summary(rows, kind.value, data.today, 1).primary : null;
  });
  return (
    <View style={{ flexDirection: "row", alignItems: "center", gap: 12, minHeight: ROW }}>
      <View
        accessible
        role="button"
        testID={`tracker-open-${props.tracker.kind.id}`}
        accessibilityLabel={[tr("追踪"), props.tracker.kind.name, current() ?? tr("未记录")].join(
          " · ",
        )}
        onPress={props.open}
        onLongPress={props.sort}
        style={{
          flex: 1,
          minWidth: 0,
          minHeight: 48,
          flexDirection: "row",
          gap: 8,
          alignItems: "center",
          backgroundColor: "transparent",
        }}
        activeStyle={pressed("row")}
      >
        <View style={{ flex: 1, minWidth: 0 }}>
          <DesignText tone={current() ? "body" : "ink"}>{props.tracker.kind.name}</DesignText>
        </View>
        {current() && (
          <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
            <DesignIcon icon="check" size={14} tone="accent" />
            <DesignText numeric variant="subhead" tone="body">
              {current()}
            </DesignText>
          </View>
        )}
      </View>
      <View style={{ maxWidth: "40%" }}>
        <EventAction extension={props.extension} kind={props.tracker.kind.id} pin={false} />
      </View>
    </View>
  );
}

export function Contribution(props: NativePageProps) {
  const source = useOwnEvents(props.extension, () => props.scope);
  const settings = usePreference(props.extension, () => props.scope, "trackerOrder");
  const expanded = signal(false);
  const sorting = signal(false);
  const saving = signal(false);
  const error = signal("");
  const saved = () => settings.data() ?? null;
  const pendingOrder = signal<string[] | null>(null);
  const all = computed(() =>
    orderedTrackers(source.data()?.kinds ?? [], pendingOrder() ?? saved()),
  );
  const items = computed(() => all().filter((item) => !item.archived));
  const compact = computed(() => compactTrackers(items(), source.data(), Array.isArray(saved())));
  const visible = computed(() => (expanded() ? items() : compact()));
  const canExpand = computed(() => items().length > compact().length);
  const settle = reflowOnChange(() => (sorting() ? "sort" : String(visible().length)));
  const canSort = computed(() => items().length > 1 || sorting());
  const problem = computed(() => source.error() || settings.error());
  const ready = computed(
    () => props.scope.type === "today" && settings.data() !== undefined && !problem(),
  );
  function move(from: number, to: number) {
    if (saving() || to < 0 || to >= items().length) {
      return;
    }
    saving.set(true);
    error.set("");
    const next = moveTracker(all(), from, to);
    pendingOrder.set(next);
    void setPreference(props.extension, props.scope, "trackerOrder", next, saved())
      .catch(() => error.set(tr("未能保存顺序，请重新拖动。")))
      .finally(() => {
        pendingOrder.set(null);
        saving.set(false);
      });
  }
  function open(action: Promise<unknown>) {
    error.set("");
    void action.catch(() => error.set(tr("无法打开，请检查追踪项及权限。")));
  }
  return (
    <If
      when={ready() ? source.data() : undefined}
      else={problem() && <Note error>{problem()}</Note>}
    >
      {(data) => (
        <View ref={settle} testID="today-trackers">
          <View style={{ flexDirection: "row", alignItems: "center", gap: 14 }}>
            <View style={{ flex: 1, minWidth: 0 }}>
              <DesignText variant="headline">{tr("日常追踪")}</DesignText>
            </View>
            {sorting() ? (
              <Action
                id="sort-trackers"
                label={tr("完成")}
                variant="inline"
                disabled={saving()}
                run={() => sorting.set(false)}
              />
            ) : (
              <IconMenu
                id="tracker-options"
                icon="more"
                label={tr("追踪选项")}
                items={[
                  {
                    id: "new-tracker",
                    label: tr("新建追踪"),
                    icon: "plus",
                    run: () =>
                      open(
                        command(props.extension, props.scope, {
                          type: "open-page",
                          route: "new-tracker",
                          params: {},
                        }),
                      ),
                  },
                  ...(canSort()
                    ? [{ id: "sort-trackers", label: tr("排序"), run: () => sorting.set(true) }]
                    : []),
                  {
                    id: "manage-trackers",
                    label: tr("管理"),
                    icon: "settings",
                    run: () => open(NativePages.openExtension(props.extension)),
                  },
                ]}
              />
            )}
          </View>
          {!!error() && <Note error>{error()}</Note>}
          {sorting() ? (
            <SortList extension={props.extension} items={items()} move={move} />
          ) : (
            <View>
              <Each of={visible()} key={(item) => item.kind.id}>
                {(tracker) => (
                  <QuickRow
                    extension={props.extension}
                    tracker={tracker()}
                    sort={canSort() ? () => sorting.set(true) : undefined}
                    data={data()}
                    open={() =>
                      open(
                        command(props.extension, props.scope, {
                          type: "open-page",
                          route: "tracker",
                          params: { kind: tracker().kind.id },
                        }),
                      )
                    }
                  />
                )}
              </Each>
              {canExpand() && (
                <Action
                  id="expand-trackers"
                  variant="inline"
                  label={
                    expanded()
                      ? tr("收起")
                      : tr("展开其他 %{n} 项", { n: items().length - compact().length })
                  }
                  run={() => expanded.set(!expanded())}
                />
              )}
            </View>
          )}
        </View>
      )}
    </If>
  );
}
