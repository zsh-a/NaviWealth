// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { measured, span, weight } from "./format";

function intake(stats: NaviExtension.ReviewHealthStats): string {
  return measured(stats.average?.kcal ?? null, "kcal/日");
}

function sleep(seconds: number | null): string {
  if (seconds === null) {
    return "—";
  }
  const minutes = Math.round(seconds / 60);
  return `${Math.floor(minutes / 60)} 小时 ${minutes % 60} 分`;
}

function Recovery({ health }: { health: NaviExtension.ReviewHealth }): JSX.Element {
  const { current, previous } = health;
  const now = current.recovery;
  const prior = previous.recovery;
  const rows = [
    ["平均睡眠", sleep(now.sleep_seconds), sleep(prior.sleep_seconds)],
    ["睡眠评分", measured(now.sleep_score, "分"), measured(prior.sleep_score, "分")],
    ["静息心率", measured(now.resting_hr, "bpm"), measured(prior.resting_hr, "bpm")],
    ["HRV", measured(now.hrv_ms, "ms", 1), measured(prior.hrv_ms, "ms", 1)],
    [
      "身体电量峰值",
      measured(now.body_battery_high, "分"),
      measured(prior.body_battery_high, "分"),
    ],
    ["步数", measured(now.steps, "步/日"), measured(prior.steps, "步/日")],
    ["压力", measured(now.stress_avg, "分"), measured(prior.stress_avg, "分")],
    ["日均消耗", measured(now.burned_kcal, "kcal"), measured(prior.burned_kcal, "kcal")],
  ].filter(([, value, before]) => value !== "—" || before !== "—");
  return (
    <stack>
      <text
        text={`Garmin：本期 ${now.measured_days} 天 / 前期 ${prior.measured_days} 天有恢复数据；${health.garmin_covered ? "本期已覆盖" : "本期同步覆盖不足"}${health.garmin_connected ? "" : " · 未连接"}。`}
      />
      {rows.length > 0 && (
        <list
          items={rows.map(([title, value, before]) => ({ title, value, sub: `前期 ${before}` }))}
        />
      )}
      {(now.burned_days > 0 || prior.burned_days > 0) && (
        <text
          text={`消耗统计：本期 ${now.burned_days} 天 / 前期 ${prior.burned_days} 天有完整消耗数据。`}
        />
      )}
    </stack>
  );
}

export function Health({
  health,
  previous,
}: {
  health: NaviExtension.ReviewHealth;
  previous: NaviExtension.ReviewSpan;
}): JSX.Element {
  const { current, daily } = health;
  const prior = health.previous;
  const intakePoints = daily.map((row) => ({ day: row.day, value: row.kcal }));
  const weightPoints = daily.map((row) => ({ day: row.day, value: row.weight_kg }));
  return (
    <card title="身体">
      <text text={`前期完整区间：${span(previous)}`} />
      <metric value={intake(current)} caption="已记录日日均摄入" />
      <text
        text={`前期 ${intake(prior)} · 本期 ${current.logged_days} 天 / 前期 ${prior.logged_days} 天有饮食记录`}
      />
      {intakePoints.length >= 2 && intakePoints.some((point) => point.value !== null) && (
        <sparkline label="每日摄入" unit="kcal" points={intakePoints} />
      )}
      {current.average !== null && (
        <list
          items={[
            { title: "蛋白质", value: measured(current.average.protein_g, "g/日", 1) },
            { title: "碳水化合物", value: measured(current.average.carbs_g, "g/日", 1) },
            { title: "脂肪", value: measured(current.average.fat_g, "g/日", 1) },
          ]}
        />
      )}
      <metric value={weight(current.weight_change_kg)} caption="体重变化" />
      <text
        text={`前期 ${weight(prior.weight_change_kg)} · 本期 ${current.weight_days} 天 / 前期 ${prior.weight_days} 天有体重观测`}
      />
      {weightPoints.length >= 2 && weightPoints.some((point) => point.value !== null) && (
        <sparkline label="实测体重" unit="kg" points={weightPoints} />
      )}
      <Recovery health={health} />
      <button label="查看身体详情" action="open-body" />
    </card>
  );
}
