import { formatNativeAmount as amount, displayAmount } from "naviwealth-sdk/assets/money";
import { Contribution, TodaySuggestions } from "naviwealth-sdk/contributions";
import { civilDate, kindNames, recordValue } from "naviwealth-sdk/format";
import { command, type NativePageProps, useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  DesignIcon,
  DesignText,
  Hairline,
  IconAction,
  Metric,
  Note,
  palette,
  ResourceState,
  Screen,
  Section,
  Surface,
} from "naviwealth-sdk/ui";
import { fontScale, locale, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";

const ID = "today-overview";
const PAGE_SIZE = 6;
type Summary = NaviExtension.TodaySummary;

function measure(value: number, unit: string, decimals = 0) {
  return `${value.toFixed(decimals).replace(/^-/, "−")} ${unit}`;
}

function wideMetrics() {
  return fontScale() <= 1.2 && windowSize().width / fontScale() >= 350;
}

type TodayActions = { summary: Summary; action: (target: NaviExtension.TodayAction) => void };

function grouped(value: number) {
  return Math.round(value)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

function Glance(props: TodayActions) {
  const p = palette();
  return () => {
    const s = props.summary;
    const n = s.nutrition;
    const goal = s.goal_kcal;
    const spend = s.spending[0];
    const exact = spend ? amount(spend.minor, spend.currency) : null;
    const digits = spend ? displayAmount(spend.minor, spend.currency) : null;
    const value = digits?.slice(0, -3) ?? "—";
    const small = wideMetrics();
    return (
      <View style={{ gap: 8 }}>
        <View style={{ flexDirection: small ? "row" : "column", gap: 16, alignItems: "stretch" }}>
          <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
            {n ? (
              <Metric
                label="今日摄入"
                value={grouped(n.kcal)}
                unit="kcal"
                scale="display"
                caption={`${n.meals} 餐饮食记录`}
                accessibilityLabel={`${grouped(n.kcal)} kcal`}
              />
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
                minHeight: p().touch,
                paddingLeft: small ? 15 : 0,
                paddingTop: 0,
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
                <Metric
                  value={displayAmount(item.minor, item.currency)}
                  accessibilityLabel={amount(item.minor, item.currency)}
                  scale="compact"
                />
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
            style={{ minHeight: p().touch, flexDirection: "row", alignItems: "center", gap: 5 }}
            activeStyle={{ opacity: 0.65 }}
          >
            <DesignText variant="caption" tone="muted">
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
              <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
                <Metric
                  label={String(label)}
                  value={Number(v).toFixed(1)}
                  unit="g"
                  scale="compact"
                />
              </View>
            ))}
          </View>
        )}
      </View>
    );
  };
}

function Body(props: TodayActions) {
  return () => {
    const b = props.summary.body;
    const day = props.summary.garmin.summary;
    const figures: { label: string; value: string; unit?: string }[] = [];
    if (b) {
      figures.push({ label: "体重", value: b.kg.toFixed(1), unit: "kg" });
    }
    if (day?.sleep_seconds !== undefined) {
      const minutes = Math.round(day.sleep_seconds / 60);
      figures.push({ label: "昨夜睡眠", value: `${Math.floor(minutes / 60)}时${minutes % 60}分` });
    }
    if (day?.burned_kcal !== undefined) {
      figures.push({ label: "总消耗", value: grouped(day.burned_kcal), unit: "kcal" });
    }
    if (figures.length < 4 && b?.body_fat_percent != null) {
      figures.push({ label: "体脂率", value: `${b.body_fat_percent.toFixed(1)}%` });
    }
    if (figures.length < 4 && b?.bmi != null) {
      figures.push({ label: "BMI", value: b.bmi.toFixed(1) });
    }
    const wide = wideMetrics();
    const twoColumns = windowSize().width / fontScale() >= 240;
    return (
      <View style={{ gap: 8 }}>
        <Hairline />
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
          }}
        >
          <DesignText variant="headline">身体</DesignText>
          <Action
            label="记录体重"
            id="log-weight"
            variant="quiet"
            size="compact"
            leading={<DesignIcon icon="scale" size={15} tone="accent" />}
            run={() => props.action("log-weight")}
          />
        </View>
        {!b && <Note>尚未记录体重。</Note>}
        {figures.length > 0 && (
          <View
            style={{ flexDirection: "row", flexWrap: "wrap", gap: 8, alignItems: "flex-start" }}
          >
            {figures.map((item) => (
              <View
                style={{
                  flexBasis: wide ? 0 : twoColumns ? "45%" : "100%",
                  flexGrow: 1,
                  minWidth: 0,
                }}
              >
                {item.label === "体重" ? (
                  <Button
                    testID="extension-action-body"
                    accessibilityLabel="查看身体指标"
                    onPress={() => props.action("body")}
                    style={{
                      minHeight: palette()().touch,
                      alignItems: "flex-start",
                      gap: 2,
                      backgroundColor: "transparent",
                    }}
                    activeStyle={{ opacity: 0.65 }}
                  >
                    <Metric {...item} scale={figures.length >= 4 && wide ? "compact" : "tile"} />
                    {b && (
                      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 3 }}>
                        <DesignText
                          variant="caption"
                          tone="muted"
                          accessibilityLabel={`最近体重 · ${b.day}`}
                        >
                          {civilDate(b.day, locale())}
                        </DesignText>
                        {b.weekly_change_kg !== null && (
                          <DesignText variant="caption" tone="muted">
                            {measure(b.weekly_change_kg, "kg", 1)}
                          </DesignText>
                        )}
                      </View>
                    )}
                  </Button>
                ) : (
                  <Metric {...item} scale={figures.length >= 4 && wide ? "compact" : "tile"} />
                )}
              </View>
            ))}
          </View>
        )}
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
              <Surface padding={16} gap={4}>
                <ActionRow
                  label={`${s.pending_count} 条待确认`}
                  subtitle={[s.pending_names.join("、"), "确认后才写入"]
                    .filter(Boolean)
                    .join(" · ")}
                  leading={<DesignIcon icon="photo" size={19} tone="muted" />}
                  id="records"
                  run={() => action("records")}
                />
              </Surface>
            )}
            {s.receipt_count > 0 && (
              <Surface padding={16} gap={4}>
                <ActionRow
                  label={`${s.receipt_count} 笔支付待确认`}
                  subtitle="核对后入账"
                  leading={<DesignIcon icon="import" size={19} tone="muted" />}
                  id="review-receipts"
                  run={() => action("statement-import")}
                />
              </Surface>
            )}
            {s.first_use && s.pending_count === 0 && !s.receipt_count && (
              <Section glass title="从第一条记录开始">
                <Note>说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。</Note>
                <Action primary label="开始记录" id="new-entry" run={() => action("new-entry")} />
              </Section>
            )}
            {s.review_ready && !s.first_use && (
              <View style={{ gap: 4 }}>
                <ActionRow
                  label="上周回顾已就绪"
                  leading={<DesignIcon icon="sparkle" size={18} tone="accent" />}
                  subtitle="查看上周记录的变化与解读。"
                  id="review"
                  run={() => action("review")}
                />
                <Hairline />
              </View>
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
            {!s.first_use && (
              <Section>
                <Hairline />
                <DesignText variant="headline">今日记录</DesignText>
                {!canReadRecords && <Note>请授权读取今日记录，可在扩展权限中更改授权。</Note>}
                <ResourceState resource={records} />
                {() => {
                  const page = records.data()?.page;
                  if (!page) {
                    return null;
                  }
                  return (
                    <>
                      {page.total > 0 && <Note>共 {page.total} 条记录</Note>}
                      <View style={{ gap: 0 }}>
                        {page.items.map((row, index) => (
                          <View style={{ gap: 0 }}>
                            {index > 0 && <Hairline />}
                            <ActionRow
                              label={row.title || kindNames[row.record.kind]}
                              subtitle={[row.time, kindNames[row.record.kind]]
                                .filter(Boolean)
                                .join(" · ")}
                              value={
                                row.summary.type === "transaction"
                                  ? row.summary.postings
                                      .map((p) => displayAmount(p.minor, p.currency))
                                      .join(" · ")
                                  : recordValue(row)
                              }
                              accessibilityLabel={`${row.title || kindNames[row.record.kind]} · ${recordValue(row)}`}
                              id={`record-${index}`}
                              disabled={!row.actions.includes("open")}
                              run={() =>
                                run({
                                  type: "record-action",
                                  record: row.record,
                                  action: "open",
                                })
                              }
                            />
                          </View>
                        ))}
                      </View>
                      {page.total === 0 && <Note>今日尚无记录。</Note>}
                      {page.total > page.limit && (
                        <View
                          style={{
                            flexDirection: "row",
                            flexWrap: "wrap",
                            alignItems: "center",
                            justifyContent: "space-between",
                            gap: 8,
                          }}
                        >
                          <Action
                            label="上一页"
                            accessibilityLabel="上一页记录"
                            id="records-prev"
                            size="compact"
                            disabled={page.offset === 0}
                            run={() => offset.set(Math.max(0, page.offset - page.limit))}
                          />
                          <DesignText variant="caption" tone="muted">
                            第 {page.offset + 1}–{page.offset + page.items.length} 条
                          </DesignText>
                          <Action
                            label="下一页"
                            accessibilityLabel="下一页记录"
                            id="records-next"
                            size="compact"
                            disabled={page.offset + page.items.length >= page.total}
                            run={() => offset.set(page.offset + page.limit)}
                          />
                        </View>
                      )}
                    </>
                  );
                }}
              </Section>
            )}
            {!s.account_ready && (
              <View style={{ gap: 0 }}>
                <Hairline />
                <ActionRow
                  label="配置模型账户"
                  subtitle="配置后可使用 AI 识别与解读。"
                  id="setup-model"
                  run={() => action("settings")}
                />
              </View>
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
