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
  Surface,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { fontScale, locale, reduceMotion, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { tr } from "./i18n";

const ID = "today-overview";
const PAGE_SIZE = 2;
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
          backgroundColor: props.over ? p().caution : p().accent,
          borderRadius: 2,
        }}
      />
    </View>
  );
}

function hasSpending(s: Summary) {
  return s.ledger_present || !!s.budget || s.spending.length > 0;
}

// A formatted amount must always fit, including currency prefixes and cents.
function paired(s: Summary) {
  const first = s.spending[0];
  const digits = first ? displayAmount(first.minor, first.currency).length : 1;
  return (
    hasSpending(s) && wideMetrics() && digits * 18 * fontScale() <= (windowSize().width - 76) / 2
  );
}

function Column(props: { children?: JSX.Element; testID: string; paired: boolean }) {
  return (
    <View testID={props.testID} style={{ flex: props.paired ? 1 : undefined, minWidth: 0, gap: 6 }}>
      {props.children}
    </View>
  );
}

function FigureLabel(props: { label: string; rotate?: string }) {
  return (
    <View style={{ flexDirection: "row", gap: 4, alignItems: "center" }}>
      <DesignText variant="caption" tone="muted">
        {props.label}
      </DesignText>
      <View
        style={{
          transform: [{ rotate: props.rotate ?? "0deg" }],
          transitionProperty: "transform",
          transitionDuration: reduceMotion() ? 0 : 180,
        }}
      >
        <DesignIcon icon="chevron" size={13} tone="muted" />
      </View>
    </View>
  );
}

function Intake(props: TodayActions & { expanded: boolean; toggle: () => void }) {
  return () => {
    const n = props.summary.nutrition;
    const goal = props.summary.goal_kcal;
    const single = !hasSpending(props.summary);
    return (
      <Column testID="today-intake" paired={paired(props.summary)}>
        {n ? (
          <Button
            testID="extension-action-nutrition-details"
            accessibilityLabel={props.expanded ? tr("收起营养明细") : tr("营养明细")}
            onPress={props.toggle}
            activeStyle={{ opacity: 0.65 }}
            style={{
              minHeight: palette()().touch,
              backgroundColor: "transparent",
              alignItems: "stretch",
              gap: 3,
            }}
          >
            <View
              style={{
                flexDirection: "row",
                alignItems: "center",
                flexWrap: "wrap",
                columnGap: 12,
              }}
            >
              <FigureLabel label={tr("今日摄入")} rotate={props.expanded ? "-90deg" : "90deg"} />
              {single && <Note>{tr("%{meals} 餐饮食记录", { meals: n.meals })}</Note>}
            </View>
            <Metric
              value={grouped(n.kcal)}
              unit="kcal"
              scale={single ? "display" : "lead"}
              accessibilityLabel={`${grouped(n.kcal)} kcal`}
            />
          </Button>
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
        {n && !single && goal === null && (
          <Note>{tr("%{meals} 餐饮食记录", { meals: n.meals })}</Note>
        )}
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
            alignItems: "stretch",
            gap: 3,
            justifyContent: "center",
            backgroundColor: "transparent",
          }}
          activeStyle={{ opacity: 0.65 }}
        >
          {n && goal !== null && goal > 0 && (
            <Track ratio={n.kcal / goal} over={n.kcal > goal} label={tr("热量目标进度")} />
          )}
          <View
            style={{ flexDirection: "row", alignItems: "center", flexWrap: "wrap", columnGap: 8 }}
          >
            {n && goal !== null && goal > 0 && (
              <DesignText variant="caption" tone={n.kcal > goal ? "caution" : "muted"}>
                {n.kcal > goal
                  ? tr("超出 %{v}", { v: grouped(n.kcal - goal) })
                  : tr("还差 %{v}", { v: grouped(goal - n.kcal) })}
              </DesignText>
            )}
            <View style={{ flexDirection: "row", alignItems: "center", gap: 3 }}>
              <DesignText variant="caption" tone={goal === null ? "accent" : "muted"}>
                {goal === null ? tr("设置每日热量目标") : tr("目标 %{v}", { v: grouped(goal) })}
              </DesignText>
              <DesignIcon icon="pencil" size={13} tone={goal === null ? "accent" : "muted"} />
            </View>
          </View>
        </Button>
      </Column>
    );
  };
}

function Spending(props: TodayActions) {
  return () => {
    const s = props.summary;
    if (!hasSpending(s)) {
      return null;
    }
    const first = s.spending[0];
    const digits = first ? displayAmount(first.minor, first.currency) : null;
    const cny = s.spending.find((item) => item.currency === "CNY");
    const budget = s.budget ?? null;
    const allowance = budget ? BigInt(budget.allowance_minor) : null;
    const spent = cny ? BigInt(cny.minor) : 0n;
    const balance = budget
      ? BigInt(budget.monthly_minor) - BigInt(budget.spent_before_minor) - spent
      : null;
    const over = allowance !== null && spent > allowance;
    return (
      <Column testID="today-spending" paired={paired(s)}>
        <Button
          testID="extension-action-spending"
          accessibilityLabel={tr("查看今日支出记录")}
          onPress={() => props.action("spending")}
          activeStyle={{ opacity: 0.65 }}
          style={{
            minHeight: palette()().touch,
            gap: 3,
            alignItems: "stretch",
            backgroundColor: "transparent",
          }}
        >
          <FigureLabel label={tr("今日支出")} />
          <Metric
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
        {allowance !== null && balance !== null && budget && (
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
              tone={over || balance < 0n ? "caution" : "muted"}
              testID="today-allowance"
            >
              {balance < 0n
                ? tr("本月预算已用完 · 超出 %{v}", {
                    v: displayAmount((-balance).toString(), "CNY"),
                  })
                : balance === 0n
                  ? tr("本月预算已用完")
                  : allowance <= 0n
                    ? tr("本月还剩 %{v}", { v: displayAmount(balance.toString(), "CNY") })
                    : over
                      ? tr("超出今日额度 %{v}", {
                          v: displayAmount((spent - allowance).toString(), "CNY"),
                        })
                      : tr("今日可花 %{v}", {
                          v: displayAmount((allowance - spent).toString(), "CNY"),
                        })}
            </DesignText>
            <DesignText variant="caption" tone="muted">
              {tr("月预算 %{v} · 剩 %{days_left} 天", {
                v: displayAmount(budget.monthly_minor, "CNY"),
                days_left: budget.days_left,
              })}
            </DesignText>
          </>
        )}
      </Column>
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
    const measuredOn = b ? tr("最近体重 · %{day}", { day: b.day }) : undefined;
    const trend =
      b?.weekly_change_kg != null
        ? tr("近 7 天趋势 %{v}", { v: measure(b.weekly_change_kg, "kg", 1) })
        : undefined;
    const wide = wideMetrics() && figures.length <= 2;
    const inlineWeight = wideMetrics() && !wide;
    return (
      <View testID="today-body" style={{ gap: 4 }}>
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
          }}
        >
          <View style={{ gap: 2 }}>
            <DesignText variant="headline">{tr("身体")}</DesignText>
            {!b && <Note>{tr("尚未记录体重。")}</Note>}
          </View>
          <Action
            label={tr("记录体重")}
            id="log-weight"
            variant="quiet"
            size="compact"
            leading={<DesignIcon icon="scale" size={15} tone="accent" />}
            run={() => props.action("log-weight")}
          />
        </View>
        <View style={{ flexDirection: wide ? "row" : "column", gap: 12 }}>
          {b && (
            <Button
              testID="extension-action-body"
              accessibilityLabel={[tr("查看身体指标"), measure(b.kg, "kg", 1), measuredOn, trend]
                .filter(Boolean)
                .join(", ")}
              onPress={() => props.action("body")}
              style={{
                flex: wide ? 1.2 : undefined,
                minHeight: palette()().touch,
                flexDirection: inlineWeight ? "row" : "column",
                alignItems: inlineWeight ? "center" : "flex-start",
                gap: inlineWeight ? 12 : 2,
                backgroundColor: "transparent",
              }}
              activeStyle={{ opacity: 0.65 }}
            >
              <Metric label={tr("体重")} value={b.kg.toFixed(1)} unit="kg" scale="tile" />
              <View
                style={{
                  flexDirection: inlineWeight ? "column" : "row",
                  alignItems: inlineWeight ? "flex-end" : "flex-start",
                  flexWrap: "wrap",
                  columnGap: 12,
                }}
              >
                <DesignText variant="caption" tone="muted" accessibilityLabel={measuredOn}>
                  {civilDate(b.day, locale())}
                </DesignText>
                {b.weekly_change_kg !== null && (
                  <DesignText variant="caption" tone="muted" accessibilityLabel={trend}>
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
                <View
                  style={{ flexBasis: fontScale() > 1.2 ? "45%" : "30%", flexGrow: 1, minWidth: 0 }}
                >
                  <Metric {...item} scale="compact" />
                </View>
              ))}
            </View>
          )}
        </View>
      </View>
    );
  };
}

/** The persistent capture entry: typing or a photo, one tap from Today. */
function CaptureBar(props: TodayActions) {
  const p = palette();
  return (
    <Surface padding={3} radius={18} gap={0}>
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
          <DesignIcon icon="pencil" size={18} tone="accent" />
          <View style={{ flex: 1, minWidth: 0 }}>
            <DesignText variant="body" tone="muted" fit>
              {tr("记点什么…")}
            </DesignText>
          </View>
        </Button>
        <View style={{ width: 0.5, height: 22, backgroundColor: p().line }} />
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
  const macros = signal(false);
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
  const date = (s: Summary) => (
    <DesignText variant="subhead" tone="muted" accessibilityLabel={s.day}>
      {civilDate(s.day, locale(), true)}
    </DesignText>
  );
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
            {props.scope.type !== "tab" && date(s)}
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
              <View style={{ gap: 12, paddingVertical: 12 }}>
                <DesignText variant="title">{tr("从第一条记录开始")}</DesignText>
                <Note>
                  {s.account_ready
                    ? tr("说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。")
                    : tr("先设置模型，再用文字或照片记录。也可以直接导入账单。")}
                </Note>
                {s.account_ready ? (
                  <Action
                    primary
                    label={tr("开始记录")}
                    id="new-entry"
                    run={() => action("new-entry")}
                  />
                ) : (
                  <View style={{ gap: 4, paddingTop: 8 }}>
                    <Action
                      primary
                      label={tr("配置模型账户")}
                      id="setup-model"
                      run={() => action("model-settings")}
                    />
                    <Action
                      variant="quiet"
                      label={tr("导入账单")}
                      id="statement-file"
                      run={() => action("statement-file")}
                    />
                  </View>
                )}
              </View>
            )}
            {s.first_use ? <Hairline /> : <CaptureBar summary={s} action={action} />}
            <View style={{ gap: 8 }}>
              <View
                style={{ flexDirection: paired(s) ? "row" : "column", gap: paired(s) ? 18 : 12 }}
              >
                <Spending summary={s} action={action} />
                {paired(s) && <View style={{ width: 0.5, backgroundColor: palette()().line }} />}
                <Intake
                  summary={s}
                  action={action}
                  expanded={macros()}
                  toggle={() => macros.set(!macros())}
                />
              </View>
              {() =>
                macros() &&
                s.nutrition && (
                  <DesignText variant="subhead" tone="muted" testID="today-macros">
                    {tr("蛋白质 %{v}g · 碳水 %{v1}g · 脂肪 %{v2}g", {
                      v: s.nutrition.protein_g.toFixed(1),
                      v1: s.nutrition.carbs_g.toFixed(1),
                      v2: s.nutrition.fat_g.toFixed(1),
                    })}
                  </DesignText>
                )
              }
            </View>
            <Hairline />
            <Body summary={s} action={action} />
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

                  if (page.total === 0) {
                    return <Note>{tr("今日尚无记录。")}</Note>;
                  }
                  // Keep the two most recent entries within reach for quick corrections.
                  return (
                    <>
                      <ActionRow
                        label={tr("今日记录 · %{total} 条", { total: page.total })}
                        id="all-today-records"
                        run={() => action("day-records")}
                      />
                      {page.items.map((latest, index) => (
                        <ActionRow
                          label={latest.title || kindNames[latest.record.kind]}
                          subtitle={[latest.time?.slice(0, 5), recordSubtitle(latest)]
                            .filter(Boolean)
                            .join(" · ")}
                          value={recordDisplayValues(latest).join(" · ")}
                          accessibilityLabel={`${latest.title || kindNames[latest.record.kind]} · ${recordValue(latest)}`}
                          id={index === 0 ? "latest-record" : "previous-record"}
                          disabled={!latest.actions.includes("open")}
                          run={() =>
                            run({ type: "record-action", record: latest.record, action: "open" })
                          }
                        />
                      ))}
                    </>
                  );
                }}
              </View>
            )}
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
                id="review"
                run={() => action("review")}
              />
            )}
            {!s.account_ready && !s.first_use && (
              <View style={{ gap: 0 }}>
                <Hairline />
                <ActionRow
                  label={tr("配置模型账户")}
                  subtitle={tr("配置后可使用 AI 识别与解读。")}
                  id="setup-model"
                  run={() => action("model-settings")}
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
      context={() => {
        const s = data.data();
        return s ? date(s) : null;
      }}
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
