import { formatNativeAmount as amount, displayAmount } from "naviwealth-sdk/money";
import {
  DesignText,
  DisclosureChevron,
  Metric,
  Note,
  ProgressTrack,
  palette,
  pressed,
  Reveal,
  rollingMotion,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { fontScale, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { grouped, measure, type Summary, type TodayActions, wideMetrics } from "./format";
import { tr } from "./i18n";

export type SpendingSummary = Pick<Summary, "spending" | "spending_count" | "budget">;

/** Both readings must fit side by side at one size, currency and cents included. */
export function paired(s: Summary) {
  const room = (windowSize().width - 64) / (2 * fontScale());
  const spend = Math.max(
    0,
    ...s.spending.map(
      (item, i) => displayAmount(item.minor, item.currency).length * (i === 0 ? 20 : 10),
    ),
  );
  const intake = s.nutrition ? grouped(s.nutrition.kcal).length * 18 + 32 : 86;
  return wideMetrics() && Math.max(spend, intake) <= room;
}

/** The same three levels on both sides: what it is, how much, and against what. */
function Column(props: { children?: JSX.Element; testID: string; paired: boolean }) {
  return (
    <View testID={props.testID} style={{ flex: props.paired ? 1 : undefined, minWidth: 0, gap: 6 }}>
      {props.children}
    </View>
  );
}

function Figure(props: {
  label: string;
  id: string;
  accessibilityLabel: string;
  expanded?: boolean;
  run: () => void;
  children?: JSX.Element;
}) {
  return (
    <Button
      testID={`extension-action-${props.id}`}
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={props.expanded === undefined ? undefined : { expanded: props.expanded }}
      onPress={props.run}
      activeStyle={pressed("card")}
      style={{
        minHeight: 62,
        justifyContent: "flex-start",
        alignItems: "stretch",
        gap: 3,
        backgroundColor: "transparent",
      }}
    >
      <View style={{ flexDirection: "row", gap: 4, alignItems: "center" }}>
        <DesignText variant="caption" tone="muted">
          {props.label}
        </DesignText>
        <DisclosureChevron expanded={props.expanded} size={13} />
      </View>
      {props.children}
    </Button>
  );
}

/** A full touch target that reads as one line under the progress track. */
const statusLine = () => ({
  minHeight: palette()().touch,
  marginTop: -8,
  marginBottom: -14,
});

function Status(props: {
  id: string;
  accessibilityLabel?: string;
  expanded?: boolean;
  run: () => void;
  children?: JSX.Element;
}) {
  return (
    <Button
      testID={props.id}
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={props.expanded === undefined ? undefined : { expanded: props.expanded }}
      onPress={props.run}
      activeStyle={pressed("row")}
      style={{
        ...statusLine(),
        flexDirection: "row",
        flexWrap: "wrap",
        alignItems: "center",
        alignContent: "center",
        columnGap: 8,
        backgroundColor: "transparent",
      }}
    >
      {props.children}
    </Button>
  );
}

export function Intake(
  props: TodayActions & {
    nutrition: Summary["nutrition"];
    goal: number | null;
    paired: boolean;
    /** The other side has a progress track to line up with. */
    level: boolean;
    expanded: boolean;
    toggle: () => void;
  },
) {
  return () => {
    const n = props.nutrition;
    const goal = props.goal;
    const eaten = n?.kcal ?? 0;
    return (
      <Column testID="today-intake" paired={props.paired}>
        {n ? (
          <Figure
            id="nutrition-details"
            label={tr("摄入")}
            accessibilityLabel={props.expanded ? tr("收起营养明细") : tr("营养明细")}
            expanded={props.expanded}
            run={props.toggle}
          >
            <Metric
              value={grouped(n.kcal)}
              unit="kcal"
              scale={props.paired ? "lead" : "report"}
              accessibilityLabel={`${grouped(n.kcal)} kcal`}
            />
          </Figure>
        ) : (
          <View style={{ minHeight: 62, gap: 3 }}>
            <DesignText variant="caption" tone="muted">
              {tr("摄入")}
            </DesignText>
            <Metric
              value="—"
              unit="kcal"
              scale={props.paired ? "lead" : "report"}
              accessibilityLabel={tr("尚未记录")}
            />
          </View>
        )}
        {goal === null || !n ? (
          (props.level || goal !== null) && <View style={{ height: 4 }} />
        ) : (
          <ProgressTrack ratio={eaten / goal} over={eaten > goal} label={tr("热量目标进度")} />
        )}
        <Status
          id="extension-action-calorie-goal"
          accessibilityLabel={
            goal === null
              ? tr("设置每日热量目标")
              : tr("每日目标 %{v} · 修改", { v: measure(goal, "kcal") })
          }
          run={() => props.action("calorie-goal")}
        >
          {goal !== null && n && (
            <DesignText variant="subhead" numeric tone={eaten > goal ? "caution" : "accent"}>
              {eaten > goal
                ? tr("超出 %{v} kcal", { v: grouped(eaten - goal) })
                : tr("剩余 %{v} kcal", { v: grouped(goal - eaten) })}
            </DesignText>
          )}
          {(!n || goal === null || props.expanded) && (
            <DesignText
              variant={goal === null ? "subhead" : "caption"}
              numeric
              tone={goal === null ? "accent" : "muted"}
            >
              {goal === null ? tr("设置热量目标") : tr("目标 %{v}", { v: grouped(goal) })}
            </DesignText>
          )}
        </Status>
      </Column>
    );
  };
}

export function Spending(
  props: TodayActions & { summary: SpendingSummary; paired: boolean; level: boolean },
) {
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
    const first = s.spending[0];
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
    return (
      <Column testID="today-spending" paired={props.paired}>
        <Reveal
          open={!!budget && budgetOpen()}
          gap={6}
          content={
            budget && (
              <View style={{ gap: 4 }}>
                {s.spending_count > 0 && (
                  <Note>{tr("%{count} 笔支出", { count: s.spending_count })}</Note>
                )}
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
          <View style={{ gap: 6 }}>
            <Figure
              id="spending"
              label={tr("支出")}
              accessibilityLabel={tr("查看今日支出记录")}
              run={() => props.action("spending")}
            >
              {first ? (
                <View style={{ overflow: "hidden" }}>
                  <View style={amountMotion}>
                    <Metric
                      value={displayAmount(first.minor, first.currency)}
                      scale={props.paired ? "lead" : "report"}
                      accessibilityLabel={amount(first.minor, first.currency)}
                    />
                  </View>
                </View>
              ) : (
                <Metric
                  value={displayAmount("0", "CNY")}
                  scale={props.paired ? "lead" : "report"}
                  accessibilityLabel={tr("暂无支出")}
                />
              )}
            </Figure>
            {s.spending.slice(1).map((item) => (
              <Metric
                value={displayAmount(item.minor, item.currency)}
                accessibilityLabel={amount(item.minor, item.currency)}
                scale="compact"
              />
            ))}
            {allowance !== null && balance !== null && budget ? (
              <>
                <ProgressTrack
                  ratio={allowance > 0n ? Number(availableSpent) / Number(allowance) : 1}
                  over={over || balance < 0n}
                  label={tr("今日预算进度")}
                />
                <Status
                  id="today-budget-details"
                  expanded={budgetOpen()}
                  run={() => budgetOpen.set(!budgetOpen())}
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
                </Status>
              </>
            ) : (
              s.spending_count > 0 && (
                <View
                  style={{
                    ...statusLine(),
                    justifyContent: "center",
                    paddingTop: props.level ? 20 : 0,
                  }}
                >
                  <Note>{tr("%{count} 笔支出", { count: s.spending_count })}</Note>
                </View>
              )
            )}
          </View>
        </Reveal>
      </Column>
    );
  };
}

/** Meal evidence behind the intake reading. */
export function Macros(props: { nutrition: NonNullable<Summary["nutrition"]> }) {
  return (
    <View testID="today-macros" style={{ gap: 4 }}>
      <Note>{tr("%{meals} 餐饮食记录", { meals: props.nutrition.meals })}</Note>
      <DesignText variant="subhead" tone="muted">
        {tr("蛋白质 %{v}g · 碳水 %{v1}g · 脂肪 %{v2}g", {
          v: props.nutrition.protein_g.toFixed(1),
          v1: props.nutrition.carbs_g.toFixed(1),
          v2: props.nutrition.fat_g.toFixed(1),
        })}
      </DesignText>
    </View>
  );
}
