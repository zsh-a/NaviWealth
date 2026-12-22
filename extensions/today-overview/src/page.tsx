import { DesignNotices } from "naviwealth/native";
import { formatNativeAmount as amount, displayAmount } from "naviwealth-sdk/assets/money";
import { command } from "naviwealth-sdk/commands";
import { Contribution, TodaySuggestions } from "naviwealth-sdk/contributions";
import { civilDate } from "naviwealth-sdk/format";
import { JournalRow, PendingWork, useJournalActions } from "naviwealth-sdk/journal";
import { useQuery } from "naviwealth-sdk/queries";
import { type NativePageProps, section } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  DesignIcon,
  DesignText,
  DisclosureChevron,
  FocusBand,
  IconAction,
  Metric,
  Note,
  ProgressTrack,
  palette,
  pressed,
  QueryContent,
  Reveal,
  reflowOnChange,
  rollingMotion,
  Screen,
  TabQueryContent,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { Canvas, computed, fontScale, locale, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { tr } from "./i18n";

const ID = "today-overview";
// A weigh-in and wearable observation may already be in the daily brief.
const PREVIEW = 3;
const PAGE_SIZE = PREVIEW + 2;
type Summary = NaviExtension.TodaySummary;

function measure(value: number, unit: string, decimals = 0) {
  return `${value.toFixed(decimals).replace(/^-/, "−")} ${unit}`;
}

function wideMetrics() {
  return fontScale() <= 1.2 && windowSize().width / fontScale() >= 350;
}

type TodayActions = { action: (target: NaviExtension.TodayAction) => void };
type SpendingSummary = Pick<Summary, "spending" | "spending_count" | "budget">;

function grouped(value: number) {
  return Math.round(value)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

/** A horizontal progress track; `over` tints the fill as a caution. */
function hasSpending(s: SpendingSummary) {
  return !!s.budget || s.spending.length > 0;
}

// A formatted amount must always fit, including currency prefixes and cents.
function paired(s: Summary) {
  const room = (windowSize().width - 64) / (2 * fontScale());
  const spend = Math.max(
    34,
    ...s.spending.map(
      (item, i) => displayAmount(item.minor, item.currency).length * (i === 0 ? 22 : 10),
    ),
  );
  const intake = s.nutrition ? grouped(s.nutrition.kcal).length * 16 + 32 : 86;
  return !!s.nutrition && hasSpending(s) && wideMetrics() && Math.max(spend, intake) <= room;
}

function Column(props: { children?: JSX.Element; testID: string; paired: boolean }) {
  return (
    <View testID={props.testID} style={{ flex: props.paired ? 1 : undefined, minWidth: 0, gap: 6 }}>
      {props.children}
    </View>
  );
}

function FigureLabel(props: { label: string; expanded?: boolean }) {
  return (
    <View style={{ flexDirection: "row", gap: 4, alignItems: "center" }}>
      <DesignText variant="caption" tone="muted">
        {props.label}
      </DesignText>
      <DisclosureChevron expanded={props.expanded} size={13} />
    </View>
  );
}

function IntakeGoal(props: TodayActions & { goal: number | null }) {
  return () => {
    const goal = props.goal;
    return (
      <Action
        label={goal === null ? tr("设置热量目标") : tr("目标 %{v}", { v: grouped(goal) })}
        accessibilityLabel={
          goal === null
            ? tr("设置每日热量目标")
            : tr("每日目标 %{v} · 修改", { v: measure(goal, "kcal") })
        }
        id="calorie-goal"
        variant="quiet"
        size="compact"
        leading={<DesignIcon icon="pencil" size={15} tone="accent" />}
        run={() => props.action("calorie-goal")}
      />
    );
  };
}

function LogWeight(props: TodayActions & { shortcut?: boolean }) {
  return (
    <Action
      label={tr("记录体重")}
      id="log-weight"
      variant={props.shortcut ? "glass" : "quiet"}
      size="compact"
      leading={<DesignIcon icon="scale" size={15} tone="accent" />}
      run={() => props.action("log-weight")}
    />
  );
}

function QuickActions(
  props: TodayActions & {
    entry: boolean;
    importFile: boolean;
    favorites: boolean;
    weigh: boolean;
  },
) {
  return (
    <View testID="today-actions" style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 8 }}>
      <Action
        id="quick-expense"
        label={tr("快捷支出")}
        leading={<DesignIcon icon="plus" size={15} tone="accent" />}
        variant="glass"
        size="compact"
        run={() => props.action("quick-expense")}
      />
      {props.entry ? (
        <Action
          id="new-entry"
          label={tr("记一笔")}
          leading={<DesignIcon icon="pencil" size={15} tone="accent" />}
          variant="glass"
          size="compact"
          run={() => props.action("new-entry")}
        />
      ) : (
        props.importFile && (
          <Action
            id="statement-file"
            label={tr("导入账单")}
            leading={<DesignIcon icon="import" size={15} tone="accent" />}
            variant="glass"
            size="compact"
            run={() => props.action("statement-file")}
          />
        )
      )}
      {props.favorites && (
        <Action
          label={tr("收藏餐食")}
          id="favorite-meals"
          variant="glass"
          size="compact"
          leading={<DesignIcon icon="meal" size={15} tone="accent" />}
          run={() => props.action("favorite-meals")}
        />
      )}
      {props.weigh && <LogWeight shortcut action={props.action} />}
    </View>
  );
}

function Intake(
  props: TodayActions & {
    nutrition: Summary["nutrition"];
    goal: number | null;
    paired: boolean;
    single: boolean;
    hasAmount: boolean;
    expanded: boolean;
    toggle: () => void;
  },
) {
  return () => {
    const n = props.nutrition;
    const goal = props.goal;
    const single = props.single;
    const inlineCount = !props.paired;
    const beside = goal === null && inlineCount;
    if (!n) {
      return null;
    }
    return (
      <Column testID="today-intake" paired={props.paired}>
        <View
          style={
            beside
              ? {
                  flexDirection: "row",
                  flexWrap: "wrap",
                  justifyContent: "space-between",
                  alignItems: "center",
                  columnGap: 6,
                }
              : {}
          }
        >
          <Button
            testID="extension-action-nutrition-details"
            accessibilityLabel={props.expanded ? tr("收起营养明细") : tr("营养明细")}
            accessibilityState={{ expanded: props.expanded }}
            onPress={props.toggle}
            activeStyle={pressed("card")}
            style={{
              flex: beside ? 1 : undefined,
              minWidth: beside ? 128 : 0,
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
                justifyContent: "space-between",
                flexWrap: "wrap",
                columnGap: 8,
              }}
            >
              <FigureLabel label={tr("今日摄入")} expanded={props.expanded} />
              {inlineCount && !beside && (
                <Note>{tr("%{meals} 餐饮食记录", { meals: n.meals })}</Note>
              )}
            </View>
            <Metric
              value={grouped(n.kcal)}
              unit="kcal"
              scale={single || !props.hasAmount ? "report" : "tile"}
              accessibilityLabel={`${grouped(n.kcal)} kcal`}
            />
          </Button>
          {beside && (
            <View style={{ alignItems: "flex-end", gap: 3 }}>
              <Note>{tr("%{meals} 餐饮食记录", { meals: n.meals })}</Note>
              <Action
                label={tr("设置目标")}
                accessibilityLabel={tr("设置每日热量目标")}
                id="calorie-goal"
                variant="quiet"
                run={() => props.action("calorie-goal")}
              />
            </View>
          )}
        </View>
        {!inlineCount && <Note>{tr("%{meals} 餐饮食记录", { meals: n.meals })}</Note>}
        {!beside && (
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
            activeStyle={pressed("row")}
          >
            {goal !== null && goal > 0 && (
              <ProgressTrack
                ratio={n.kcal / goal}
                over={n.kcal > goal}
                label={tr("热量目标进度")}
              />
            )}
            <View
              style={{ flexDirection: "row", alignItems: "center", flexWrap: "wrap", columnGap: 8 }}
            >
              {goal !== null && goal > 0 && (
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
        )}
      </Column>
    );
  };
}

function Spending(props: TodayActions & { summary: SpendingSummary; paired: boolean }) {
  const budgetOpen = signal(false);
  const amountMotion = rollingMotion(() => props.summary.spending[0]?.minor);
  const budgetMotion = rollingMotion(() => {
    const s = props.summary;
    return (
      s.budget &&
      [
        s.budget.allowance_minor,
        s.budget.paid_today_minor,
        s.spending.find((i) => i.currency === "CNY")?.minor,
      ].join(":")
    );
  });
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
    const paid = budget ? BigInt(budget.paid_today_minor) : 0n;
    const availableSpent = spent - paid;
    const over = allowance !== null && availableSpent > allowance;
    const inline = !first && !props.paired && wideMetrics() && budget !== null && !over;
    return (
      <Column testID="today-spending" paired={props.paired}>
        <Reveal
          open={!!budget && budgetOpen()}
          gap={6}
          content={
            budget && (
              <View style={{ gap: 4 }}>
                <DesignText variant="caption" tone="muted">
                  {tr("月预算 %{v} · 剩 %{days_left} 天", {
                    v: displayAmount(budget.monthly_minor, "CNY"),
                    days_left: budget.days_left,
                  })}
                </DesignText>
                <DesignText variant="caption" tone="muted">
                  {tr("此前已用 %{spent} · 待扣预留 %{reserve}", {
                    spent: displayAmount(budget.spent_before_minor, "CNY"),
                    reserve: displayAmount(budget.reserved_minor, "CNY"),
                  })}
                </DesignText>
                {paid > 0n && (
                  <DesignText variant="caption" tone="muted">
                    {tr("今日已扣固定支出 %{v}", {
                      v: displayAmount(budget.paid_today_minor, "CNY"),
                    })}
                  </DesignText>
                )}
                <DesignText variant="caption" tone="muted">
                  {tr("日均可用 %{pace} · 今日已用 %{spent}", {
                    pace: displayAmount(budget.allowance_minor, "CNY"),
                    spent: displayAmount(availableSpent.toString(), "CNY"),
                  })}
                </DesignText>
              </View>
            )
          }
        >
          <View
            style={
              inline
                ? {
                    flexDirection: "row",
                    justifyContent: "space-between",
                    alignItems: "center",
                    flexWrap: "wrap",
                    columnGap: 8,
                  }
                : { gap: 6 }
            }
          >
            <Button
              testID="extension-action-spending"
              accessibilityLabel={tr("查看今日支出记录")}
              onPress={() => props.action("spending")}
              activeStyle={pressed("card")}
              style={{
                minHeight: palette()().touch,
                justifyContent: "center",
                gap: 3,
                alignItems: "stretch",
                backgroundColor: "transparent",
              }}
            >
              {first && digits ? (
                <>
                  <FigureLabel label={tr("今日支出")} />
                  <View style={{ overflow: "hidden" }}>
                    <View style={amountMotion}>
                      <Metric
                        value={digits}
                        scale={props.paired ? "report" : "display"}
                        accessibilityLabel={amount(first.minor, first.currency)}
                      />
                    </View>
                  </View>
                </>
              ) : (
                <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
                  <DesignText variant="headline">{tr("今天暂无支出")}</DesignText>
                  <DesignIcon icon="chevron" size={15} tone="muted" />
                </View>
              )}
              {s.spending.slice(1).map((item) => (
                <Metric
                  value={displayAmount(item.minor, item.currency)}
                  accessibilityLabel={amount(item.minor, item.currency)}
                  scale="compact"
                />
              ))}
            </Button>
            {s.spending_count > 0 && (
              <Note>{tr("%{count} 笔支出", { count: s.spending_count })}</Note>
            )}
            {allowance !== null && balance !== null && budget && (
              <>
                {allowance > 0n && availableSpent > 0n && (
                  <ProgressTrack
                    ratio={Number(availableSpent) / Number(allowance)}
                    over={over}
                    label={tr("今日预算进度")}
                  />
                )}
                <Button
                  testID="today-budget-details"
                  accessibilityState={{ expanded: budgetOpen() }}
                  onPress={() => budgetOpen.set(!budgetOpen())}
                  activeStyle={pressed("row")}
                  style={{
                    minHeight: palette()().touch,
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 4,
                    backgroundColor: "transparent",
                  }}
                >
                  <View style={{ flexShrink: 1, overflow: "hidden" }}>
                    <View style={budgetMotion}>
                      <DesignText
                        variant="subhead"
                        numeric
                        tone={over || balance < 0n ? "caution" : "accent"}
                        testID="today-allowance"
                      >
                        {balance < 0n
                          ? tr("本月预算已用完 · 超出 %{v}", {
                              v: displayAmount((-balance).toString(), "CNY"),
                            })
                          : balance === 0n
                            ? tr("本月预算已用完")
                            : allowance <= 0n && budget.reserved_minor === "0" && paid === 0n
                              ? tr("本月还剩 %{v}", { v: displayAmount(balance.toString(), "CNY") })
                              : over
                                ? tr("超出今日额度 %{v}", {
                                    v: displayAmount(
                                      (availableSpent - allowance).toString(),
                                      "CNY",
                                    ),
                                  })
                                : tr("今日可花 %{v}", {
                                    v: displayAmount(
                                      (allowance - availableSpent).toString(),
                                      "CNY",
                                    ),
                                  })}
                      </DesignText>
                    </View>
                  </View>
                  <DisclosureChevron expanded={budgetOpen()} size={13} />
                </Button>
              </>
            )}
          </View>
        </Reveal>
      </Column>
    );
  };
}

function Body(
  props: TodayActions & {
    lead: boolean;
    showLog: boolean;
    day: string;
    body: Summary["body"];
    wearable: Summary["garmin"]["summary"];
  },
) {
  return () => {
    const b = props.body;
    const day = props.wearable;
    const figures: { label: string; value: string; unit?: string }[] = [];
    if (day?.sleep_seconds !== undefined) {
      const minutes = Math.round(day.sleep_seconds / 60);
      figures.push({
        label: tr("昨夜睡眠"),
        value: tr("%{v} 时 %{v1} 分", { v: Math.floor(minutes / 60), v1: minutes % 60 }),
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
    const single = figures.length === 0;
    const count = figures.length + Number(!!b);
    const columns = count <= 2 ? count : count === 3 && wideMetrics() ? 3 : 2;
    const basis = () => (columns === 3 ? ("29%" as const) : ("45%" as const));
    const weight = b && (
      <Button
        testID="extension-action-body"
        accessibilityLabel={[tr("查看身体指标"), measure(b.kg, "kg", 1), measuredOn, trend]
          .filter(Boolean)
          .join(", ")}
        onPress={() => props.action("body")}
        style={{
          flexGrow: 1,
          flexBasis: single
            ? undefined
            : !wideMetrics() || (!!trend && columns === 3)
              ? "100%"
              : basis(),
          minWidth: 0,
          minHeight: 48,
          gap: 3,
          backgroundColor: "transparent",
          alignItems: "stretch",
        }}
        activeStyle={pressed("row")}
      >
        <View
          style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", columnGap: 8 }}
        >
          <DesignText variant="caption" tone="muted">
            {tr("体重")}
          </DesignText>
          <DesignText variant="caption" tone="muted" accessibilityLabel={measuredOn}>
            {civilDate(b.day, locale(), false, b.day.slice(0, 4) !== props.day.slice(0, 4))}
          </DesignText>
        </View>
        <Metric
          value={b.kg.toFixed(1)}
          unit="kg"
          scale={props.lead && single ? "report" : "tile"}
        />
        {b.weekly_change_kg !== null && (
          <DesignText variant="caption" tone="muted" accessibilityLabel={trend}>
            {tr("7 天 %{v}%{v1}", {
              v: b.weekly_change_kg > 0 ? "+" : "",
              v1: measure(b.weekly_change_kg, "kg", 1),
            })}
          </DesignText>
        )}
      </Button>
    );
    return (
      <View testID="today-body" style={{ gap: 6 }}>
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
          }}
        >
          {single ? (
            (weight ?? <Note>{tr("尚未记录体重。")}</Note>)
          ) : (
            <DesignText variant="headline">{tr("身体")}</DesignText>
          )}
          {props.showLog && <LogWeight action={props.action} />}
        </View>
        {!single && (
          <View
            style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "flex-start", gap: 12 }}
          >
            {weight}
            {figures.map((item, index) => (
              <View style={{ flexBasis: basis(), flexGrow: 1, minWidth: 0 }}>
                <Metric
                  {...item}
                  scale={
                    props.lead && !b && index === 0 && columns < 3 && wideMetrics()
                      ? "lead"
                      : "tile"
                  }
                />
              </View>
            ))}
          </View>
        )}
      </View>
    );
  };
}

/** The owner's empty journal. The mirrored mark is the app's Threshold. */
function Notebook() {
  const p = palette();
  return (
    <Canvas
      style={{ width: 112, height: 116 }}
      draw={(c) => {
        const { action, ink, onAction, canvas, accent, bodyMark } = p();
        c.save();
        c.translate(52, 54);
        c.rotate(0.2);
        const round = (x: number, y: number, w: number, h: number, r: number, fill: string) => {
          c.beginPath();
          c.roundRect(x, y, w, h, r);
          c.fillStyle = fill;
          c.fill();
        };
        round(-34, -41, 68, 90, 7, ink);
        round(-32, -39, 65, 86, 6, canvas);
        round(9, 41, 6, 13, 1, bodyMark);
        round(-34, -45, 68, 89, 6, action);
        c.globalAlpha = 0.3;
        round(-28, -44, 1, 87, 0.5, onAction);
        round(-26, -44, 2, 87, 1, ink);
        c.globalAlpha = 1;
        c.fillStyle = onAction;
        for (const d of [-1, 1]) {
          c.beginPath();
          c.moveTo(2 + d * 2, -17);
          c.lineTo(2 + d * 12, -12);
          c.lineTo(2 + d * 12, 11);
          c.lineTo(2 + d * 2, 6);
          c.closePath();
          c.fill();
        }
        c.translate(42, 4);
        round(-3, -35, 6, 66, 3, accent);
        round(-1, -34, 1, 58, 0.5, canvas);
        round(-3, 24, 6, 5, 1, ink);
        round(-1, 29, 2, 6, 1, ink);
        c.restore();
      }}
    />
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
  const recordDay = computed(() => {
    const s = data.data();
    return s && !s.first_use && canReadRecords ? s.day : null;
  });
  const records = useQuery<NaviExtension.RecordsResult>(
    ID,
    () => props.scope,
    () => {
      const day = recordDay();
      return day
        ? {
            type: "records",
            from: day,
            to: day,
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
  const actions = useJournalActions(enabled, records.display, run);
  const action = (target: NaviExtension.TodayAction) => run({ type: "today-action", target });
  const date = (s: Summary) => (
    <DesignText variant="subhead" tone="muted" accessibilityLabel={s.day}>
      {civilDate(s.day, locale(), true)}
    </DesignText>
  );
  const hasGarminFigures = computed(() => {
    const garmin = data.display()?.garmin.summary;
    return garmin?.sleep_seconds !== undefined || garmin?.burned_kcal !== undefined;
  });
  const hasTotals = computed(() => {
    const summary = data.display();
    return !!summary && (hasSpending(summary) || !!summary.nutrition);
  });
  const total = computed(() => records.data()?.page.total);
  const preview = computed(() =>
    (records.data()?.page.items ?? [])
      .filter(
        ({ record }) =>
          !(record.kind === "weight" && record.day === data.display()?.body?.day) &&
          !(record.kind === "garmin" && hasGarminFigures()),
      )
      .slice(0, PREVIEW),
  );
  const content = () => (
    <View
      testID="native-today-overview"
      onMoveShouldSetResponderCapture={actions.dismissOnScroll}
      style={{ gap: 12 }}
    >
      {error() && <Note error>{error()}</Note>}
      <TabQueryContent
        query={data}
        render={(current) => {
          const firstUse = computed(() => current().first_use);
          const nutrition = section(() => current().nutrition);
          const goal = computed(() => current().goal_kcal);
          const spending = section(() => {
            const { spending, spending_count, budget } = current();
            return { spending, spending_count, budget };
          });
          const single = computed(() => !hasSpending(spending()));
          const columns = computed(() => paired(current()));
          const weight = section(() => current().body);
          const wearable = section(() => current().garmin.summary);
          const pending = section(() => {
            const {
              pending_count,
              pending_names,
              receipt_count,
              receipt_action,
              statement_pending,
            } = current();
            return {
              pending_count,
              pending_names,
              receipt_count,
              receipt_action,
              statement_pending,
            };
          });
          const hasBody = computed(() => !!current().body || hasGarminFigures());
          const bodyFirst = computed(
            () => !firstUse() && !current().spending.length && !nutrition() && hasBody(),
          );
          const showShortcuts = computed(
            () =>
              !firstUse() ||
              current().has_favorites ||
              !!current().pending_count ||
              !!current().receipt_count ||
              current().statement_pending,
          );
          const weigh = computed(() => current().body?.day !== current().day);
          // The dock already opens the focused composer on the main tab.
          const entry = () => props.scope.type !== "tab" && current().account_ready;
          const importFile = () =>
            !current().account_ready &&
            !current().statement_pending &&
            current().receipt_count === 0;
          const settle = reflowOnChange(() =>
            [
              firstUse(),
              hasBody(),
              bodyFirst(),
              hasTotals(),
              !!nutrition(),
              showShortcuts(),
              current().has_favorites,
              weigh(),
              !!pending().pending_count,
              !!pending().receipt_count,
              pending().statement_pending,
            ].join(":"),
          );
          const body = () => (
            <Body
              day={current().day}
              body={weight()}
              wearable={wearable()}
              action={action}
              lead={bodyFirst()}
              showLog={!showShortcuts() || !weigh()}
            />
          );
          const totals = () => (
            <Reveal
              open={macros() && !!nutrition()}
              gap={8}
              content={() => {
                const n = nutrition();
                return (
                  n && (
                    <DesignText variant="subhead" tone="muted" testID="today-macros">
                      {tr("蛋白质 %{v}g · 碳水 %{v1}g · 脂肪 %{v2}g", {
                        v: n.protein_g.toFixed(1),
                        v1: n.carbs_g.toFixed(1),
                        v2: n.fat_g.toFixed(1),
                      })}
                    </DesignText>
                  )
                );
              }}
            >
              <View
                style={{
                  flexDirection: columns() ? "row" : "column",
                  gap: columns() ? 24 : 16,
                }}
              >
                <Spending summary={spending()} paired={columns()} action={action} />
                <Intake
                  nutrition={nutrition()}
                  goal={goal()}
                  paired={columns()}
                  single={single()}
                  hasAmount={!!spending().spending.length}
                  action={action}
                  expanded={macros()}
                  toggle={() => macros.set(!macros())}
                />
              </View>
            </Reveal>
          );
          return (
            <View ref={settle} style={{ gap: 16 }}>
              {props.scope.type !== "tab" && date(current())}
              <View style={{ gap: 4 }}>
                {() => {
                  const s = pending();
                  const draftLabel = tr("AI 草稿 · %{pending_count} 条", {
                    pending_count: s.pending_count,
                  });
                  const singleDraft = s.pending_count === 1;
                  const draftAction = singleDraft ? tr("核对草稿") : draftLabel;
                  return (
                    <PendingWork
                      drafts={s.pending_count}
                      receipts={s.receipt_count}
                      receiptAction={s.receipt_action}
                      statement={s.statement_pending}
                      resume={() => action("statement-file")}
                      review={() => action("statement-import")}
                    >
                      {s.pending_count > 0 && (
                        <ActionRow
                          label={draftAction}
                          accessibilityLabel={[draftAction, ...s.pending_names].join(" · ")}
                          subtitle={s.pending_names.join(tr("、")) || tr("确认后才写入")}
                          id={singleDraft ? "review-draft" : "records"}
                          run={() => action(singleDraft ? "review-draft" : "records")}
                        />
                      )}
                    </PendingWork>
                  );
                }}
                {props.scope.type === "tab" && <DesignNotices today />}
                <TodaySuggestions extension={ID} scope={props.scope} />
              </View>
              {!showShortcuts() && (
                <FocusBand gap={12}>
                  <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
                    <View style={{ flex: 1, minWidth: 0, gap: 8 }}>
                      <DesignText variant="title">{tr("从第一条记录开始")}</DesignText>
                      <Note>
                        {current().account_ready
                          ? tr("说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。")
                          : tr("输入金额就能记支出。用文字或照片记录，请先设置模型。")}
                      </Note>
                    </View>
                    {wideMetrics() && <Notebook />}
                  </View>
                  <View
                    style={{
                      flexDirection: "row",
                      flexWrap: "wrap",
                      gap: 12,
                      alignItems: "center",
                    }}
                  >
                    <Action
                      primary
                      label={tr("快捷支出")}
                      id="quick-expense"
                      run={() => action("quick-expense")}
                    />
                    {current().account_ready ? (
                      <Action
                        variant="quiet"
                        label={tr("开始记录")}
                        id="new-entry"
                        run={() => action("new-entry")}
                      />
                    ) : (
                      <Action
                        variant="quiet"
                        label={tr("设置模型")}
                        id="setup-model"
                        run={() => action("model-settings")}
                      />
                    )}
                    <Action
                      variant="quiet"
                      label={tr("导入账单")}
                      id="statement-file"
                      run={() => action("statement-file")}
                    />
                  </View>
                </FocusBand>
              )}
              {showShortcuts() && (
                <QuickActions
                  entry={entry()}
                  importFile={importFile()}
                  favorites={current().has_favorites}
                  weigh={weigh()}
                  action={action}
                />
              )}
              <View style={{ gap: 16 }}>
                {bodyFirst() && <FocusBand>{body()}</FocusBand>}
                {hasTotals() && (firstUse() ? totals() : <FocusBand>{totals()}</FocusBand>)}
                {hasBody() && !bodyFirst() && body()}
                {!nutrition() && (
                  <View
                    testID="today-intake"
                    style={{
                      flexDirection: "row",
                      flexWrap: "wrap",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 6,
                    }}
                  >
                    <Note>{tr("尚未记录饮食")}</Note>
                    <IntakeGoal goal={goal()} action={action} />
                  </View>
                )}
                {!hasBody() && !showShortcuts() && body()}
              </View>
            </View>
          );
        }}
      />
      {/* Keep contributions mounted while Today refreshes after a log or preference change. */}
      <View style={{ gap: 4 }}>
        <Contribution kind="today" extension={ID} scope={props.scope} nativePlacement="quick-log" />
      </View>
      {data.display() && !data.display()?.first_use && (
        <View style={{ gap: 4 }}>
          {!canReadRecords && <Note>{tr("请授权读取今日记录，可在扩展权限中更改授权。")}</Note>}
          <QueryContent query={records} />
          <If when={!!total()}>
            <Button
              testID="extension-action-all-today-records"
              onPress={() => action("day-records")}
              style={{
                minHeight: 48,
                justifyContent: "center",
                backgroundColor: "transparent",
              }}
              activeStyle={pressed("row")}
            >
              <View
                style={{
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "space-between",
                  flexWrap: "wrap",
                  gap: 4,
                }}
              >
                {preview().length > 0 && (
                  <DesignText variant="headline">{tr("今日记录")}</DesignText>
                )}
                <View style={{ flexDirection: "row", alignItems: "center", gap: 3 }}>
                  <DesignText variant="caption" tone={preview().length ? "muted" : "accent"}>
                    {preview().length > 0 && (total() ?? 0) > preview().length
                      ? tr("查看全部 (%{total})", { total: total() ?? 0 })
                      : tr("当日明细 (%{total})", { total: total() ?? 0 })}
                  </DesignText>
                  <DesignIcon icon="chevron" size={15} tone="muted" />
                </View>
              </View>
            </Button>
            <Each of={preview()} key={({ record }) => `${record.kind}:${record.id}`}>
              {(latest, index) => (
                <JournalRow
                  row={latest()}
                  id={["latest-record", "previous-record", "earlier-record"][index()]}
                  last={index() === preview().length - 1}
                  actions={actions}
                />
              )}
            </Each>
          </If>
        </View>
      )}
      {data.data()?.alert_triggered && (
        <ActionRow
          label={tr("今日已触发提醒")}
          id="triggered-alerts"
          run={() => action("alerts")}
        />
      )}
      {data.data()?.review_ready && !data.data()?.first_use && (
        <ActionRow
          label={tr("可生成上周解读")}
          leading={<DesignIcon icon="sparkle" size={18} tone="accent" />}
          id="review"
          run={() => action("review")}
        />
      )}
    </View>
  );
  return props.scope.type === "tab" ? (
    <Screen
      title={tr("今天")}
      context={() => {
        const s = data.data();
        return s ? date(s) : null;
      }}
      pinTitle
      tab="today"
      actions={
        <>
          <IconAction
            icon="photo"
            label={tr("拍照或选图记录")}
            id="capture-photo"
            run={() => action("new-photo")}
          />
          <IconAction icon="bell" label={tr("条件提醒")} id="alerts" run={() => action("alerts")} />
          <IconAction
            icon="settings"
            label={tr("设置")}
            id="settings"
            run={() => action("settings")}
          />
        </>
      }
    >
      {content()}
    </Screen>
  ) : (
    content()
  );
}
