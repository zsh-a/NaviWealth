// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

const FAILURE: Record<
  Extract<NaviExtension.ReviewGarminState, { status: "failed" }>["reason"],
  string
> = {
  "key-rejected": "Garmin 密钥无效，请检查连接设置。",
  "rate-limited": "Garmin 请求过于频繁，请稍后重试。",
  network: "无法连接 Garmin，请检查网络后重试。",
  unreadable: "无法读取 Garmin 响应，请重试。",
};
export function GarminPanel({
  status,
  from,
  to,
}: {
  status: NaviExtension.RecordGarminStatus;
  from: string;
  to: string;
}): JSX.Element {
  const flow = status.state;
  return (
    <section title="Garmin">
      {!status.connected ? (
        <text text="尚未连接 Garmin。" />
      ) : (
        <text
          text={
            status.covered ? "所选日期的 Garmin 数据已覆盖。" : "所选日期尚未完整同步 Garmin 数据。"
          }
        />
      )}
      {flow.status === "syncing" && (
        <text
          text={
            flow.progress
              ? `正在同步 Garmin · ${flow.progress.completed} / ${flow.progress.total}`
              : "正在同步 Garmin…"
          }
        />
      )}
      {flow.status === "failed" && <text text={FAILURE[flow.reason]} />}
      {status.connected && flow.status !== "syncing" && status.sync_supported && (
        <action-button
          variant="tonal"
          label={flow.status === "failed" ? "重试同步 Garmin" : "同步所选日期"}
          action="sync-garmin"
          payload={{ from, to }}
        />
      )}
      {status.connected && !status.sync_supported && (
        <text text="所选日期超出单次同步范围，请缩小区间。" />
      )}
      {status.connected && flow.status !== "syncing" && status.earlier && (
        <action-button
          variant="tonal"
          label={`加载更早 Garmin 数据 · ${status.earlier.from} — ${status.earlier.to}`}
          action="sync-garmin-earlier"
          payload={status.earlier}
        />
      )}
      <action-button variant="ghost" label="Garmin 设置" action="garmin-settings" />
    </section>
  );
}
