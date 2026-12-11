import { formatNativeAmount as amount, displayAmount } from "naviwealth-sdk/assets/money";
import { Contribution, TodaySuggestions } from "naviwealth-sdk/contributions";
import {
  civilDate,
  kindNames,
  recordDisplayValues,
  recordSubtitle,
  recordValue,
} from "naviwealth-sdk/format";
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
import type { JSX } from "nsh";
import { fontScale, locale, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { tr } from "./i18n";

const ID = "today-overview";
const PAGE_SIZE = 1;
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

/** A horizontal progress track; `over` tints the fill as a caution. */
function Track(props: { ratio: number; over: boolean; label: string }) {
  const p = palette();
  return (
    <View
      accessibilityLabel={props.label}
      style={{ height: 4, borderRadius: 2, backgroundColor: p().track, overflow: "hidden" }}
    >
      <View
        style={{
          height: 4,
          width: `${Math.max(0, Math.min(100, props.ratio * 100))}%`,
          backgroundColor: props.over ? p().caution : p().ink,
          borderRadius: 2,
        }}
      />
    </View>
  );
}

/** Today's aggregates are cards (DESIGN.md: aggregations are cards, lists are flat). */
function Card(props: { children?: JSX.Element; testID?: string }) {
  return (
    <View testID={props.testID} style={{ flex: 1, minWidth: 0 }}>
      <Surface kind="content" padding={14} radius={18} gap={8}>
        {props.children}
      </Surface>
    </View>
  );
}

function Intake(props: TodayActions) {
  return () => {
    const n = props.summary.nutrition;
    const goal = props.summary.goal_kcal;
    return (
      <Card testID="today-intake">
        {n ? (
          <Metric
            label={tr("今日摄入")}
            value={grouped(n.kcal)}
            unit="kcal"
            scale="lead"
            caption={tr("%{meals} 餐饮食记录", { meals: n.meals })}
            accessibilityLabel={`${grouped(n.kcal)} kcal`}
          />
        ) : (
          <View style={{ gap: 3 }}>
            <DesignText variant="caption" tone="muted">
              {tr("今日摄入")}
            </DesignText>
            <DesignText variant="headline" tone="muted">
              {tr("尚未记录饮食")}
            </DesignText>
          </View>
        )}
        {n && goal !== null && goal > 0 && (
          <Track ratio={n.kcal / goal} over={n.kcal > goal} label={tr("热量目标进度")} />
        )}
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            justifyContent: "space-between",
            alignItems: "center",
            columnGap: 8,
          }}
        >
          <Button
            testID="extension-action-calorie-goal"
            accessibilityLabel={
              goal === null
                ? tr("设置每日热量目标")
                : tr("每日目标 %{v} · 修改", { v: measure(goal, "kcal") })
            }
            onPress={() => props.action("calorie-goal")}
            style={{
              minHeight: palette()().touch,
              flexDirection: "row",
              alignItems: "center",
              gap: 5,
            }}
            activeStyle={{ opacity: 0.65 }}
          >
            <DesignText variant="caption" tone="muted">
              {goal === null ? tr("设置每日热量目标") : tr("目标 %{v}", { v: grouped(goal) })}
            </DesignText>
            <DesignIcon icon="pencil" size={13} tone="muted" />
          </Button>
          {n && goal !== null && goal > 0 && (
            <DesignText variant="caption" tone={n.kcal > goal ? "caution" : "muted"}>
              {n.kcal > goal
                ? tr("超出 %{v}", { v: grouped(n.kcal - goal) })
                : tr("还差 %{v}", { v: grouped(goal - n.kcal) })}
            </DesignText>
          )}
        </View>
        {n && (
          <DesignText variant="caption" tone="muted" testID="today-macros">
            {tr("蛋白质 %{v}g · 碳水 %{v1}g · 脂肪 %{v2}g", {
              v: n.protein_g.toFixed(1),
              v1: n.carbs_g.toFixed(1),
              v2: n.fat_g.toFixed(1),
            })}
          </DesignText>
        )}
      </Card>
    );
  };
}

function Spending(props: TodayActions) {
  return () => {
    const s = props.summary;
    if (!s.ledger_present && s.spending.length === 0) {
      return null;
    }
    const first = s.spending[0];
    const digits = first ? displayAmount(first.minor, first.currency) : null;
    const cny = s.spending.find((item) => item.currency === "CNY");
    const budget = s.budget ?? null;
    const allowance = budget ? BigInt(budget.allowance_minor) : null;
    const spent = cny ? BigInt(cny.minor) : 0n;
    const over = allowance !== null && spent > allowance;
    return (
      <Card testID="today-spending">
        <Button
          testID="extension-action-spending"
          accessibilityLabel={tr("查看今日支出记录")}
          onPress={() => props.action("spending")}
          activeStyle={{ opacity: 0.65 }}
          style={{ minHeight: palette()().touch, gap: 4, backgroundColor: "transparent" }}
        >
          <Metric
            label={tr("今日支出")}
            value={digits?.slice(0, -3) ?? "—"}
            fraction={digits?.slice(-3)}
            scale="lead"
            accessibilityLabel={first ? amount(first.minor, first.currency) : undefined}
          />
          {s.spending.slice(1).map((item) => (
            <Metric
              value={displayAmount(item.minor, item.currency)}
              accessibilityLabel={amount(item.minor, item.currency)}
              scale="compact"
            />
          ))}
        </Button>
        {allowance !== null && budget && (
          <>
            {allowance > 0n && (
              <Track
                ratio={Number(spent) / Number(allowance)}
                over={over}
                label={tr("今日预算进度")}
              />
            )}
            <DesignText
              variant="caption"
              tone={over || allowance <= 0n ? "caution" : "muted"}
              testID="today-allowance"
            >
              {allowance <= 0n
                ? tr("本月预算已用完 · 超出 %{v}", {
                    v: displayAmount((-allowance * BigInt(budget.days_left)).toString(), "CNY"),
                  })
                : over
                  ? tr("超出今日额度 %{v}", {
                      v: displayAmount((spent - allowance).toString(), "CNY"),
                    })
                  : tr("今日可花 %{v}", {
                      v: displayAmount((allowance - spent).toString(), "CNY"),
                    })}
            </DesignText>
            <DesignText variant="caption" tone="faint">
              {tr("月预算 %{v} · 剩 %{days_left} 天", {
                v: displayAmount(budget.monthly_minor, "CNY"),
                days_left: budget.days_left,
              })}
            </DesignText>
          </>
        )}
      </Card>
    );
  };
}

function Body(props: TodayActions) {
  return () => {
    const b = props.summary.body;
    const day = props.summary.garmin.summary;
    const figures: { label: string; value: string; unit?: string }[] = [];
    if (day?.sleep_seconds !== undefined) {
      const minutes = Math.round(day.sleep_seconds / 60);
      figures.push({
        label: tr("昨夜睡眠"),
        value: tr("%{v}时%{v1}分", { v: Math.floor(minutes / 60), v1: minutes % 60 }),
      });
    }
    if (day?.burned_kcal !== undefined) {
      figures.push({ label: tr("总消耗"), value: grouped(day.burned_kcal), unit: "kcal" });
    }
    if (figures.length < 3 && b?.body_fat_percent != null) {
      figures.push({ label: tr("体脂率"), value: `${b.body_fat_percent.toFixed(1)}%` });
    }
    if (figures.length < 3 && b?.bmi != null) {
      figures.push({ label: "BMI", value: b.bmi.toFixed(1) });
    }
    const wide = wideMetrics();
    return (
      <Card testID="today-body">
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
          }}
        >
          <DesignText variant="headline">{tr("身体")}</DesignText>
          <Action
            label={tr("记录体重")}
            id="log-weight"
            variant="quiet"
            size="compact"
            leading={<DesignIcon icon="scale" size={15} tone="accent" />}
            run={() => props.action("log-weight")}
          />
        </View>
        {!b && <Note>{tr("尚未记录体重。")}</Note>}
        <View style={{ flexDirection: wide ? "row" : "column", gap: 12 }}>
          {b && (
            <Button
              testID="extension-action-body"
              accessibilityLabel={tr("查看身体指标")}
              onPress={() => props.action("body")}
              style={{
                flex: wide ? 1.2 : undefined,
                minHeight: palette()().touch,
                alignItems: "flex-start",
                gap: 2,
                backgroundColor: "transparent",
              }}
              activeStyle={{ opacity: 0.65 }}
            >
              <Metric label={tr("体重")} value={b.kg.toFixed(1)} unit="kg" scale="tile" />
              <View style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 6 }}>
                <DesignText
                  variant="caption"
                  tone="muted"
                  accessibilityLabel={tr("最近体重 · %{day}", { day: b.day })}
                >
                  {civilDate(b.day, locale())}
                </DesignText>
                {b.weekly_change_kg !== null && (
                  <DesignText
                    variant="caption"
                    tone="muted"
                    accessibilityLabel={tr("近 7 天趋势 %{v}", {
                      v: measure(b.weekly_change_kg, "kg", 1),
                    })}
                  >
                    {tr("7 天 %{v}%{v1}", {
                      v: b.weekly_change_kg > 0 ? "+" : "",
                      v1: measure(b.weekly_change_kg, "kg", 1),
                    })}
                  </DesignText>
                )}
              </View>
            </Button>
          )}
          {figures.length > 0 && (
            <View
              style={{
                flex: wide ? 2 : undefined,
                flexDirection: "row",
                flexWrap: "wrap",
                gap: 8,
                alignItems: "flex-start",
              }}
            >
              {figures.map((item) => (
                <View style={{ flexBasis: "30%", flexGrow: 1, minWidth: 0 }}>
                  <Metric {...item} scale="compact" />
                </View>
              ))}
            </View>
          )}
        </View>
      </Card>
    );
  };
}

/** The persistent capture entry: typing or a photo, one tap from Today. */
function CaptureBar(props: TodayActions) {
  const p = palette();
  return (
    <Surface kind="control" padding={4} radius={26} gap={0}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
        <Button
          testID="extension-action-capture-text"
          accessibilityLabel={tr("记一笔或提问")}
          onPress={() => props.action("new-entry")}
          activeStyle={{ opacity: 0.65 }}
          style={{
            flex: 1,
            minWidth: 0,
            minHeight: p().touch,
            paddingHorizontal: 12,
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
            backgroundColor: "transparent",
          }}
        >
          <DesignIcon icon="pencil" size={17} tone="muted" />
          <DesignText variant="body" tone="muted">
            {tr("记点什么…")}
          </DesignText>
        </Button>
        <IconAction
          icon="photo"
          label={tr("拍照或选图记录")}
          id="capture-photo"
          run={() => props.action("new-photo")}
        />
      </View>
    </Surface>
  );
}

export function Page(props: NativePageProps) {
  if (!props.granted.includes("read-today")) {
    return <Note>{tr("请授权读取今日汇总。可在扩展权限中更改授权。")}</Note>;
  }
  const canReadRecords = props.granted.includes("read-records");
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
            kinds: ["transaction", "meal", "weight", "garmin", "event"],
            search: null,
            weights_only: false,
            page: { offset: 0, limit: PAGE_SIZE },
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
            {s.pending_count + s.receipt_count + Number(s.statement_pending) > 0 && (
              <Surface padding={12} gap={4}>
                <DesignText variant="headline">
                  {tr("待确认 · %{count} 项", {
                    count: s.pending_count + s.receipt_count + Number(s.statement_pending),
                  })}
                </DesignText>
                {s.statement_pending && (
                  <ActionRow
                    label={tr("账单审核")}
                    subtitle={tr("继续未完成的导入")}
                    id="resume-statement"
                    run={() => action("statement-import")}
                  />
                )}
                {s.receipt_count > 0 && (
                  <ActionRow
                    label={tr("支付凭证 · %{receipt_count} 笔", { receipt_count: s.receipt_count })}
                    subtitle={s.statement_pending ? tr("先完成当前账单审核") : tr("核对后入账")}
                    id="review-receipts"
                    run={() => action("statement-import")}
                  />
                )}
                {s.pending_count > 0 && (
                  <ActionRow
                    label={tr("AI 草稿 · %{pending_count} 条", { pending_count: s.pending_count })}
                    subtitle={s.pending_names.join(tr("、")) || tr("确认后才写入")}
                    id="records"
                    run={() => action("records")}
                  />
                )}
              </Surface>
            )}
            {s.first_use && s.pending_count === 0 && !s.receipt_count && !s.statement_pending && (
              <Section glass title={tr("从第一条记录开始")}>
                <Note>{tr("说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。")}</Note>
                <Action
                  primary
                  label={tr("开始记录")}
                  id="new-entry"
                  run={() => action("new-entry")}
                />
              </Section>
            )}
            {!s.first_use && <CaptureBar summary={s} action={action} />}
            <View style={{ flexDirection: wideMetrics() ? "row" : "column", gap: 10 }}>
              <Intake summary={s} action={action} />
              <Spending summary={s} action={action} />
            </View>
            <Body summary={s} action={action} />
            <TodaySuggestions extension={ID} scope={props.scope} />
            {s.has_favorites && (
              <View style={{ alignItems: "flex-start" }}>
                <Action
                  label={tr("收藏餐食")}
                  id="favorite-meals"
                  size="compact"
                  leading={<DesignIcon icon="meal" size={15} tone="accent" />}
                  run={() => action("favorite-meals")}
                />
              </View>
            )}
            <Contribution
              kind="today"
              extension={ID}
              scope={props.scope}
              nativePlacement="quick-log"
            />
            {s.review_ready && !s.first_use && (
              <ActionRow
                label={tr("可生成上周解读")}
                leading={<DesignIcon icon="sparkle" size={18} tone="accent" />}
                subtitle={tr("查看上周记录，按需生成解读。")}
                id="review"
                run={() => action("review")}
              />
            )}
            {!s.first_use && (
              <View style={{ gap: 0 }}>
                <Hairline />
                {!canReadRecords && (
                  <Note>{tr("请授权读取今日记录，可在扩展权限中更改授权。")}</Note>
                )}
                <ResourceState resource={records} />
                {() => {
                  const page = records.data()?.page;
                  if (!page) {
                    return null;
                  }
                  const latest = page.items[0];
                  if (page.total === 0) {
                    return <Note>{tr("今日尚无记录。")}</Note>;
                  }
                  // One summary row for the day, plus the latest record:
                  // editing what was just logged is the common follow-up.
                  return (
                    <>
                      <ActionRow
                        label={tr("今日记录 · %{total} 条", { total: page.total })}
                        id="all-today-records"
                        run={() => action("day-records")}
                      />
                      {latest && (
                        <ActionRow
                          label={latest.title || kindNames[latest.record.kind]}
                          subtitle={[latest.time?.slice(0, 5), recordSubtitle(latest)]
                            .filter(Boolean)
                            .join(" · ")}
                          value={recordDisplayValues(latest).join(" · ")}
                          accessibilityLabel={`${latest.title || kindNames[latest.record.kind]} · ${recordValue(latest)}`}
                          id="latest-record"
                          disabled={!latest.actions.includes("open")}
                          run={() =>
                            run({ type: "record-action", record: latest.record, action: "open" })
                          }
                        />
                      )}
                    </>
                  );
                }}
              </View>
            )}
            {!s.account_ready && (
              <View style={{ gap: 0 }}>
                <Hairline />
                <ActionRow
                  label={tr("配置模型账户")}
                  subtitle={tr("配置后可使用 AI 识别与解读。")}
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
      title={tr("今天")}
      notices="today"
      actions={
        <IconAction
          icon="settings"
          label={tr("设置")}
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
