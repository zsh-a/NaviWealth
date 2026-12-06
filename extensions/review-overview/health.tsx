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

function chartable(points: { value: number | null }[]): boolean {
  return (
    points.length >= 2 &&
    points.some((p) => p.value !== null) &&
    points.every((p) => p.value === null || (Number.isFinite(p.value) && Math.abs(p.value) <= 1e12))
  );
}

function dayAction(day: string): { day: string; action: string; payload: { day: string } } {
  return { day, action: `day-${day}`, payload: { day } };
}

function IntakeChart({
  health,
  month,
}: {
  health: NaviExtension.ReviewHealth;
  month: boolean;
}): JSX.Element {
  const { daily } = health;
  const observed = daily.filter((row) => row.kcal !== null || row.weight_kg !== null);
  const points = daily.map((row) => ({ day: row.day, value: row.kcal }));
  const marks = daily.filter((row) => row.weight_kg !== null).map((row) => row.day);
  const maximum = Math.max(1, health.goal_kcal ?? 0, ...points.map((p) => p.value ?? 0));
  if (month && observed.length > 0 && maximum <= 1e12) {
    return (
      <stack>
        <calendar-heatmap
          label="月度摄入日历"
          unit="kcal"
          start={daily[0].day}
          values={points.map((p) => p.value)}
          max={maximum}
          day_actions={observed.map((row) => dayAction(row.day))}
          {...(marks.length > 0 ? { marks, mark_label: "有体重记录" } : {})}
        />
        <text text="空白为未记录；体重标记表示有实测。点有记录的日期打开当天记录。" />
      </stack>
    );
  }
  return (
    <stack>
      {chartable(points) ? (
        <sparkline label="每日摄入" unit="kcal" points={points} />
      ) : (
        observed.length > 0 && <text text="以下保留各日实测记录；未测日期不填零。" />
      )}
      {observed.length === 0 && <text text="本期没有饮食或体重记录。" />}
      {observed.slice(0, 7).map((row) => (
        <button
          label={`${row.day} · ${measured(row.kcal, "kcal")} / ${measured(row.weight_kg, "kg", 1)}`}
          action={dayAction(row.day).action}
          payload={{ day: row.day }}
        />
      ))}
      {observed.length > 7 && <text text="更多记录见原生身体详情。" />}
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
  const { current } = health;
  const prior = health.previous;
  return (
    <card title="身体">
      <text text={`前期完整区间：${span(previous)}`} />
      <list
        items={[
          {
            title: "已记录日的平均摄入",
            value: intake(current),
            sub: `本期 ${current.logged_days} 天 / 前期 ${prior.logged_days} 天`,
          },
          {
            title: "体重变化",
            value: weight(current.weight_change_kg),
            sub: `本期 ${current.weight_days} 天有实测`,
          },
          ...(current.recovery.sleep_seconds === null
            ? []
            : [{ title: "平均睡眠", value: sleep(current.recovery.sleep_seconds) }]),
        ]}
      />
      <button label="查看身体详情" action="open-body" />
    </card>
  );
}

export function BodyDetail({ summary }: { summary: NaviExtension.ReviewSummary }): JSX.Element {
  const health = summary.health;
  if (!health) {
    return <text text="当前没有获得身体汇总。" />;
  }
  const { current, daily } = health;
  const prior = health.previous;
  const weightPoints = daily.map((row) => ({ day: row.day, value: row.weight_kg }));
  return (
    <stack>
      <text text={`前期完整区间：${span(summary.previous_full)}`} />
      <card title="饮食与摄入">
        <metric value={intake(current)} caption="已记录日日均摄入" />
        <text
          text={`前期 ${intake(prior)} · 本期 ${current.logged_days} 天 / 前期 ${prior.logged_days} 天有饮食记录`}
        />
        {health.goal_kcal !== null && (
          <text text={`当前每日目标 ${measured(health.goal_kcal, "kcal")}`} />
        )}
        <IntakeChart health={health} month={summary.selection.period === "month"} />
        {current.average !== null && (
          <list
            items={[
              { title: "蛋白质", value: measured(current.average.protein_g, "g/日", 1) },
              { title: "碳水化合物", value: measured(current.average.carbs_g, "g/日", 1) },
              { title: "脂肪", value: measured(current.average.fat_g, "g/日", 1) },
            ]}
          />
        )}
      </card>
      <card title="体重">
        <metric value={weight(current.weight_change_kg)} caption="体重趋势变化" />
        <text
          text={`前期 ${weight(prior.weight_change_kg)} · 本期 ${current.weight_days} 天 / 前期 ${prior.weight_days} 天有体重观测`}
        />
        {chartable(weightPoints) && <sparkline label="实测体重" unit="kg" points={weightPoints} />}
      </card>
      <card title="恢复与消耗">
        <Recovery health={health} />
      </card>
      <button label="打开原生身体 · 完整曲线与身体成分" action="open-native" />
    </stack>
  );
}
