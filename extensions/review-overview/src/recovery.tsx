// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { measured } from "./format";
import { sleep } from "./health-format";

type Metric = keyof NaviExtension.ReviewGarminCounts;
const METRICS: { key: Metric; title: string; unit: string; decimals?: number }[] = [
  { key: "sleep_seconds", title: "平均睡眠", unit: "" },
  { key: "sleep_score", title: "睡眠评分", unit: "分" },
  { key: "resting_hr", title: "静息心率", unit: "bpm" },
  { key: "hrv_ms", title: "HRV", unit: "ms", decimals: 1 },
  { key: "body_battery_high", title: "身体电量峰值", unit: "分" },
  { key: "steps", title: "日均步数", unit: "步" },
  { key: "stress_avg", title: "平均压力", unit: "分" },
  { key: "burned_kcal", title: "日均消耗", unit: "kcal" },
];
const FAILURES: Record<
  Extract<NaviExtension.ReviewGarminState, { status: "failed" }>["reason"],
  string
> = {
  "key-rejected": "Garmin 凭据被拒绝，请检查连接设置。",
  "rate-limited": "Garmin 请求受限，请稍后重试。",
  network: "Garmin 网络请求失败，可重试。",
  unreadable: "Garmin 返回数据无法读取，可重试。",
};

function GarminStatus({ summary }: { summary: NaviExtension.ReviewBodyDetail }): JSX.Element {
  const { health, garmin } = summary;
  const state = garmin.state;
  return (
    <stack>
      <text text={`Garmin ${health.garmin_connected ? "已连接" : "未连接"}`} />
      <text
        text={`本期${health.garmin_covered ? "已覆盖" : "覆盖不足"} · 前期${garmin.previous_covered ? "已覆盖" : "覆盖不足"}`}
      />
      {state.status === "syncing" && (
        <text
          text={
            state.progress
              ? `同步中 ${state.progress.completed}/${state.progress.total}`
              : "Garmin 同步中…"
          }
        />
      )}
      {state.status === "failed" && <text text={FAILURES[state.reason]} />}
      {!garmin.sync_supported && <text text="所选本期与前期超出可同步日期范围。" />}
      {health.garmin_connected && garmin.sync_supported && state.status !== "syncing" && (
        <button
          label={state.status === "failed" ? "重试同步本期及前期" : "同步本期及前期"}
          action="sync-garmin"
        />
      )}
      <button label="Garmin 连接设置" action="open-garmin-settings" />
    </stack>
  );
}

export function Recovery({ summary }: { summary: NaviExtension.ReviewBodyDetail }): JSX.Element {
  const { health, garmin } = summary;
  const now = health.current.recovery;
  const prior = health.previous.recovery;
  const rows = METRICS.filter(
    ({ key }) => garmin.current_counts[key] > 0 || garmin.previous_counts[key] > 0,
  ).map(({ key, title, unit, decimals }) => {
    const format = (v: number | null) =>
      key === "sleep_seconds" ? sleep(v) : measured(v, unit, decimals);
    return {
      title,
      value: format(now[key]),
      sub: `本期 ${garmin.current_counts[key]} 天 · 前期 ${format(prior[key])}（${garmin.previous_counts[key]} 天）`,
    };
  });
  return (
    <card title="恢复与消耗">
      <GarminStatus summary={summary} />
      <text text={`本期 ${now.measured_days} 天 / 前期 ${prior.measured_days} 天有恢复数据。`} />
      {rows.length > 0 ? <list items={rows} /> : <text text="本期与前期均没有可用恢复观测。" />}
    </card>
  );
}
