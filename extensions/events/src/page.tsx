import { command, openTrackingSheet, type TrackingSheet } from "naviwealth-sdk/commands";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { useOwnEvents } from "naviwealth-sdk/services";
import { usePreference } from "naviwealth-sdk/storage";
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
  SettingsGroup,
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
  const settings = usePreference(props.extension, () => props.scope, "trackerOrder");
  const archived = signal(false);
  const groups = computed(() => {
    const kinds = orderedTrackers(props.data.kinds, settings.data());
    const pinned = kinds.filter((k) => !k.archived && k.kind.pinned);
    const rest = kinds.filter((k) => !k.archived && !k.kind.pinned);
    const hidden = props.data.kinds.filter((k) => k.archived);
    return { pinned, rest, hidden };
  });
  const rows = (items: () => Tracker[]) => (
    <Each of={items()} key={(item) => item.kind.id}>
      {(tracker) => {
        const status = computed(() => {
          const k = tracker().kind;
          const history = entries(props.data, k.id);
          const latest = history[0];
          const today = props.data.today;
          const current = latest?.day === today;
          const value = !latest
            ? tr("近 30 天未记录")
            : current
              ? summary(history, k.value, today, 1).primary
              : date(latest.day, today);
          return { value, current };
        });
        return (
          <ActionRow
            id={`tracker-${tracker().kind.id}`}
            label={tracker().kind.name}
            subtitle={shortcut(tracker().kind.value)}
            value={status().value}
            valueTone={status().current ? "accent" : "muted"}
            accessibilityLabel={`${tracker().kind.name} · ${status().value}`}
            run={() => props.open("tracker", { kind: tracker().kind.id })}
          />
        );
      }}
    </Each>
  );
  return (
    <View style={{ gap: 16 }}>
      <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
        <DesignText variant="headline">{tr("固定到今天")}</DesignText>
        <Action
          label={tr("新建追踪")}
          id="add-tracker"
          variant="inline"
          leading={<DesignIcon icon="plus" tone="accent" size={16} />}
          run={() => props.open("new-tracker")}
        />
      </View>
      <If
        when={groups().pinned.length}
        else={<Note>{tr("在「今天 → 排序」中点书签固定常用项目。")}</Note>}
      >
        <SettingsGroup>{rows(() => groups().pinned)}</SettingsGroup>
      </If>
      <If when={groups().rest.length}>
        <Section title={tr("其他追踪")}>
          <View>{rows(() => groups().rest)}</View>
        </Section>
      </If>
      <If when={groups().hidden.length}>
        <View>
          <Hairline />
          <ActionRow
            id="show-archive"
            label={archived() ? tr("收起已归档") : tr("已归档")}
            value={String(groups().hidden.length)}
            run={() => archived.set(!archived())}
          />
          {archived() && rows(() => groups().hidden)}
        </View>
      </If>
    </View>
  );
}

function Templates(props: Actions & { data: Snapshot }) {
  const available = computed(() => {
    const names = new Set(props.data.kinds.map((k) => k.kind.name.toLowerCase()));
    return templates().filter((t) => !names.has(t.name.toLowerCase()));
  });
  return (
    <View style={{ gap: 12 }}>
      {available().length > 0 && (
        <Section title={tr("从模板开始")}>
          <View>
            {available().map((t) => (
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
      {available().length > 0 && <Hairline />}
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
  const kind = () => props.tracker.kind;
  const scale = computed(() => kind().value.type === "scale");
  const stats = computed(() =>
    summary(entries(props.data, kind().id), kind().value, props.data.today, Number(period())),
  );
  return (
    <View style={{ gap: 16 }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 10 }}>
        <View style={{ flex: 1, minWidth: 0 }}>
          <DesignText variant="title">{kind().name}</DesignText>
        </View>
        <Action
          variant="inline"
          label={tr("设置")}
          id="configure"
          run={() => props.sheet({ type: "configure", kind: kind().id })}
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
          label={scale() ? tr("最近程度") : tr("累计")}
          scale="lead"
          value={stats().primary}
          caption={stats().caption}
        />
        {() => {
          const result = stats();
          if (!result.selected.length) {
            return null;
          }
          if (scale()) {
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
          run={() => props.sheet({ type: "log", kind: kind().id })}
        />
      )}
      <If when={stats().selected.length > 0}>
        <Section title={tr("记录明细")}>
          <View>
            <Each of={stats().selected.slice(0, limit())} key={(entry) => entry.id}>
              {(row) => (
                <ActionRow
                  id={`entry-${row().id}`}
                  label={`${date(row().day, props.data.today)}  ${row().time}`}
                  value={label(row(), kind().value)}
                  run={() => props.sheet({ type: "record", id: row().id })}
                />
              )}
            </Each>
          </View>
          {stats().selected.length > limit() && (
            <Action label={tr("查看更多")} variant="inline" run={() => limit.set(limit() + 12)} />
          )}
        </Section>
      </If>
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
      <If
        when={source.data()}
        else={<Note error={!!source.error()}>{source.error() ?? tr("正在读取…")}</Note>}
      >
        {(data) => {
          const scope = props.scope;
          if (scope.type !== "feature") {
            return <Library {...props} data={data()} {...actions} />;
          }
          if (scope.route === "new-tracker") {
            return <Templates data={data()} {...actions} />;
          }
          return (
            <If
              when={data().kinds.find((row) => row.kind.id === scope.params.kind)}
              else={<Note>{tr("追踪项不可用")}</Note>}
            >
              {(tracker) => (
                <Detail period={period} tracker={tracker()} data={data()} {...actions} />
              )}
            </If>
          );
        }}
      </If>
    </View>
  );
}
