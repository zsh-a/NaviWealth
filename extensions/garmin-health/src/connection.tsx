import type { QueryResource } from "naviwealth-sdk/queries";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText, Note, QueryContent, Row, TaskStatus } from "naviwealth-sdk/ui";
import { fontScale, signal, View, windowSize } from "nsh";
import { failureLabel } from "./failure";
import { tr } from "./i18n";
import type { Range } from "./observations";
import { rangeCovered, readState } from "./protocol";
import { type Actions, canConnect, canManage } from "./runtime";
import { Watch } from "./watch";

export function statusLabel(status: NaviExtension.IntegrationStatus): string {
  if (status.running) {
    const progress = status.progress;
    if (progress && progress.total > 1) {
      return tr("正在同步 · %{completed} / %{total}", {
        completed: progress.completed,
        total: progress.total,
      });
    }
    const state = readState(status.state);
    return state.last_sync_day || state.covered?.length ? tr("正在同步…") : tr("正在首次同步…");
  }
  if (status.error) {
    return failureLabel(status.error);
  }
  if (!status.connected) {
    return tr("未连接 · 保留已有历史");
  }
  const day = readState(status.state).last_sync_day;
  return day ? tr("最近同步 · %{day}", { day }) : tr("已连接 · 等待首次同步");
}

export function Connection(props: {
  owner: NativePageProps;
  actions: Actions;
  status: QueryResource<NaviExtension.IntegrationStatus>;
  today: string;
  range: Range | null;
  compact?: boolean;
  backfill?: boolean;
}) {
  const expanded = signal(false);
  const status = props.status.data;
  const connectable = () => canConnect(props.owner);
  const managed = () => canManage(props.owner);
  const connectionLabel = () => {
    const value = status();
    if (!value) {
      return "";
    }
    if (value.connected && !managed()) {
      return tr("已保存连接 · 未授权同步");
    }
    return statusLabel(value);
  };
  const syncing = () => status()?.running === true;
  const state = () =>
    syncing()
      ? "running"
      : status()?.error
        ? "error"
        : managed() && status()?.connected && readState(status()?.state).last_sync_day
          ? "success"
          : "idle";
  const rejected = () => status()?.error === "key-rejected";
  const syncAvailable = () => managed() && status()?.connected && !rejected() && !!props.range;
  const syncDisabled = () => syncing() || props.actions.pending();
  const retry = () => !syncing() && !!status()?.error;
  const introduction = () =>
    props.owner.scope.type === "settings" &&
    connectable() &&
    !status()?.connected &&
    !status()?.error &&
    !syncing();
  const openSettings = () => props.actions.run({ type: "open-integration-credentials" });
  const sync = () => {
    if (syncAvailable() && !syncDisabled() && props.range) {
      props.actions.run({ type: "run-integration", task: "sync", input: props.range });
    }
  };
  return (
    <View style={{ gap: props.compact ? 4 : 8 }} testID="garmin-connection">
      <If when={status()}>
        <If
          when={introduction()}
          else={
            <If
              when={props.compact}
              else={
                <>
                  <TaskStatus
                    testID="garmin-sync-state"
                    variant={props.owner.scope.type === "settings" ? "headline" : "callout"}
                    label={connectionLabel()}
                    state={state()}
                    progress={status()?.progress}
                  />
                  <If
                    when={status()?.connected && managed() && props.owner.scope.type !== "settings"}
                  >
                    <Note>
                      {rangeCovered(props.range, props.today, readState(status()?.state))
                        ? tr("所选日期已覆盖")
                        : tr("所选日期尚未完整同步")}
                    </Note>
                  </If>
                  <If when={connectable()}>
                    <Row>
                      <If when={syncAvailable() && !(props.backfill && syncing())}>
                        <Action
                          id="garmin-sync"
                          label={
                            retry()
                              ? tr("重试同步")
                              : props.owner.scope.type === "settings"
                                ? tr("同步")
                                : tr("同步所选日期")
                          }
                          variant="primary"
                          size="compact"
                          disabled={syncDisabled()}
                          run={sync}
                        />
                      </If>
                      <If when={props.backfill && managed() && syncing()}>
                        <Action
                          id="garmin-stop"
                          label={tr("停止同步")}
                          size="compact"
                          disabled={props.actions.pending()}
                          run={() => props.actions.run({ type: "stop-integration" })}
                        />
                      </If>
                      <Action
                        id="garmin-settings"
                        variant={
                          props.owner.scope.type === "settings"
                            ? "inline"
                            : status()?.connected
                              ? "ghost"
                              : "primary"
                        }
                        label={status()?.connected ? tr("连接设置") : tr("连接 Garmin")}
                        size="compact"
                        run={openSettings}
                        disabled={props.actions.pending()}
                      />
                    </Row>
                  </If>
                </>
              }
            >
              <View
                style={{
                  flexDirection: "row",
                  flexWrap: "wrap",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 8,
                }}
              >
                <View style={{ flex: 1, minWidth: 120 }}>
                  <TaskStatus
                    testID="garmin-sync-state"
                    variant="caption"
                    label={connectionLabel()}
                    state={state()}
                    progress={status()?.progress}
                  />
                </View>
                <If when={connectable()}>
                  <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
                    <If when={syncAvailable()}>
                      <Action
                        id="garmin-sync"
                        label={retry() ? tr("重试同步") : tr("同步")}
                        variant="inline"
                        size="compact"
                        disabled={syncDisabled()}
                        run={sync}
                      />
                    </If>
                    <If when={!status()?.connected || rejected()}>
                      <Action
                        id="garmin-settings"
                        label={status()?.connected ? tr("连接设置") : tr("连接 Garmin")}
                        variant="inline"
                        size="compact"
                        run={openSettings}
                        disabled={props.actions.pending()}
                      />
                    </If>
                  </View>
                </If>
              </View>
            </If>
          }
        >
          <View style={{ flexDirection: "row", alignItems: "center", gap: 12, paddingVertical: 4 }}>
            <View style={{ flex: 1, minWidth: 0, gap: 8 }}>
              <DesignText testID="garmin-sync-state" variant="title">
                {tr("Garmin 未连接")}
              </DesignText>
              <DesignText variant="subhead" tone="muted">
                {tr("连接后可同步睡眠、心率和活动数据。已有记录会保留。")}
              </DesignText>
              <Row>
                <Action
                  id="garmin-settings"
                  variant="primary"
                  label={tr("连接 Garmin")}
                  size="compact"
                  run={openSettings}
                  disabled={props.actions.pending()}
                />
              </Row>
            </View>
            <If when={windowSize().width / fontScale() >= 344}>
              <Watch />
            </If>
          </View>
        </If>
        <If when={props.backfill && managed() && status()?.connected && !syncing() && !rejected()}>
          <View style={{ alignItems: "flex-start" }}>
            <Action
              label={expanded() ? tr("收起历史补全") : tr("补全历史数据")}
              variant="inline"
              size="compact"
              id="garmin-backfill"
              run={() => expanded.set(!expanded())}
            />
          </View>
          <If when={expanded()}>
            <Note>{tr("分批同步更早日期，已保存的观测不会被清除。")}</Note>
            <Row>
              <Action
                label={tr("近 90 天")}
                id="garmin-backfill-90"
                variant="tonal"
                size="compact"
                disabled={props.actions.pending()}
                run={() =>
                  props.actions.run({
                    type: "run-integration",
                    task: "backfill",
                    input: { days: 90 },
                  })
                }
              />
              <Action
                label={tr("近一年")}
                id="garmin-backfill-365"
                variant="ghost"
                size="compact"
                disabled={props.actions.pending()}
                run={() =>
                  props.actions.run({
                    type: "run-integration",
                    task: "backfill",
                    input: { days: 365 },
                  })
                }
              />
            </Row>
          </If>
        </If>
      </If>
      <QueryContent query={props.status} />
    </View>
  );
}
