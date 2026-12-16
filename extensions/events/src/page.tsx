import {
  command,
  type NativePageProps,
  openTrackingSheet,
  type TrackingSheet,
  useExtensionData,
  useOwnEvents,
} from "naviwealth-sdk/runtime";
import {
  Action,
  ActionRow,
  DesignIcon,
  DesignText,
  FocusBand,
  Hairline,
  Metric,
  Note,
  PillSwitch,
  palette,
  Section,
} from "naviwealth-sdk/ui";
import { computed, type Signal, signal, View } from "nsh";
import { tr } from "./i18n";
import {
  date,
  entries,
  label,
  type Snapshot,
  shortcut,
  summary,
  type Tracker,
  templates,
} from "./model";

import { orderedTrackers } from "./order";

export { Contribution } from "./today";

// Review already receives the host's period-scoped facts for every tracker.
export function readFacts() {
  return [];
}

type Actions = {
  sheet: (request: TrackingSheet) => void;
  open: (route: string, params?: Record<string, string>) => void;
};
function Library(props: Actions & NativePageProps & { data: Snapshot }) {
  const settings = useExtensionData(props.extension, () => props.scope);
  const archived = signal(false);
  const groups = () => {
    const kinds = orderedTrackers(props.data.kinds, settings.data()?.storage.trackerOrder);
    const pinned = kinds.filter((k) => !k.archived && k.kind.pinned);
    const rest = kinds.filter((k) => !k.archived && !k.kind.pinned);
    const hidden = props.data.kinds.filter((k) => k.archived);
    return { pinned, rest, hidden };
  };
  const row = (tracker: Tracker) => {
    const k = tracker.kind;
    const rows = entries(props.data, k.id);
    const latest = rows[0];
    const today = props.data.today;
    const status = !latest
      ? tr("近 30 天未记录")
      : latest.day === today
        ? summary(rows, k.value, today, 1).primary
        : date(latest.day, today);
    return (
      <ActionRow
        id={`tracker-${k.id}`}
        label={k.name}
        subtitle={shortcut(k.value)}
        value={status}
        valueTone={latest?.day === today ? "accent" : "muted"}
        accessibilityLabel={`${k.name} · ${status}`}
        run={() => props.open("tracker", { kind: k.id })}
      />
    );
  };
  return (
    <View style={{ gap: 16 }}>
      <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
        <DesignText variant="headline">{tr("固定到今天")}</DesignText>
        <Action
          label={tr("新建追踪")}
          id="add-tracker"
          variant="quiet"
          leading={<DesignIcon icon="plus" tone="accent" size={16} />}
          run={() => props.open("new-tracker")}
        />
      </View>
      {groups().pinned.length > 0 ? (
        <FocusBand gap={2}>{groups().pinned.map(row)}</FocusBand>
      ) : (
        <Note>{tr("在「今天 → 排序」中点书签固定常用项目。")}</Note>
      )}
      {groups().rest.length > 0 && (
        <Section title={tr("其他追踪")}>
          <View>{groups().rest.map(row)}</View>
        </Section>
      )}
      {groups().hidden.length > 0 && (
        <View>
          <Hairline />
          <ActionRow
            id="show-archive"
            label={archived() ? tr("收起已归档") : tr("已归档")}
            value={String(groups().hidden.length)}
            run={() => archived.set(!archived())}
          />
          {archived() && groups().hidden.map(row)}
        </View>
      )}
    </View>
  );
}

function Templates(props: Actions & { data: Snapshot }) {
  const names = new Set(props.data.kinds.map((k) => k.kind.name.toLowerCase()));
  const available = templates().filter((t) => !names.has(t.name.toLowerCase()));
  return (
    <View style={{ gap: 12 }}>
      {available.length > 0 && (
        <Section title={tr("从模板开始")}>
          <View>
            {available.map((t) => (
              <ActionRow
                id={`template-${t.id}`}
                label={t.name}
                value={shortcut(t.value)}
                valueTone="muted"
                run={() => props.sheet({ type: "create", template: t })}
              />
            ))}
          </View>
        </Section>
      )}
      {available.length > 0 && <Hairline />}
      <ActionRow
        id="custom"
        label={tr("自定义追踪")}
        leading={<DesignIcon icon="plus" tone="accent" />}
        run={() => props.sheet({ type: "create" })}
      />
    </View>
  );
}

function Distribution(props: { values: number[]; labels: string[] }) {
  const p = palette();
  const high = () => Math.max(1, ...props.values);
  return (
    <View style={{ flexDirection: "row", gap: 4, alignItems: "flex-end" }}>
      {props.values.map((n, i) => (
        <View style={{ flex: 1, alignItems: "center", gap: 6 }}>
          {props.values.length <= 7 && (
            <DesignText variant="caption" numeric>
              {n ? String(n) : "–"}
            </DesignText>
          )}
          <View
            style={{
              width: "100%",
              maxWidth: 24,
              height: n ? Math.max(5, (n / high()) * 56) : 2,
              borderRadius: 4,
              backgroundColor: n ? p().accent : p().lineStrong,
            }}
          />
          {props.labels[i] && (
            <DesignText variant="caption" tone="muted">
              {props.labels[i]}
            </DesignText>
          )}
        </View>
      ))}
    </View>
  );
}

function Detail(props: Actions & { data: Snapshot; tracker: Tracker; period: Signal<string> }) {
  const period = props.period;
  const limit = signal(8);
  const k = props.tracker.kind;
  const scale = k.value.type === "scale";
  const stats = computed(() =>
    summary(entries(props.data, k.id), k.value, props.data.today, Number(period())),
  );
  return (
    <View style={{ gap: 16 }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 10 }}>
        <View style={{ flex: 1, minWidth: 0 }}>
          <DesignText variant="title">{k.name}</DesignText>
        </View>
        <Action
          variant="quiet"
          label={tr("设置")}
          id="configure"
          run={() => props.sheet({ type: "configure", kind: k.id })}
        />
      </View>
      <FocusBand gap={14}>
        <PillSwitch
          label={tr("统计周期")}
          idPrefix="period"
          selected={period()}
          options={[
            { value: "7", label: tr("近 7 天") },
            { value: "30", label: tr("近 30 天") },
          ]}
          onChange={period.set}
        />
        <Metric
          label={scale ? tr("最近程度") : tr("累计")}
          scale="lead"
          value={stats().primary}
          caption={stats().caption}
        />
        {() => {
          const result = stats();
          if (!result.selected.length) {
            return null;
          }
          if (scale) {
            return <Distribution values={result.levels} labels={["1", "2", "3", "4", "5"]} />;
          }
          return (
            <View style={{ gap: 6 }}>
              <Distribution
                values={result.series.map((v) => v.value)}
                labels={
                  period() === "7" ? result.series.map((v) => String(Number(v.day.slice(-2)))) : []
                }
              />
              {period() === "30" && (
                <View style={{ flexDirection: "row", justifyContent: "space-between" }}>
                  <Note>{date(result.series[0].day, props.data.today)}</Note>
                  <Note>{tr("今天")}</Note>
                </View>
              )}
            </View>
          );
        }}
      </FocusBand>
      {props.tracker.archived ? (
        <Note>{tr("已归档，恢复后可继续记录。")}</Note>
      ) : (
        <Action
          id="log"
          label={tr("记录或补记")}
          variant="tonal"
          leading={<DesignIcon icon="plus" tone="accent" />}
          run={() => props.sheet({ type: "log", kind: k.id })}
        />
      )}
      {stats().selected.length > 0 && (
        <Section title={tr("记录明细")}>
          <View>
            {stats()
              .selected.slice(0, limit())
              .map((row) => (
                <ActionRow
                  id={`entry-${row.id}`}
                  label={`${date(row.day, props.data.today)}  ${row.time}`}
                  value={label(row, k.value)}
                  run={() => props.sheet({ type: "record", id: row.id })}
                />
              ))}
          </View>
          {stats().selected.length > limit() && (
            <Action label={tr("查看更多")} variant="quiet" run={() => limit.set(limit() + 12)} />
          )}
        </Section>
      )}
    </View>
  );
}

export function Page(props: NativePageProps) {
  const period = signal("7");
  const source = useOwnEvents(props.extension, () => props.scope);
  const error = signal(false);
  const run = (action: Promise<unknown>) => {
    error.set(false);
    void action.catch(() => error.set(true));
  };
  const actions: Actions = {
    open: (route, params = {}) =>
      run(command(props.extension, props.scope, { type: "open-page", route, params })),
    sheet: (request) => run(openTrackingSheet(props.extension, props.scope, request)),
  };
  return (
    <View style={{ gap: 8 }}>
      {error() && <Note error>{tr("无法打开，请检查追踪项及权限。")}</Note>}
      {() => {
        if (!props.granted.includes("write-events")) {
          return <Note>{tr("请在扩展权限中允许记录事件。")}</Note>;
        }
        const data = source.data();
        if (!data) {
          return <Note error={!!source.error()}>{source.error() ?? tr("正在读取…")}</Note>;
        }
        const scope = props.scope;
        if (scope.type !== "feature") {
          return <Library {...props} data={data} {...actions} />;
        }
        if (scope.route === "new-tracker") {
          return <Templates data={data} {...actions} />;
        }
        const tracker = data.kinds.find((row) => row.kind.id === scope.params.kind);
        return tracker ? (
          <Detail period={period} tracker={tracker} data={data} {...actions} />
        ) : (
          <Note>{tr("追踪项不可用")}</Note>
        );
      }}
    </View>
  );
}
