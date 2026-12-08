import type { NativePageProps, QueryResource } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, ActionRow, DesignText, Note, ResourceState, Row } from "naviwealth-sdk/ui";
import { signal, View } from "nsh";
import type { Range } from "./observations";
import { type Actions, canManage } from "./runtime";

const FAILURE: Record<
  Extract<NaviExtension.ReviewGarminState, { status: "failed" }>["reason"],
  string
> = {
  "key-rejected": "Garmin 密钥被拒绝，请检查连接设置。",
  "rate-limited": "Garmin 请求受限，请稍后重试。",
  network: "无法连接 Garmin，请检查网络后重试。",
  unreadable: "Garmin 响应无法读取，请重试。",
};

export function statusLabel(status: NaviExtension.GarminStatus): string {
  if (status.state.status === "failed") {
    return FAILURE[status.state.reason];
  }
  if (status.state.status === "syncing") {
    const progress = status.state.progress;
    return progress ? `正在同步 · ${progress.completed} / ${progress.total}` : "正在同步…";
  }
  if (!status.connected) {
    return "未连接 · 保留已有历史";
  }
  return status.last_sync_day ? `最近同步 · ${status.last_sync_day}` : "已连接 · 等待首次同步";
}

export function Connection(props: {
  owner: NativePageProps;
  actions: Actions;
  status: QueryResource<NaviExtension.GarminStatus>;
  range: Range | null;
  compact?: boolean;
  backfill?: boolean;
}) {
  const expanded = signal(false);
  const status = props.status.data;
  const managed = () => canManage(props.owner);
  const syncing = () => status()?.state.status === "syncing";
  const rejected = () => {
    const state = status()?.state;
    return state?.status === "failed" && state.reason === "key-rejected";
  };
  const canSync = () => status()?.connected && !syncing() && !rejected() && !!props.range;
  const openSettings = () => props.actions.run({ type: "open-garmin-settings" });
  const sync = () => {
    if (canSync() && props.range) {
      props.actions.run({ type: "sync-garmin", ...props.range });
    }
  };
  return (
    <View style={{ gap: 4 }} testID="garmin-connection">
      <If when={status()}>
        <DesignText
          testID="garmin-sync-state"
          variant="caption"
          tone={status()?.state.status === "failed" ? "danger" : "muted"}
        >
          {status() ? statusLabel(status() as NaviExtension.GarminStatus) : ""}
        </DesignText>
        <If when={!props.compact}>
          <Note>{status()?.covered ? "所选日期已覆盖" : "所选日期尚未完整同步"}</Note>
        </If>
        <If when={managed()}>
          <Row>
            <If when={canSync()}>
              <Action
                id="garmin-sync"
                label={
                  status()?.state.status === "failed"
                    ? "重试同步"
                    : props.compact
                      ? "同步"
                      : "同步所选日期"
                }
                variant="tonal"
                disabled={props.actions.pending()}
                run={sync}
              />
            </If>
            <If when={props.backfill && syncing()}>
              <Action
                id="garmin-stop"
                label="停止同步"
                disabled={props.actions.pending()}
                run={() => props.actions.run({ type: "stop-garmin-sync" })}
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
                run={() => props.actions.run({ type: "backfill-garmin", days: 90 })}
              />
              <Action
                label="近一年"
                id="garmin-backfill-365"
                variant="tonal"
                disabled={props.actions.pending()}
                run={() => props.actions.run({ type: "backfill-garmin", days: 365 })}
              />
            </Row>
          </If>
        </If>
      </If>
      <If when={!managed() && !props.compact}>
        <Note>如需同步，请在扩展权限中授权 Garmin 管理。</Note>
      </If>
      <ResourceState resource={props.status} />
    </View>
  );
}
