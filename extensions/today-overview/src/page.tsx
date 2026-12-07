import { fontScale, locale, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { Contribution, TodaySuggestions } from "../../native-sdk/contributions";
import { amount, civilDate, kindNames, recordValue } from "../../native-sdk/format";
import { command, type NativePageProps, useQuery } from "../../native-sdk/runtime";
import {
  Action,
  ActionRow,
  DesignIcon,
  DesignText,
  Figure,
  Hairline,
  IconAction,
  Metric,
  Note,
  palette,
  ResourceState,
  Row,
  Screen,
  Section,
  Surface,
} from "../../native-sdk/ui";

const ID = "today-overview";
const PAGE_SIZE = 6;
type Summary = NaviExtension.TodaySummary;

function measure(value: number, unit: string, decimals = 0) {
  return `${value.toFixed(decimals).replace(/^-/, "−")} ${unit}`;
}

function wideMetrics() {
  return fontScale() <= 1.2 && windowSize().width / fontScale() >= 350;
}

function Garmin(props: { summary: Summary; action: (target: NaviExtension.TodayAction) => void }) {
  return () => {
    const g = props.summary.garmin;
    const day = g.summary;
    const columns = windowSize().width / fontScale() >= 400 ? 3 : 2;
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
        {Array.from({ length: Math.ceil(rows.length / columns) }, (_, i) => (
          <View style={{ flexDirection: "row", alignItems: "flex-start", gap: 10 }}>
            {rows.slice(i * columns, (i + 1) * columns).map(([label, value]) => (
              <Figure label={label} value={value} />
            ))}
          </View>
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
  const p = palette();
  return () => {
    const s = props.summary;
    const n = s.nutrition;
    const goal = s.goal_kcal;
    const spend = s.spending[0];
    const exact = spend ? amount(spend.minor, spend.currency) : null;
    const digits = spend && exact ? exact.slice(spend.currency.length + 1) : null;
    const value =
      digits && spend
        ? `${spend.currency === "CNY" ? "¥" : `${spend.currency} `}${digits.slice(0, -3)}`
        : "—";
    const small = wideMetrics();
    return (
      <View style={{ gap: 10 }}>
        <View style={{ flexDirection: small ? "row" : "column", gap: 16, alignItems: "stretch" }}>
          <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
            {n ? (
              <>
                <Metric
                  label="今日摄入"
                  value={String(Math.round(n.kcal))}
                  unit="kcal"
                  scale="display"
                  accessibilityLabel={`${Math.round(n.kcal)} kcal`}
                />
                <Note>{`${n.meals} 餐饮食记录`}</Note>
              </>
            ) : (
              <>
                <DesignText variant="caption" tone="muted">
                  今日摄入
                </DesignText>
                <DesignText variant="headline" tone="muted">
                  尚未记录饮食
                </DesignText>
              </>
            )}
          </View>
          {(s.ledger_present || s.spending.length > 0) && (
            <Button
              testID="extension-action-spending"
              accessibilityLabel="查看今日支出记录"
              onPress={() => props.action("spending")}
              activeStyle={{ opacity: 0.65 }}
              style={{
                flex: 0.9,
                minWidth: 0,
                paddingLeft: small ? 15 : 0,
                borderLeftWidth: small ? 0.5 : 0,
                borderColor: p().line,
                justifyContent: "center",
                gap: 4,
              }}
            >
              <Metric
                label="今日支出"
                value={value}
                fraction={digits?.slice(-3)}
                scale="lead"
                accessibilityLabel={exact ?? undefined}
              />
              {s.spending.slice(1).map((item) => (
                <Metric value={amount(item.minor, item.currency)} scale="compact" />
              ))}
            </Button>
          )}
        </View>
        {n && goal !== null && goal > 0 && (
          <View
            accessibilityLabel="热量目标进度"
            style={{ height: 4, borderRadius: 2, backgroundColor: p().track, overflow: "hidden" }}
          >
            <View
              style={{
                height: 4,
                width: `${Math.min(100, (n.kcal / goal) * 100)}%`,
                backgroundColor: n.kcal > goal ? p().caution : p().ink,
                borderRadius: 2,
              }}
            />
          </View>
        )}
        <View
          style={{
            flexDirection: small ? "row" : "column",
            justifyContent: "space-between",
            alignItems: small ? "center" : "stretch",
            gap: 4,
          }}
        >
          <Button
            testID="extension-action-calorie-goal"
            accessibilityLabel={
              goal === null ? "设置每日热量目标" : `每日目标 ${measure(goal, "kcal")} · 修改`
            }
            onPress={() => props.action("calorie-goal")}
            style={{ minHeight: 42, flexDirection: "row", alignItems: "center", gap: 5 }}
            activeStyle={{ opacity: 0.65 }}
          >
            <DesignText variant="subhead" tone="muted">
              {goal === null ? "设置每日热量目标" : `每日目标 ${measure(goal, "kcal")}`}
            </DesignText>
            <DesignIcon icon="pencil" size={13} tone="muted" />
          </Button>
          {n && goal !== null && goal > 0 && (
            <DesignText variant="caption" tone={n.kcal > goal ? "caution" : "muted"}>
              {n.kcal > goal
                ? `超出目标 ${measure(n.kcal - goal, "kcal")}`
                : `距目标 ${measure(goal - n.kcal, "kcal")}`}
            </DesignText>
          )}
        </View>
        {n && (
          <View
            style={{
              flexDirection: small ? "row" : "column",
              justifyContent: "space-between",
              gap: 8,
            }}
          >
            {[
              ["蛋白质", n.protein_g],
              ["碳水", n.carbs_g],
              ["脂肪", n.fat_g],
            ].map(([label, v]) => (
              <View style={{ flexDirection: "row", alignItems: "baseline", gap: 5 }}>
                <DesignText variant="caption" tone="muted">
                  {label}
                </DesignText>
                <DesignText variant="callout">{measure(Number(v), "g", 1)}</DesignText>
              </View>
            ))}
          </View>
        )}
      </View>
    );
  };
}

function Body(props: { summary: Summary; action: (target: NaviExtension.TodayAction) => void }) {
  return () => {
    const b = props.summary.body;
    const g = props.summary.garmin;
    const day = g.summary;
    const figures: { label: string; value: string; unit?: string }[] = [];
    if (b) {
      figures.push({ label: "体重", value: b.kg.toFixed(1), unit: "kg" });
    }
    if (day?.sleep_seconds !== undefined) {
      const minutes = Math.round(day.sleep_seconds / 60);
      figures.push({ label: "昨夜睡眠", value: `${Math.floor(minutes / 60)}时${minutes % 60}分` });
    }
    if (day?.body_battery_high !== undefined) {
      figures.push({ label: "身体电量", value: String(day.body_battery_high) });
    }
    if (day?.burned_kcal !== undefined) {
      figures.push({ label: "总消耗", value: String(Math.round(day.burned_kcal)), unit: "kcal" });
    }
    if (figures.length < 4 && b?.body_fat_percent != null) {
      figures.push({ label: "体脂率", value: `${b.body_fat_percent.toFixed(1)}%` });
    }
    if (figures.length < 4 && b?.bmi != null) {
      figures.push({ label: "BMI", value: b.bmi.toFixed(1) });
    }
    return (
      <View style={{ gap: 8 }}>
        <Hairline />
        {!b && <Note>尚未记录体重。</Note>}
        {figures.length > 0 && (
          <View
            style={{ flexDirection: "row", flexWrap: "wrap", gap: 8, alignItems: "flex-start" }}
          >
            {figures.map((item) => (
              <View
                style={{
                  flexBasis: wideMetrics() ? `${Math.floor(100 / figures.length) - 3}%` : "45%",
                  flexGrow: 1,
                  minWidth: 0,
                }}
              >
                <Metric {...item} scale={figures.length >= 4 ? "compact" : "tile"} />
              </View>
            ))}
          </View>
        )}
        {b && (
          <Button
            testID="extension-action-body"
            accessibilityLabel="查看身体指标"
            onPress={() => props.action("body")}
            style={{ minHeight: 36, flexDirection: "row", alignItems: "center", gap: 6 }}
            activeStyle={{ opacity: 0.65 }}
          >
            <DesignText variant="caption" tone="muted">{`最近体重 · ${b.day}`}</DesignText>
            {b.weekly_change_kg !== null && (
              <DesignText variant="caption" tone="muted">
                {measure(b.weekly_change_kg, "kg", 1)}
              </DesignText>
            )}
            <View style={{ flex: 1 }} />
            <DesignIcon icon="chevron" size={14} tone="muted" />
          </Button>
        )}
        {b &&
          (!figures.some((figure) => figure.label === "体脂率") ||
            !figures.some((figure) => figure.label === "BMI")) && (
            <Row>
              {b.body_fat_percent !== null &&
                !figures.some((figure) => figure.label === "体脂率") && (
                  <Note>{`体脂率 ${b.body_fat_percent.toFixed(1)}%`}</Note>
                )}
              {b.bmi !== null && !figures.some((figure) => figure.label === "BMI") && (
                <Note>{`BMI ${b.bmi.toFixed(1)}`}</Note>
              )}
            </Row>
          )}
        <Row>
          <Action
            label="记录体重"
            id="log-weight"
            variant="glass"
            leading={<DesignIcon icon="scale" size={16} tone="muted" />}
            run={() => props.action("log-weight")}
          />
          {props.summary.scale_available && (
            <Action
              label="打开体脂秤"
              id="scale"
              variant="glass"
              run={() => props.action("scale")}
            />
          )}
        </Row>
      </View>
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
  const content = () => (
    <View testID="native-today-overview" style={{ gap: 16 }}>
      <ResourceState resource={data} />
      {error() && <Note error>{error()}</Note>}
      {() => {
        const s = data.data();
        if (!s) {
          return null;
        }
        return (
          <>
            <DesignText variant="subhead" tone="muted" accessibilityLabel={s.day}>
              {civilDate(s.day, locale(), true)}
            </DesignText>
            {s.pending_count > 0 && (
              <Surface padding={12} gap={2}>
                <ActionRow
                  label={`${s.pending_count} 条待确认`}
                  subtitle="确认后才写入"
                  leading={<DesignIcon icon="photo" size={19} tone="muted" />}
                  id="records"
                  run={() => action("records")}
                />
                <Note>{s.pending_names.join("、")}</Note>
              </Surface>
            )}
            {s.first_use && (
              <Section glass title="从第一条记录开始">
                <Note>说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。</Note>
                <Action primary label="开始记录" id="new-entry" run={() => action("new-entry")} />
              </Section>
            )}
            {s.review_ready && !s.first_use && (
              <Surface padding={12} gap={0}>
                <ActionRow
                  label="上周回顾已就绪"
                  leading={<DesignIcon icon="sparkle" size={18} tone="accent" />}
                  subtitle="查看上周记录的变化与解读。"
                  id="review"
                  run={() => action("review")}
                />
              </Surface>
            )}
            <TodaySuggestions extension={ID} scope={props.scope} />
            <Glance summary={s} action={action} />
            <Body summary={s} action={action} />
            <Contribution
              kind="today"
              extension={ID}
              scope={props.scope}
              nativePlacement="quick-log"
            />
            <Garmin summary={s} action={action} />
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
  return props.scope.type === "tab" ? (
    <Screen
      title="今日"
      notices="today"
      actions={
        <IconAction
          icon="settings"
          label={locale().startsWith("zh") ? "设置" : "Settings"}
          id="settings"
          run={() => action("settings")}
        />
      }
    >
      {content()}
    </Screen>
  ) : (
    content()
  );
}
