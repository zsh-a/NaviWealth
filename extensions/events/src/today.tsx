import { EventAction, NativePages } from "naviwealth/native";
import {
  command,
  type NativePageProps,
  setPreference,
  useExtensionData,
  useOwnEvents,
} from "naviwealth-sdk/runtime";
import { Action, DesignText, Note, palette, selectionHaptic } from "naviwealth-sdk/ui";
import { computed, reduceMotion, signal, View } from "nsh";
import { Button } from "nsh/base";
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
  function preview(y: number) {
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
      selectionHaptic();
    }
    drag.set({ from, to, offset });
  }
  return (
    <View>
      <Note>{tr("拖动右侧手柄排序。点左侧书签，让项目在收起时也显示。")}</Note>
      {props.items.map(({ kind }, index) => {
        const moving = () => drag()?.from === index;
        return (
          <View
            style={{
              height: ROW,
              flexDirection: "row",
              alignItems: "center",
              borderRadius: 12,
              zIndex: moving() ? 1 : 0,
              backgroundColor: moving() ? p().accentSoft : "transparent",
              transform: [{ translateY: displacement(drag(), index) }],
              transitionProperty: "transform",
              transitionDuration: !drag() || moving() || reduceMotion() ? 0 : 120,
            }}
          >
            <EventAction extension={props.extension} kind={kind.id} pin={true} />
            <View style={{ flex: 1, minWidth: 0 }}>
              <DesignText fit>{kind.name}</DesignText>
            </View>
            <View
              testID={`tracker-drag-${kind.id}`}
              accessible
              accessibilityLabel={tr("调整%{name}的顺序", { name: kind.name })}
              accessibilityActions={[
                ...(index > 0 ? [{ name: "up", label: tr("上移") }] : []),
                ...(index + 1 < props.items.length ? [{ name: "down", label: tr("下移") }] : []),
              ]}
              onAccessibilityAction={(e) =>
                props.move(index, index + (e.actionName === "up" ? -1 : 1))
              }
              onStartShouldSetResponder={() => true}
              onResponderGrant={(e) => {
                origin = e.pageY;
                drag.set({ from: index, to: index, offset: 0 });
                selectionHaptic();
                return true;
              }}
              onResponderMove={(e) => preview(e.pageY)}
              onResponderRelease={(e) => {
                preview(e.pageY);
                const last = drag();
                drag.set(null);
                if (last && last.from !== last.to) {
                  props.move(last.from, last.to);
                }
              }}
              onResponderTerminationRequest={() => false}
              onResponderTerminate={() => drag.set(null)}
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
      })}
    </View>
  );
}

function QuickRow(props: {
  extension: string;
  tracker: Tracker;
  data: Snapshot;
  open: () => void;
}) {
  const kind = props.tracker.kind;
  const current = () => {
    const rows = entries(props.data, kind.id);
    return rows[0]?.day === props.data.today
      ? summary(rows, kind.value, props.data.today, 1).primary
      : null;
  };
  return (
    <View style={{ flexDirection: "row", alignItems: "center", gap: 12, minHeight: ROW }}>
      <Button
        testID={`tracker-open-${kind.id}`}
        accessibilityLabel={[tr("追踪"), kind.name, current() ?? tr("未记录")].join(" · ")}
        onPress={props.open}
        style={{
          flex: 1,
          minWidth: 0,
          minHeight: 48,
          flexDirection: "row",
          gap: 8,
          alignItems: "center",
          backgroundColor: "transparent",
        }}
        activeStyle={{ opacity: 0.65 }}
      >
        <View style={{ flex: 1, minWidth: 0 }}>
          <DesignText>{kind.name}</DesignText>
        </View>
        <DesignText numeric variant="callout" tone={current() ? "accent" : "muted"}>
          {current() ?? tr("未记录")}
        </DesignText>
      </Button>
      <View style={{ maxWidth: "40%" }}>
        <EventAction extension={props.extension} kind={kind.id} pin={false} />
      </View>
    </View>
  );
}

export function Contribution(props: NativePageProps) {
  const source = useOwnEvents(props.extension, () => props.scope);
  const settings = useExtensionData(props.extension, () => props.scope);
  const expanded = signal(false);
  const sorting = signal(false);
  const saving = signal(false);
  const error = signal("");
  const saved = () => settings.data()?.storage.trackerOrder ?? null;
  const all = computed(() => orderedTrackers(source.data()?.kinds ?? [], saved()));
  const items = computed(() => all().filter((item) => !item.archived));
  const compact = computed(() =>
    compactTrackers(items(), source.data()?.events ?? [], Array.isArray(saved())),
  );
  const hidden = () => items().length - compact().length;
  function move(from: number, to: number) {
    if (saving() || to < 0 || to >= items().length) {
      return;
    }
    saving.set(true);
    error.set("");
    void setPreference(
      props.extension,
      props.scope,
      "trackerOrder",
      moveTracker(all(), from, to),
      saved(),
    )
      .catch(() => error.set(tr("未能保存顺序，请重新拖动。")))
      .finally(() => saving.set(false));
  }
  function open(action: Promise<unknown>) {
    error.set("");
    void action.catch(() => error.set(tr("无法打开，请检查追踪项及权限。")));
  }
  return () => {
    if (props.scope.type !== "today" || !props.granted.includes("write-events")) {
      return null;
    }
    const data = source.data();
    const problem = source.error() || settings.error();
    if (problem) {
      return <Note error>{problem}</Note>;
    }
    if (!data || !settings.data()) {
      return null;
    }
    return (
      <View testID="today-trackers">
        <View style={{ flexDirection: "row", alignItems: "center", gap: 14 }}>
          <View style={{ flex: 1, minWidth: 0 }}>
            <DesignText variant="headline">{tr("日常追踪")}</DesignText>
          </View>
          {(items().length > 1 || sorting()) && (
            <Action
              id="sort-trackers"
              label={sorting() ? tr("完成") : tr("排序")}
              variant="quiet"
              disabled={saving()}
              run={() => sorting.set(!sorting())}
            />
          )}
          {!sorting() && (
            <Action
              id="manage-trackers"
              label={tr("管理")}
              variant="quiet"
              run={() => open(NativePages.openExtension(props.extension))}
            />
          )}
        </View>
        {!!error() && <Note error>{error()}</Note>}
        {sorting() ? (
          <SortList extension={props.extension} items={items()} move={move} />
        ) : (
          <View>
            {(expanded() ? items() : compact()).map((tracker) => (
              <QuickRow
                extension={props.extension}
                tracker={tracker}
                data={data}
                open={() =>
                  open(
                    command(props.extension, props.scope, {
                      type: "open-page",
                      route: "tracker",
                      params: { kind: tracker.kind.id },
                    }),
                  )
                }
              />
            ))}
            {hidden() > 0 && (
              <Action
                id="expand-trackers"
                variant="quiet"
                label={expanded() ? tr("收起") : tr("展开其他 %{n} 项", { n: hidden() })}
                run={() => expanded.set(!expanded())}
              />
            )}
          </View>
        )}
      </View>
    );
  };
}
