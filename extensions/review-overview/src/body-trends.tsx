// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { measured, span, weight } from "./format";
import { chartable, oneDecimal } from "./health-format";
import { periodLabel } from "./selection";

type Trend = NaviExtension.ReviewWeightTrend;
type Fat = Trend["fat"][number];
type Mode = "trend" | "raw" | "fat";
const PAGE_SIZE = 8;

function groups(fat: Fat[]): { algorithm: number; label: string; rows: Fat[] }[] {
  const by = new Map<number, { algorithm: number; label: string; rows: Fat[] }>();
  for (const item of fat) {
    const previous = by.get(item.algorithm);
    if (previous) {
      previous.rows.push(item);
    } else {
      by.set(item.algorithm, { algorithm: item.algorithm, label: item.label, rows: [item] });
    }
  }
  return [...by.values()].sort((a, b) => a.algorithm - b.algorithm);
}

function mode(state: Readonly<NaviExtension.State>, hasFat: boolean): Mode {
  const stored = state["chart-mode"];
  return stored === "raw" || (hasFat && stored === "fat") ? stored : "trend";
}

function WeightChart({ trend, mode }: { trend: Trend; mode: "trend" | "raw" }): JSX.Element {
  const useRolling = mode === "trend" && trend.points.some((row) => row.trend_kg !== null);
  const points = trend.points.map((row) => ({
    day: row.day,
    value: oneDecimal(useRolling ? row.trend_kg : row.kg),
  }));
  const goal = oneDecimal(trend.goal_kg);
  const reference = goal === null || goal > 1e12 ? undefined : { value: goal, label: "体重目标" };
  return (
    <stack>
      {mode === "trend" && !useRolling && <text text="趋势观测不足，显示原始实测值。" />}
      {chartable(points) ? (
        <sparkline
          label={useRolling ? "七日滚动体重趋势" : "实测体重"}
          unit="kg"
          points={points}
          reference={reference}
          inspect={true}
          connect_observed={!useRolling}
        />
      ) : (
        <text text="所选趋势区间没有可绘制的体重观测。" />
      )}
      <text
        text={
          useRolling
            ? "趋势由原生七日测量计算；缺测趋势保持断开。"
            : "仅连接实际实测点，未测日期不填值。"
        }
      />
    </stack>
  );
}

function FatChart({
  trend,
  state,
}: {
  trend: Trend;
  state: Readonly<NaviExtension.State>;
}): JSX.Element {
  const algorithms = groups(trend.fat);
  const index = Math.max(
    0,
    algorithms.findIndex((item) => item.algorithm === state["fat-algorithm"]),
  );
  const group = algorithms[index];
  if (!group) {
    return <text text="所选区间没有体脂测量。" />;
  }
  const byDay = new Map(group.rows.map((item) => [item.day, item.percent]));
  const points = trend.points.map((row) => ({
    day: row.day,
    value: oneDecimal(byDay.get(row.day) ?? null),
  }));
  const latest = group.rows[group.rows.length - 1];
  return (
    <stack>
      <text text={group.label} />
      <metric value={`${latest.percent.toFixed(1)} %`} caption={`最近体脂估计 · ${latest.day}`} />
      {group.rows.length > 1 && chartable(points) ? (
        <sparkline
          label="同算法体脂趋势"
          unit="%"
          points={points}
          inspect={true}
          connect_observed={true}
        />
      ) : (
        <text text="该算法只有一次可用估计；不绘制变化曲线。" />
      )}
      <text text="不同算法分别显示，不拼接为同一趋势。" />
      {index > 0 && (
        <button
          label="上一个体脂算法"
          action="fat-prev"
          payload={{ algorithm: algorithms[index - 1].algorithm }}
        />
      )}
      {index + 1 < algorithms.length && (
        <button
          label="下一个体脂算法"
          action="fat-next"
          payload={{ algorithm: algorithms[index + 1].algorithm }}
        />
      )}
      {algorithms.length > 1 && <text text={`算法 ${index + 1} / ${algorithms.length}`} />}
    </stack>
  );
}

function WeightDays({
  trend,
  state,
}: {
  trend: Trend;
  state: Readonly<NaviExtension.State>;
}): JSX.Element {
  const rows = [...trend.points].reverse().filter((row) => row.kg !== null);
  const stored = state["weight-offset"];
  const maxOffset = Math.max(0, Math.floor((rows.length - 1) / PAGE_SIZE) * PAGE_SIZE);
  const offset =
    typeof stored === "number" && Number.isInteger(stored) && stored >= 0
      ? Math.min(stored, maxOffset)
      : 0;
  const visible = rows.slice(offset, offset + PAGE_SIZE);
  return (
    <card title="实测日期">
      {rows.length > 0 ? (
        <text text={`第 ${offset + 1}–${offset + visible.length} / 共 ${rows.length} 次实测`} />
      ) : (
        <text text="所选区间没有实测体重。" />
      )}
      {visible.map((row) => (
        <button
          label={`${row.day} · ${measured(row.kg, "kg", 1)}`}
          action={`weight-day-${row.day}`}
          payload={{ day: row.day }}
        />
      ))}
      {offset > 0 && (
        <button
          label="上一页实测"
          action="weight-prev"
          payload={{ offset: Math.max(0, offset - PAGE_SIZE) }}
        />
      )}
      {offset + visible.length < rows.length && (
        <button label="下一页实测" action="weight-next" payload={{ offset: offset + PAGE_SIZE }} />
      )}
    </card>
  );
}

export function TrendsPage({
  summary,
  state,
}: {
  summary: NaviExtension.ReviewBodyDetail;
  state: Readonly<NaviExtension.State>;
}): JSX.Element {
  const { trend, days } = summary;
  const hasFat = trend.fat.length > 0;
  const selectedMode = mode(state, hasFat);
  return (
    <stack>
      <card title="体重与体脂趋势">
        <text text={`${periodLabel(summary.selection)} · 回顾至 ${summary.current.to}`} />
        <control
          control={{
            key: "trend-days",
            binding: "state",
            label: "趋势窗口",
            value: `days-${days}`,
            spec: {
              type: "chips",
              options: [
                { value: "days-30", label: "近 30 天" },
                { value: "days-90", label: "近 90 天" },
              ],
            },
          }}
        />
        <text text={span(trend)} />
        {trend.latest ? (
          <stack>
            <metric
              value={measured(trend.latest.kg, "kg", 1)}
              caption={`最近实测 · ${trend.latest.day}`}
            />
            {trend.latest.day < trend.from && <text text="最近实测早于所选趋势窗口。" />}
          </stack>
        ) : (
          <text text="过去 90 天没有实测体重。" />
        )}
        {trend.latest && (
          <button
            label="查看最近实测"
            action="open-latest-weight"
            payload={{ day: trend.latest.day }}
          />
        )}
        <list
          items={[
            { title: "窗口趋势变化", value: weight(trend.change_kg) },
            { title: "体重目标", value: measured(trend.goal_kg, "kg", 1) },
            { title: "趋势与目标差值", value: weight(trend.goal_delta_kg) },
          ]}
        />
        <button label="身体资料与体重目标" action="open-body-profile" />
      </card>
      <card title="观察曲线">
        <control
          control={{
            key: "chart-mode",
            binding: "state",
            label: "曲线",
            value: selectedMode,
            spec: {
              type: "chips",
              options: [
                { value: "trend", label: "体重趋势" },
                { value: "raw", label: "原始体重" },
                ...(hasFat ? [{ value: "fat", label: "体脂估计" }] : []),
              ],
            },
          }}
        />
        {selectedMode === "fat" ? (
          <FatChart trend={trend} state={state} />
        ) : (
          <WeightChart trend={trend} mode={selectedMode} />
        )}
        {!hasFat && <text text="所选趋势窗口没有体脂估计。" />}
      </card>
      <WeightDays trend={trend} state={state} />
    </stack>
  );
}
