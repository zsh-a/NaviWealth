// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { measured, span, weight } from "./format";
import { chartable, intake } from "./health-format";
import { Period } from "./period";
import { Recovery } from "./recovery";

function dayAction(day: string): { day: string; action: string; payload: { day: string } } {
  return { day, action: `day-${day}`, payload: { day } };
}

function IntakeViews(health: NaviExtension.ReviewHealth, month: boolean): NaviExtension.View[] {
  const { daily } = health;
  const observed = daily.filter((row) => row.kcal !== null || row.weight_kg !== null);
  const points = daily.map((row) => ({ day: row.day, value: row.kcal }));
  const marks = daily.filter((row) => row.weight_kg !== null).map((row) => row.day);
  const maximum = Math.max(1, health.goal_kcal ?? 0, ...points.map((p) => p.value ?? 0));
  if (month && observed.length > 0 && maximum <= 1e12) {
    return [
      <calendar-heatmap
        label="月度摄入日历"
        unit="kcal"
        start={daily[0].day}
        values={points.map((p) => p.value)}
        max={maximum}
        day_actions={observed.map((row) => dayAction(row.day))}
        {...(marks.length > 0 ? { marks, mark_label: "有体重记录" } : {})}
      />,
      <text text="空白为未记录；体重标记表示有实测。点有记录的日期打开当天记录。" />,
    ];
  }
  if (observed.length === 0) {
    return [<text text="本期没有饮食或体重记录。" />];
  }
  const result: NaviExtension.View[] = [];
  if (chartable(points)) {
    const goal = health.goal_kcal;
    const reference =
      goal !== null && goal <= 1e12 ? { value: goal, label: "每日目标" } : undefined;
    result.push(<sparkline label="每日摄入" unit="kcal" points={points} reference={reference} />);
  } else {
    result.push(<text text="以下保留各日实测记录；未测日期不填零。" />);
  }
  // A whole month fits the view budget, but each native stack has a 24-child limit.
  for (let i = 0; i < observed.length; i += 16) {
    result.push(
      <stack>
        {observed.slice(i, i + 16).map((row) => (
          <button
            label={`${row.day} · ${measured(row.kcal, "kcal")} / ${measured(row.weight_kg, "kg", 1)}`}
            action={dayAction(row.day).action}
            payload={{ day: row.day }}
          />
        ))}
      </stack>,
    );
  }
  return result;
}

export function BodyPage({ summary }: { summary: NaviExtension.ReviewBodyDetail }): JSX.Element {
  const { health, trend } = summary;
  const { current, previous: prior } = health;
  return (
    <stack>
      <Period summary={summary} />
      <text text={`前期完整区间：${span(summary.previous_full)}`} />
      <card title="饮食与摄入">
        <metric value={intake(current)} caption="已记录日日均摄入" />
        <text
          text={`前期 ${intake(prior)} · 本期 ${current.logged_days} 天 / 前期 ${prior.logged_days} 天有饮食记录`}
        />
        {health.goal_kcal !== null ? (
          <text text={`当前每日目标 ${measured(health.goal_kcal, "kcal")}`} />
        ) : (
          <text text="尚未设置每日热量目标。" />
        )}
        <button label="查看与修改每日目标" action="open-calorie-goal" />
        {IntakeViews(health, summary.selection.period === "month")}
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
      <card title="体重与身体成分">
        <metric value={weight(current.weight_change_kg)} caption="所选周期体重趋势变化" />
        <text
          text={`前期 ${weight(prior.weight_change_kg)} · 本期 ${current.weight_days} 天 / 前期 ${prior.weight_days} 天有体重观测`}
        />
        {trend.latest && (
          <text text={`最近实测 ${trend.latest.day} · ${measured(trend.latest.kg, "kg", 1)}`} />
        )}
        <button label="查看体重与体脂趋势" action="open-body-trends" />
        <button label="身体资料与体脂算法" action="open-body-profile" />
      </card>
      <Recovery summary={summary} />
    </stack>
  );
}
