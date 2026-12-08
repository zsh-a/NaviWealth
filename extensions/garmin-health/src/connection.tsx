import type { NativePageProps, QueryResource } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, ActionRow, DesignText, Note, ResourceState, Row } from "naviwealth-sdk/ui";
import { signal, View } from "nsh";
import type { Range } from "./observations";
import { type Failure, rangeCovered, readState } from "./protocol";
import { type Actions, canConnect, canManage } from "./runtime";

const FAILURE: Record<Failure, string> = {
  "key-rejected": "Garmin 密钥被拒绝，请检查连接设置。",
  "rate-limited": "Garmin 请求受限，请稍后重试。",
  network: "无法连接 Garmin，请检查网络后重试。",
  unreadable: "Garmin 响应无法读取，请重试。",
};

export function statusLabel(status: NaviExtension.IntegrationStatus): string {
  if (status.error) {
    return FAILURE[status.error as Failure] ?? "Garmin 同步失败，请重试。";
  }
  if (status.running) {
    const progress = status.progress;
    return progress ? `正在同步 · ${progress.completed} / ${progress.total}` : "正在同步…";
  }
  if (!status.connected) {
    return "未连接 · 保留已有历史";
  }
  const day = readState(status.state).last_sync_day;
  return day ? `最近同步 · ${day}` : "已连接 · 等待首次同步";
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
      return "已保存连接 · 未授权同步";
    }
    return statusLabel(value);
  };
  const syncing = () => status()?.running === true;
  const rejected = () => status()?.error === "key-rejected";
  const canSync = () =>
    managed() && status()?.connected && !syncing() && !rejected() && !!props.range;
  const openSettings = () => props.actions.run({ type: "open-integration-credentials" });
  const sync = () => {
    if (canSync() && props.range) {
      props.actions.run({ type: "run-integration", task: "sync", input: props.range });
    }
  };
  return (
    <View style={{ gap: 4 }} testID="garmin-connection">
      <If when={status()}>
        <DesignText
          testID="garmin-sync-state"
          variant="caption"
          tone={status()?.error ? "danger" : "muted"}
        >
          {connectionLabel()}
        </DesignText>
        <If when={!props.compact}>
          <Note>
            {rangeCovered(props.range, props.today, readState(status()?.state))
              ? "所选日期已覆盖"
              : "所选日期尚未完整同步"}
          </Note>
        </If>
        <If when={connectable()}>
          <Row>
            <If when={canSync()}>
              <Action
                id="garmin-sync"
                label={status()?.error ? "重试同步" : props.compact ? "同步" : "同步所选日期"}
                variant="tonal"
                disabled={props.actions.pending()}
                run={sync}
              />
            </If>
            <If when={props.backfill && managed() && syncing()}>
              <Action
                id="garmin-stop"
                label="停止同步"
                disabled={props.actions.pending()}
                run={() => props.actions.run({ type: "stop-integration" })}
              />
            </If>
            <If when={!props.compact || !status()?.connected || rejected()}>
              <Action
                id="garmin-settings"
                label={status()?.connected ? "连接设置" : "连接 Garmin"}
                run={openSettings}
                disabled={props.actions.pending()}
              />
            </If>
          </Row>
        </If>
        <If when={props.backfill && managed() && status()?.connected && !syncing() && !rejected()}>
          <ActionRow
            label={expanded() ? "收起历史补全" : "补全历史数据"}
            id="garmin-backfill"
            run={() => expanded.set(!expanded())}
          />
          <If when={expanded()}>
            <Note>分批同步更早日期，已保存的观测不会被清除。</Note>
            <Row>
              <Action
                label="近 90 天"
                id="garmin-backfill-90"
                variant="tonal"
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
                label="近一年"
                id="garmin-backfill-365"
                variant="tonal"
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
      <If when={!managed() && !props.compact}>
        <Note>如需同步，请授权扩展连接服务并写入健康观测。</Note>
      </If>
      <ResourceState resource={props.status} />
    </View>
  );
}
