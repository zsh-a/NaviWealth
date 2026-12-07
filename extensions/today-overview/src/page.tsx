import { signal, View } from "nsh";
import { Contribution } from "../../native-sdk/contributions";
import { amount, kindNames, recordValue } from "../../native-sdk/format";
import { command, type NativePageProps, useQuery } from "../../native-sdk/runtime";
import {
  Action,
  ActionRow,
  Figure,
  Note,
  palette,
  ResourceState,
  Row,
  Section,
} from "../../native-sdk/ui";

const ID = "today-overview";
const PAGE_SIZE = 6;
type Summary = NaviExtension.TodaySummary;

function measure(value: number, unit: string, decimals = 0) {
  return `${value.toFixed(decimals).replace(/^-/, "−")} ${unit}`;
}

function Garmin(props: { summary: Summary; action: (target: NaviExtension.TodayAction) => void }) {
  return () => {
    const g = props.summary.garmin;
    const day = g.summary;
    const rows: [string, string][] = [];
    if (day) {
      if (day.sleep_seconds !== undefined) {
        const minutes = Math.round(day.sleep_seconds / 60);
        rows.push(["睡眠", `${Math.floor(minutes / 60)} 小时 ${minutes % 60} 分`]);
      }
      if (day.sleep_score !== undefined) {
        rows.push(["睡眠评分", String(day.sleep_score)]);
      }
      if (day.body_battery_high !== undefined) {
        rows.push(["身体能量峰值", String(day.body_battery_high)]);
      }
      if (day.resting_hr !== undefined) {
        rows.push(["静息心率", measure(day.resting_hr, "bpm")]);
      }
      if (day.hrv_ms !== undefined) {
        rows.push(["心率变异性", measure(day.hrv_ms, "ms", 1)]);
      }
      if (day.steps !== undefined) {
        rows.push(["步数", measure(day.steps, "步")]);
      }
      if (day.stress_avg !== undefined) {
        rows.push(["平均压力", day.stress_avg.toFixed(0)]);
      }
      if (day.burned_kcal !== undefined) {
        rows.push(["总消耗", measure(day.burned_kcal, "kcal")]);
        if (props.summary.nutrition) {
          rows.push([
            "摄入与消耗净差",
            measure(props.summary.nutrition.kcal - day.burned_kcal, "kcal"),
          ]);
        }
      }
    }
    const failure = {
      "key-rejected": "Garmin 密钥无效，请检查连接设置。",
      "rate-limited": "Garmin 请求过于频繁，请稍后重试。",
      network: "无法连接 Garmin，请检查网络后重试。",
      unreadable: "无法读取 Garmin 响应，请重试。",
    };
    return (
      <Section title="Garmin">
        {!g.connected && <Note>尚未连接 Garmin。</Note>}
        {g.state.status === "syncing" && (
          <Note>
            正在同步 Garmin
            {g.state.progress
              ? ` · ${g.state.progress.completed} / ${g.state.progress.total}`
              : "…"}
          </Note>
        )}
        {g.state.status === "failed" && <Note error>{failure[g.state.reason]}</Note>}
        {g.last_sync_day && <Note>最近同步 · {g.last_sync_day}</Note>}
        {Array.from({ length: Math.ceil(rows.length / 3) }, (_, i) => (
          <Row>
            {rows.slice(i * 3, i * 3 + 3).map(([label, value]) => (
              <Figure label={label} value={value} />
            ))}
          </Row>
        ))}
        {rows.length === 0 && g.connected && g.state.status !== "syncing" && (
          <Note>今日尚无 Garmin 测量。</Note>
        )}
        {(g.connected || day) && (
          <ActionRow label="查看 Garmin 详情" id="garmin" run={() => props.action("garmin")} />
        )}
        {g.connected &&
          g.state.status !== "syncing" &&
          !(g.state.status === "failed" && g.state.reason === "key-rejected") && (
            <Action
              label={g.state.status === "failed" ? "重试同步 Garmin" : "同步今日 Garmin"}
              id="sync-garmin"
              run={() => props.action("sync-garmin")}
            />
          )}
        <Action
          label={g.connected ? "Garmin 设置" : "连接 Garmin"}
          id="garmin-settings"
          run={() => props.action("garmin-settings")}
        />
      </Section>
    );
  };
}

function Glance(props: { summary: Summary; action: (target: NaviExtension.TodayAction) => void }) {
  return () => {
    const p = palette();
    const s = props.summary;
    const nutrition = s.nutrition;
    const goal = s.goal_kcal;
    return (
      <Section>
        <Row>
          <Figure
            label="今日摄入"
            value={nutrition ? measure(nutrition.kcal, "kcal") : "—"}
            large
            caption={nutrition ? `${nutrition.meals} 餐饮食记录` : "尚未记录饮食"}
          />
          {(s.ledger_present || s.spending.length > 0) && (
            <View style={{ flex: 1, gap: 4 }}>
              <Figure
                label="今日支出"
                value={s.spending[0] ? amount(s.spending[0].minor, s.spending[0].currency) : "—"}
              />
              {s.spending.slice(1).map((item) => (
                <Figure label={item.currency} value={amount(item.minor, item.currency)} />
              ))}
              <Action label="查看今日支出记录" id="spending" run={() => props.action("spending")} />
            </View>
          )}
        </Row>
        {nutrition && goal !== null && goal > 0 && (
          <>
            <View
              accessibilityLabel="热量目标进度"
              style={{ height: 6, borderRadius: 6, backgroundColor: p().well, overflow: "hidden" }}
            >
              <View
                style={{
                  height: 6,
                  width: `${Math.min(100, (nutrition.kcal / goal) * 100)}%`,
                  backgroundColor: nutrition.kcal > goal ? p().caution : p().positive,
                  borderRadius: 6,
                }}
              />
            </View>
            <Note>
              {nutrition.kcal > goal
                ? `超出目标 ${measure(nutrition.kcal - goal, "kcal")}`
                : `距目标 ${measure(goal - nutrition.kcal, "kcal")}`}
            </Note>
          </>
        )}
        <Action
          id="calorie-goal"
          label={goal === null ? "设置每日热量目标" : `每日目标 ${measure(goal, "kcal")} · 修改`}
          run={() => props.action("calorie-goal")}
        />
        {nutrition && (
          <Row>
            <Figure label="蛋白质" value={measure(nutrition.protein_g, "g", 1)} />
            <Figure label="碳水" value={measure(nutrition.carbs_g, "g", 1)} />
            <Figure label="脂肪" value={measure(nutrition.fat_g, "g", 1)} />
          </Row>
        )}
      </Section>
    );
  };
}

function Body(props: { summary: Summary; action: (target: NaviExtension.TodayAction) => void }) {
  return () => {
    const b = props.summary.body;
    return (
      <Section title="身体">
        {b ? (
          <>
            <Row>
              <Figure
                label="体重"
                value={measure(b.kg, "kg", 1)}
                caption={
                  b.weekly_change_kg === null
                    ? undefined
                    : (b.weekly_change_kg > 0 ? "+" : "") + measure(b.weekly_change_kg, "kg", 1)
                }
              />
              <Figure
                label="体脂率"
                value={b.body_fat_percent === null ? "—" : `${b.body_fat_percent.toFixed(1)}%`}
              />
              <Figure label="BMI" value={b.bmi === null ? "—" : b.bmi.toFixed(1)} />
            </Row>
            <ActionRow
              label="查看身体指标"
              subtitle={`最近体重 · ${b.day}`}
              id="body"
              run={() => props.action("body")}
            />
          </>
        ) : (
          <Note>尚未记录体重。</Note>
        )}
        <Row>
          <Action label="记录体重" id="log-weight" run={() => props.action("log-weight")} />
          {props.summary.scale_available && (
            <Action label="打开体脂秤" id="scale" run={() => props.action("scale")} />
          )}
        </Row>
      </Section>
    );
  };
}

export function Page(props: NativePageProps) {
  if (!props.granted.includes("read-today")) {
    return <Note>请授权读取今日汇总。可在扩展权限中更改授权。</Note>;
  }
  const canReadRecords = props.granted.includes("read-records");
  const offset = signal(0);
  const error = signal<string | null>(null);
  const enabled = () => props.active !== false;
  const data = useQuery<Summary>(
    ID,
    () => props.scope,
    () => ({ type: "today-summary" }),
    enabled,
  );
  const records = useQuery<NaviExtension.RecordsResult>(
    ID,
    () => props.scope,
    () => {
      const s = data.data();
      return s && !s.first_use && canReadRecords
        ? {
            type: "records",
            from: s.day,
            to: s.day,
            kinds: ["transaction", "meal", "event"],
            search: null,
            weights_only: false,
            page: { offset: offset(), limit: PAGE_SIZE },
          }
        : null;
    },
    enabled,
  );
  function run(intent: NaviExtension.Command) {
    error.set(null);
    void command(ID, props.scope, intent).catch((e: unknown) => error.set(String(e)));
  }
  const action = (target: NaviExtension.TodayAction) => run({ type: "today-action", target });
  return (
    <View testID="native-today-overview" style={{ gap: 20 }}>
      <ResourceState resource={data} />
      {error() && <Note error>{error()}</Note>}
      {() => {
        const s = data.data();
        if (!s) {
          return null;
        }
        return (
          <>
            <Note>{s.day}</Note>
            {s.pending_count > 0 && (
              <Section glass>
                <ActionRow
                  label={`${s.pending_count} 条待确认`}
                  subtitle="确认后才写入"
                  id="records"
                  run={() => action("records")}
                />
                <Note>{s.pending_names.join("、")}</Note>
              </Section>
            )}
            {s.first_use && (
              <Section glass title="从第一条记录开始">
                <Note>说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。</Note>
                <Action primary label="开始记录" id="new-entry" run={() => action("new-entry")} />
              </Section>
            )}
            {s.review_ready && !s.first_use && (
              <Section glass>
                <ActionRow
                  label="上周回顾已就绪"
                  subtitle="查看上周记录的变化与解读。"
                  id="review"
                  run={() => action("review")}
                />
              </Section>
            )}
            <Glance summary={s} action={action} />
            <Body summary={s} action={action} />
            <Garmin summary={s} action={action} />
            <Contribution kind="today" extension={ID} scope={props.scope} />
            {!s.first_use && (
              <Action label="新增记录" id="new-entry" run={() => action("new-entry")} />
            )}
            {!s.first_use && (
              <Section title="今日记录">
                {!canReadRecords && <Note>请授权读取今日记录，可在扩展权限中更改授权。</Note>}
                <ResourceState resource={records} />
                {() => {
                  const page = records.data()?.page;
                  if (!page) {
                    return null;
                  }
                  return (
                    <>
                      <Note>共 {page.total} 条记录</Note>
                      {page.items.map((row, index) => (
                        <ActionRow
                          label={row.title || kindNames[row.record.kind]}
                          subtitle={[row.time, kindNames[row.record.kind]]
                            .filter(Boolean)
                            .join(" · ")}
                          value={recordValue(row)}
                          id={`record-${index}`}
                          disabled={!row.actions.length}
                          run={() =>
                            run({
                              type: "record-action",
                              record: row.record,
                              action: row.actions[0],
                            })
                          }
                        />
                      ))}
                      {page.total === 0 && <Note>今日尚无记录。</Note>}
                      {page.items.length > 0 && (
                        <Note>
                          第 {page.offset + 1}–{page.offset + page.items.length} / 共 {page.total}{" "}
                          条记录
                        </Note>
                      )}
                      <Row>
                        {page.offset > 0 && (
                          <Action
                            label="上一页记录"
                            id="records-prev"
                            run={() => offset.set(Math.max(0, page.offset - page.limit))}
                          />
                        )}
                        {page.offset + page.items.length < page.total && (
                          <Action
                            label="下一页记录"
                            id="records-next"
                            run={() => offset.set(page.offset + page.limit)}
                          />
                        )}
                      </Row>
                    </>
                  );
                }}
              </Section>
            )}
            {!s.account_ready && (
              <ActionRow
                label="配置模型账户"
                subtitle="配置后可使用 AI 识别与解读。"
                id="setup-model"
                run={() => action("settings")}
              />
            )}
          </>
        );
      }}
    </View>
  );
}
