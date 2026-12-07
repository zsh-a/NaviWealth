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

function IntakeFigure({ summary }: { summary: Summary }): JSX.Element {
  const nutrition = summary.nutrition;
  return (
    <figure
      label="今日摄入"
      value={nutrition === null ? "—" : measured(nutrition.kcal, "kcal")}
      scale="display"
      caption={nutrition === null ? "尚未记录饮食" : `${nutrition.meals} 餐饮食记录`}
    />
  );
}

function SpendingFigure({ summary }: { summary: Summary }): JSX.Element {
  const [first, ...rest] = summary.spending;
  return (
    <stack>
      <figure
        label="今日支出"
        value={first ? formatNativeAmount(first.minor, first.currency) : "—"}
        scale="lead"
      />
      {rest.map(({ currency, minor }) => (
        <figure label={currency} value={formatNativeAmount(minor, currency)} scale="tile" />
      ))}
      <action-button label="查看今日支出记录" action="spending" variant="ghost" />
    </stack>
  );
}

/** V5 glance: the daily figures share one horizontal plane. The goal and
 * macro line belong to the intake below it, not a separate card. */
export function Glance({ summary }: { summary: Summary }): JSX.Element {
  const { nutrition, goal_kcal: goal } = summary;
  const progress = nutrition !== null && goal !== null && goal > 0 ? nutrition.kcal / goal : null;
  return (
    <section>
      {summary.ledger_present || summary.spending.length > 0 ? (
        <row>
          <IntakeFigure summary={summary} />
          <SpendingFigure summary={summary} />
        </row>
      ) : (
        <IntakeFigure summary={summary} />
      )}
      {progress !== null && (
        <progress
          label="热量目标进度"
          value={progress > 1 ? 10001 : Math.round(progress * 10000)}
          max={10000}
          over={progress > 1}
          display={progress > 1 ? "已超目标" : `${Math.round(progress * 100)}%`}
        />
      )}
      <row>
        <action-button
          label={goal === null ? "设置每日热量目标" : `每日目标 ${measured(goal, "kcal")} · 修改`}
          action="calorie-goal"
          variant="ghost"
          icon="edit"
        />
        {nutrition !== null && goal !== null && (
          <text
            text={
              nutrition.kcal > goal
                ? `超出目标 ${measured(nutrition.kcal - goal, "kcal")}`
                : `距目标 ${measured(goal - nutrition.kcal, "kcal")}`
            }
          />
        )}
      </row>
      {nutrition !== null && (
        <row>
          <figure label="蛋白质" value={measured(nutrition.protein_g, "g", 1)} scale="tile" />
          <figure label="碳水" value={measured(nutrition.carbs_g, "g", 1)} scale="tile" />
          <figure label="脂肪" value={measured(nutrition.fat_g, "g", 1)} scale="tile" />
        </row>
      )}
    </section>
  );
}

export function Body({ summary }: { summary: Summary }): JSX.Element {
  const body = summary.body;
  return (
    <section title="身体">
      {body === null ? (
        <text text="尚未记录体重。" />
      ) : (
        [
          <row>
            <figure
              value={measured(body.kg, "kg", 1)}
              label="体重"
              scale="tile"
              caption={
                body.weekly_change_kg === null ? undefined : signed(body.weekly_change_kg, "kg", 1)
              }
            />
            <figure
              label="体脂率"
              value={body.body_fat_percent === null ? "—" : `${body.body_fat_percent.toFixed(1)}%`}
              scale="tile"
            />
            <figure
              label="BMI"
              value={body.bmi === null ? "—" : body.bmi.toFixed(1)}
              scale="tile"
            />
          </row>,
          <action-row label="查看身体指标" subtitle={`最近体重 · ${body.day}`} action="body" />,
        ]
      )}
      <row>
        <action-button label="记录体重" action="log-weight" variant="ghost" icon="weight" />
        {summary.scale_available && (
          <action-button label="打开体脂秤" action="scale" variant="ghost" />
        )}
      </row>
    </section>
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
    <section title="Garmin">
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
      {rows.length > 0
        ? Array.from({ length: Math.ceil(rows.length / 3) }, (_, offset) => (
            <row>
              {rows.slice(offset * 3, offset * 3 + 3).map(({ title, value }) => (
                <figure label={title} value={value} scale="tile" />
              ))}
            </row>
          ))
        : connected && state.status !== "syncing" && <text text="今日尚无 Garmin 测量。" />}
      {(connected || day !== null) && (
        <action-row label="查看 Garmin 详情" action="garmin" icon="garmin" />
      )}
      {connected &&
        state.status !== "syncing" &&
        !(state.status === "failed" && state.reason === "key-rejected") && (
          <action-button
            label={state.status === "failed" ? "重试同步 Garmin" : "同步今日 Garmin"}
            action="sync-garmin"
            variant="ghost"
          />
        )}
      <action-button
        label={connected ? "Garmin 设置" : "连接 Garmin"}
        action="garmin-settings"
        variant="ghost"
        icon="settings"
      />
    </section>
  );
}
