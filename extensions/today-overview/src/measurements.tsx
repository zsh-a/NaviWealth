import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

type Summary = NaviExtension.TodaySummary;
function measured(value: number, unit: string, decimals = 0): string {
  return `${value.toFixed(decimals)} ${unit}`;
}
function signed(value: number, unit: string, decimals = 0): string {
  const sign = value < 0 ? "−" : value > 0 ? "+" : "";
  return `${sign}${Math.abs(value).toFixed(decimals)} ${unit}`;
}
function sleepTime(seconds: number): string {
  const minutes = Math.round(seconds / 60);
  return `${Math.floor(minutes / 60)} 小时 ${minutes % 60} 分`;
}

export function Intake({ summary }: { summary: Summary }): JSX.Element {
  const { nutrition, goal_kcal: goal } = summary;
  const progress = nutrition !== null && goal !== null && goal > 0 ? nutrition.kcal / goal : null;
  return (
    <card title="今日摄入">
      <metric
        value={nutrition === null ? "—" : measured(nutrition.kcal, "kcal")}
        caption={nutrition === null ? "尚未记录饮食" : `${nutrition.meals} 餐饮食记录`}
      />
      {progress !== null && (
        <progress
          label="热量目标进度"
          value={progress > 1 ? 10001 : Math.round(progress * 10000)}
          max={10000}
          over={progress > 1}
          display={progress > 1 ? "已超目标" : `${Math.round(progress * 100)}%`}
        />
      )}
      {nutrition !== null && goal !== null && (
        <text
          text={
            nutrition.kcal > goal
              ? `超出目标 ${measured(nutrition.kcal - goal, "kcal")}`
              : `距目标 ${measured(goal - nutrition.kcal, "kcal")}`
          }
        />
      )}
      <button
        label={goal === null ? "设置每日热量目标" : `每日目标 ${measured(goal, "kcal")} · 修改`}
        action="calorie-goal"
      />
      {nutrition !== null && (
        <list
          items={[
            { title: "蛋白质", value: measured(nutrition.protein_g, "g", 1) },
            { title: "碳水", value: measured(nutrition.carbs_g, "g", 1) },
            { title: "脂肪", value: measured(nutrition.fat_g, "g", 1) },
          ]}
        />
      )}
    </card>
  );
}

export function Spending({ summary }: { summary: Summary }): JSX.Element {
  return (
    <card title="今日支出">
      {summary.spending.length > 0 ? (
        <list
          items={summary.spending.map(({ currency, minor }) => ({
            title: currency,
            value: formatNativeAmount(minor, currency),
          }))}
        />
      ) : (
        <text text={summary.ledger_present ? "今日没有已记录的支出。" : "尚未记录账本交易。"} />
      )}
      <button label="查看今日支出记录" action="spending" />
    </card>
  );
}

export function Body({ summary }: { summary: Summary }): JSX.Element {
  const body = summary.body;
  return (
    <card title="身体">
      {body === null ? (
        <text text="尚未记录体重。" />
      ) : (
        [
          <metric value={measured(body.kg, "kg", 1)} caption={`最近体重 · ${body.day}`} />,
          <list
            items={[
              {
                title: "近一周变化",
                value:
                  body.weekly_change_kg === null ? "—" : signed(body.weekly_change_kg, "kg", 1),
              },
              { title: "BMI", value: body.bmi === null ? "—" : body.bmi.toFixed(1) },
              {
                title: "体脂率",
                value:
                  body.body_fat_percent === null ? "—" : `${body.body_fat_percent.toFixed(1)}%`,
              },
            ]}
          />,
          <button label="查看身体指标" action="body" />,
        ]
      )}
      <button label="记录体重" action="log-weight" />
      {summary.scale_available && <button label="打开体脂秤" action="scale" />}
    </card>
  );
}

const FAILURE: Record<
  Extract<NaviExtension.ReviewGarminState, { status: "failed" }>["reason"],
  string
> = {
  "key-rejected": "Garmin 密钥无效，请检查连接设置。",
  "rate-limited": "Garmin 请求过于频繁，请稍后重试。",
  network: "无法连接 Garmin，请检查网络后重试。",
  unreadable: "无法读取 Garmin 响应，请重试。",
};
export function Garmin({ summary }: { summary: Summary }): JSX.Element {
  const { connected, state, summary: day, last_sync_day: lastSync } = summary.garmin;
  const rows: { title: string; value: string }[] = [];
  if (day !== null) {
    if (day.sleep_seconds !== undefined) {
      rows.push({ title: "睡眠", value: sleepTime(day.sleep_seconds) });
    }
    if (day.sleep_score !== undefined) {
      rows.push({ title: "睡眠评分", value: String(day.sleep_score) });
    }
    if (day.body_battery_high !== undefined) {
      rows.push({ title: "身体能量峰值", value: String(day.body_battery_high) });
    }
    if (day.resting_hr !== undefined) {
      rows.push({ title: "静息心率", value: measured(day.resting_hr, "bpm") });
    }
    if (day.hrv_ms !== undefined) {
      rows.push({ title: "心率变异性", value: measured(day.hrv_ms, "ms", 1) });
    }
    if (day.steps !== undefined) {
      rows.push({ title: "步数", value: measured(day.steps, "步") });
    }
    if (day.stress_avg !== undefined) {
      rows.push({ title: "平均压力", value: day.stress_avg.toFixed(0) });
    }
    if (day.burned_kcal !== undefined) {
      rows.push({ title: "总消耗", value: measured(day.burned_kcal, "kcal") });
      if (summary.nutrition !== null) {
        rows.push({
          title: "摄入与消耗净差",
          value: signed(summary.nutrition.kcal - day.burned_kcal, "kcal"),
        });
      }
    }
  }
  return (
    <card title="Garmin">
      {!connected && <text text="尚未连接 Garmin。" />}
      {state.status === "syncing" && (
        <text
          text={
            state.progress === null
              ? "正在同步 Garmin…"
              : `正在同步 Garmin · ${state.progress.completed} / ${state.progress.total}`
          }
        />
      )}
      {state.status === "failed" && <text text={FAILURE[state.reason]} />}
      {lastSync !== null && <text text={`最近同步 · ${lastSync}`} />}
      {rows.length > 0 ? (
        <list items={rows} />
      ) : (
        connected && state.status !== "syncing" && <text text="今日尚无 Garmin 测量。" />
      )}
      {(connected || day !== null) && <button label="查看 Garmin 详情" action="garmin" />}
      {connected &&
        state.status !== "syncing" &&
        !(state.status === "failed" && state.reason === "key-rejected") && (
          <button
            label={state.status === "failed" ? "重试同步 Garmin" : "同步今日 Garmin"}
            action="sync-garmin"
          />
        )}
      <button label={connected ? "Garmin 设置" : "连接 Garmin"} action="garmin-settings" />
    </card>
  );
}
