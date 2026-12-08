import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText, IconAction, Note, Section } from "naviwealth-sdk/ui";
import { View } from "nsh";

const GARMIN_FAILURE = {
  "key-rejected": "Garmin 密钥无效，请检查连接设置。",
  "rate-limited": "Garmin 请求过于频繁，请稍后重试。",
  network: "无法连接 Garmin，请检查网络后重试。",
  unreadable: "无法读取 Garmin 响应，请重试。",
};
export function GarminPanel(props: {
  status: NaviExtension.RecordGarminStatus;
  from: string;
  to: string;
  run: (target: NaviExtension.RecordUtilityTarget) => void;
}) {
  const status = () => props.status;
  const state = () => status().state;
  return (
    <Section>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 6 }}>
        <View style={{ flex: 1, gap: 2 }}>
          <DesignText variant="headline">Garmin</DesignText>
          <Note>
            {!status().connected
              ? "尚未连接 Garmin。"
              : status().covered
                ? "所选日期的 Garmin 数据已覆盖。"
                : "所选日期尚未完整同步 Garmin 数据。"}
          </Note>
        </View>
        <IconAction
          icon="settings"
          label="Garmin 设置"
          id="garmin-settings"
          run={() => props.run({ type: "garmin-settings" })}
        />
      </View>
      {() => {
        const flow = state();
        if (flow.status === "syncing") {
          return (
            <Note>
              正在同步 Garmin
              {flow.progress ? ` · ${flow.progress.completed} / ${flow.progress.total}` : "…"}
            </Note>
          );
        }
        if (flow.status === "failed") {
          return <Note error>{GARMIN_FAILURE[flow.reason]}</Note>;
        }
        return null;
      }}
      {status().connected && state().status !== "syncing" && status().sync_supported && (
        <Action
          id="sync-garmin"
          label={state().status === "failed" ? "重试同步 Garmin" : "同步所选日期"}
          run={() => props.run({ type: "sync-garmin", from: props.from, to: props.to })}
        />
      )}
      {status().connected && !status().sync_supported && (
        <Note>所选日期超出单次同步范围，请缩小区间。</Note>
      )}
      {() => {
        const earlier = status().earlier;
        return status().connected && state().status !== "syncing" && earlier ? (
          <Action
            id="sync-garmin-earlier"
            label={`加载更早 Garmin 数据 · ${earlier.from} — ${earlier.to}`}
            run={() => props.run({ type: "sync-garmin", ...earlier })}
          />
        ) : null;
      }}
    </Section>
  );
}
