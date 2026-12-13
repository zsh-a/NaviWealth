import { FlowChart } from "naviwealth-sdk/assets/flow";
import {
  type InfiniteQueryResource,
  today,
  useInfiniteQuery,
  useQuery,
} from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignText,
  InfiniteContent,
  Metric,
  palette,
} from "naviwealth-sdk/ui";
import { computed, effect, fontScale, signal, View } from "nsh";
import { DayLink } from "./daily";
import { chartMinor, dated, flowAmount, money, short, signedMoney, span } from "./format";
import { tr } from "./i18n";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import {
  type Feature,
  type FinanceKind,
  monthBack,
  periodLabel,
  type Selection,
} from "./selection";
import {
  ActionGroup,
  ContextHeader,
  Footnote,
  Label,
  MoreLink,
  PageStack,
  Panel,
  Resource,
  type RowItem,
  Rows,
  Stack,
} from "./ui";

type Currency = NaviExtension.CurrencyCode;
type FinanceTarget = NaviExtension.ReviewFinanceTarget;
const PAGE_SIZE = 8;

function Budget(props: { summary: NaviExtension.ReviewSummary; open: () => void }) {
  const p = palette();
  return () => {
    const { finance, selection, current } = props.summary;
    if (!finance || finance.budget_minor === null) {
      return (
        <ActionGroup
          items={[{ id: "open-budget", title: tr("设置月预算"), onPress: props.open }]}
        />
      );
    }
    const budget = BigInt(finance.budget_minor);
    const spent = BigInt(finance.spending.current_minor);
    const diff = budget - spent;
    const positive = spent < 0n ? 0n : spent;
    const pct = budget > 0n ? (positive * 100n + budget / 2n) / budget : 0n;
    const geometry =
      budget > 0n ? Number(positive > budget ? 10000n : (positive * 10000n) / budget) : 0;
    const elapsed = Number(current.to.slice(8, 10));
    const days = new Date(
      Date.UTC(Number(current.from.slice(0, 4)), Number(current.from.slice(5, 7)), 0),
    ).getUTCDate();
    const pace = (budget * BigInt(elapsed) + BigInt(Math.floor(days / 2))) / BigInt(days);
    return (
      <Panel
        title={tr("月预算")}
        trailing={
          <Action
            label={tr("修改月预算")}
            variant="quiet"
            size="compact"
            id="open-budget"
            run={props.open}
          />
        }
      >
        <Metric
          scale="lead"
          value={money(finance.budget_minor, "CNY")}
          caption={`${diff < 0n ? tr("已超预算") : tr("预算剩余")} ${money((diff < 0n ? -diff : diff).toString(), "CNY")}`}
        />
        <Footnote>
          {tr("预算使用")} · {`${pct}%`}
        </Footnote>
        <View style={{ height: 4, borderRadius: 2, backgroundColor: p().track }}>
          <View
            style={{
              height: 4,
              borderRadius: 2,
              width: `${geometry / 100}%`,
              backgroundColor: p().accent,
            }}
          />
        </View>
        {selection.back === 0 && (
          <Footnote>
            {tr("第 %{elapsed}/%{days} 天 · 日历节奏参考 %{v}", {
              elapsed,
              days,
              v: money(pace.toString(), "CNY"),
            })}
          </Footnote>
        )}
      </Panel>
    );
  };
}

function NetWorth(props: {
  focus?: boolean;
  net: NaviExtension.ReviewNetWorth;
  breakdown: (kind: FinanceKind) => void;
  utility: (target: FinanceTarget) => void;
}) {
  return () => {
    const net = props.net;
    if (net.status !== "complete") {
      return (
        <Panel focus={props.focus} title={tr("净资产变化（CNY）")}>
          <Label>
            {net.status === "missing-rates"
              ? tr("缺少汇率：%{v}", { v: net.currencies.join(tr("、")) })
              : net.status === "no-records"
                ? tr("没有足够的资产记录。")
                : tr("当前区间无法估值。")}
          </Label>
          {net.status === "missing-rates" &&
            net.currencies
              .filter((currency): currency is "USD" | "HKD" => currency !== "CNY")
              .map((currency) => (
                <Action
                  label={tr("查看 %{currency} 汇率", { currency })}
                  id={`open-fx-${currency.toLowerCase()}`}
                  run={() => props.utility({ type: "exchange-rate", currency })}
                />
              ))}
        </Panel>
      );
    }
    const c = net.contributions;
    const group = (rows: { title: string; minor: string; kind?: FinanceKind; id?: string }[]) => ({
      total: signedMoney(rows.reduce((sum, row) => sum + BigInt(row.minor), 0n).toString(), "CNY"),
      rows: rows.map((row) => ({
        title: row.title,
        value: signedMoney(row.minor, "CNY"),
        valueTone: (BigInt(row.minor) > 0n ? "gain" : BigInt(row.minor) < 0n ? "loss" : "muted") as
          | "gain"
          | "loss"
          | "muted",
        id: row.id,
        onPress: row.kind
          ? () => {
              if (row.kind) {
                props.breakdown(row.kind);
              }
            }
          : undefined,
      })),
    });
    const economic = group([
      {
        title: tr("收入"),
        minor: c.income_minor,
        kind: "income-records",
        id: "net-income-records",
      },
      {
        title: tr("支出"),
        minor: c.spending_minor,
        kind: "spending-records",
        id: "open-spending-records",
      },
      {
        title: tr("投资收益"),
        minor: c.investment_minor,
        kind: "investment",
        id: "open-investment",
      },
      { title: tr("汇率"), minor: c.exchange_minor },
    ]);
    const bookkeeping = group([
      { title: tr("期初录入"), minor: c.openings_minor, kind: "openings", id: "open-openings" },
      {
        title: tr("余额调整"),
        minor: c.adjustments_minor,
        kind: "adjustments",
        id: "open-adjustments",
      },
    ]);
    return (
      <Panel
        focus={props.focus}
        title={tr("净资产变化（CNY）")}
        trailing={
          <MoreLink
            id="open-trend"
            label={tr("查看净资产趋势")}
            text={tr("趋势")}
            onPress={() => props.utility({ type: "trend" })}
          />
        }
      >
        <Metric
          scale="lead"
          value={signedMoney(net.change_minor, "CNY")}
          caption={`${money(net.start_minor, "CNY")} → ${money(net.end_minor, "CNY")}`}
          tone={
            BigInt(net.change_minor) > 0n ? "gain" : BigInt(net.change_minor) < 0n ? "loss" : "ink"
          }
        />
        <Stack gap={4}>
          <Footnote>{tr("经济变化 %{total}", { total: economic.total })}</Footnote>
          <Rows items={economic.rows} />
        </Stack>
        <Stack gap={4}>
          <Footnote>{tr("账务调整 %{total}", { total: bookkeeping.total })}</Footnote>
          <Rows items={bookkeeping.rows} />
        </Stack>
        <Footnote>{tr("期初录入与余额调整是账务变化，不是投资收益。")}</Footnote>
      </Panel>
    );
  };
}

function CategoryFlow(props: {
  focus?: boolean;
  title: string;
  spending: boolean;
  flow: NaviExtension.ReviewFlow;
  day?: NaviExtension.ReviewFinance["spending_daily"][number];
  currency: Currency;
  breakdown: (kind: FinanceKind) => void;
  utility: (target: FinanceTarget) => void;
}) {
  const flow = () => props.flow;
  const rows = computed(() => flow().categories.slice(0, 5));
  const p = palette();
  const values = computed(() =>
    rows().flatMap((row) => [chartMinor(row.current_minor), chartMinor(row.previous_minor)]),
  );
  const safe = () => values().every((value) => value !== null);
  const max = () => Math.max(1, ...values().map((value) => value ?? 0));
  const actions = (): RowItem[] => {
    const items: RowItem[] = [];
    if (props.spending) {
      if (flow().current_records > 0) {
        items.push({
          title: tr("本期支出记录"),
          id: "open-spending",
          onPress: () => props.breakdown("selected-spending-records"),
        });
      }
    } else {
      items.push({
        title: tr("普通收入记录"),
        id: "open-income-records",
        onPress: () => props.breakdown("income-records"),
      });
    }
    return items;
  };
  const notes = () => {
    const parts: string[] = [];
    if (
      rows().some((row) => row.current_minor.startsWith("-") || row.previous_minor.startsWith("-"))
    ) {
      parts.push(tr("条形按绝对值绘制，负号保留退款或冲回净额"));
    }
    if (!safe()) {
      parts.push(tr("金额超出图形精确范围，以上保留完整金额"));
    }
    return parts.join(" · ");
  };
  return (
    <Panel
      focus={props.focus}
      title={props.title}
      trailing={
        <MoreLink
          id={props.spending ? "open-spending-categories" : "open-income-categories"}
          label={props.spending ? tr("查看全部支出分类") : tr("查看全部收入分类")}
          text={
            flow().category_count > rows().length
              ? tr("全部 %{category_count} 类", { category_count: flow().category_count })
              : tr("全部")
          }
          onPress={() =>
            props.breakdown(props.spending ? "spending-categories" : "income-categories")
          }
        />
      }
    >
      <Metric
        scale="lead"
        value={flowAmount(flow().current_minor, flow().current_records, props.currency)}
        caption={tr("前期 %{v} · 本期 %{current_records} 笔 / 前期 %{previous_records} 笔", {
          v: flowAmount(flow().previous_minor, flow().previous_records, props.currency),
          current_records: flow().current_records,
          previous_records: flow().previous_records,
        })}
      />
      {props.day && (
        <DayLink
          id="open-spending-day"
          point={{
            day: props.day.day,
            amount: props.day.minor === null ? null : money(props.day.minor, props.currency),
          }}
          onDay={(day) => props.utility({ type: "spending-day", day })}
        />
      )}
      <View style={{ gap: 0 }}>
        {rows().map((row, index) => {
          const delta = BigInt(row.current_minor) - BigInt(row.previous_minor);
          const tone =
            delta === 0n
              ? "muted"
              : (props.spending ? delta < 0n : delta > 0n)
                ? "positive"
                : "caution";
          return (
            <View
              style={{
                borderTopWidth: index ? 0.5 : 0,
                borderColor: p().line,
                paddingVertical: 8,
                gap: 4,
              }}
            >
              <View
                style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 8 }}
              >
                <View style={{ flex: 1, minWidth: 0 }}>
                  <DesignText>{row.name}</DesignText>
                </View>
                <DesignText variant="callout">
                  {money(row.current_minor, props.currency)}
                </DesignText>
                {flow().previous_records > 0 && (
                  <DesignText variant="subhead" tone={tone}>
                    {signedMoney(delta.toString(), props.currency)}
                  </DesignText>
                )}
              </View>
              <View
                style={{
                  flexDirection: fontScale() > 1.2 ? "column" : "row",
                  alignItems: fontScale() > 1.2 ? "stretch" : "center",
                  gap: 8,
                }}
              >
                {safe() && (
                  <View
                    style={{
                      flex: 1,
                      minHeight: 12,
                      justifyContent: "center",
                      position: "relative",
                    }}
                    accessibilityLabel={tr("本期长度，前期标记")}
                  >
                    <View style={{ height: 4, borderRadius: 2, backgroundColor: p().track }}>
                      <View
                        style={{
                          height: 4,
                          borderRadius: 2,
                          width: `${((values()[index * 2] ?? 0) / max()) * 100}%`,
                          backgroundColor: p().ink,
                        }}
                      />
                    </View>
                    {flow().previous_records > 0 && (
                      <View
                        style={{
                          position: "absolute",
                          height: 10,
                          width: 1,
                          left: `${((values()[index * 2 + 1] ?? 0) / max()) * 100}%`,
                          backgroundColor: p().muted,
                        }}
                      />
                    )}
                  </View>
                )}
                {flow().previous_records > 0 && (
                  <Footnote>
                    {tr("前期 %{v}", { v: money(row.previous_minor, props.currency) })}
                  </Footnote>
                )}
              </View>
            </View>
          );
        })}
      </View>
      {notes() ? <Footnote>{notes()}</Footnote> : null}
      <ActionGroup items={actions()} />
    </Panel>
  );
}

function CashFlow(props: {
  summary: NaviExtension.ReviewSummary;
  today: string;
  onSelection: (selection: Selection) => void;
  breakdown: (kind: FinanceKind) => void;
}) {
  const focus = signal<string | null>(null);
  const summary = () => props.summary;
  const flow = () => summary().finance?.cash_flow ?? null;
  const currency = () => summary().selection.currency;
  const monthly = () => summary().selection.period === "month";
  const complete = () => flow()?.status === "complete";
  // Focus is local to a period. A changed period must not accidentally
  // inspect another category at the same index.
  const period = computed(() => JSON.stringify(summary().selection));
  effect(() => {
    period();
    focus.set(null);
  });
  const model = computed(() => {
    const flow = summary().finance?.cash_flow;
    if (flow?.status !== "complete") {
      return null;
    }
    const currency = summary().selection.currency;
    const sources = [...flow.sources],
      uses = [...flow.uses];
    if (flow.drawn_minor !== "0") {
      sources.push({ label: tr("动用结余"), minor: flow.drawn_minor, count: 1 });
    }
    if (flow.buys_minor !== "0") {
      uses.push({ label: tr("买入持仓"), minor: flow.buys_minor, count: 1 });
    }
    if (flow.kept_minor !== "0") {
      uses.push({ label: tr("留存"), minor: flow.kept_minor, count: 1 });
    }
    const total = chartMinor(flow.total_minor);
    const sourceRows = sources.map((row) => ({
      title: row.label,
      value: money(row.minor, currency),
      sub: row.count > 1 ? tr("%{count} 类归并", { count: row.count }) : undefined,
    }));
    const useRows = uses.map((row) => ({
      title: row.label,
      value: money(row.minor, currency),
      sub: row.count > 1 ? tr("%{count} 类归并", { count: row.count }) : undefined,
    }));
    // All labels are exact integral minor units; geometry is available only for
    // bounded values. The middle node represents pooled monthly funds, not a
    // claim that one particular receipt financed a particular purchase.
    const geometry =
      total !== null && total > 0
        ? {
            columns: [
              sources.map((row, i) => ({
                key: `source-${i}`,
                label: row.label,
                value: Number(row.minor),
                color: i,
              })),
              [{ key: "month", label: tr("本月"), value: total, color: 0 }],
              uses.map((row, i) => ({
                key: `use-${i}`,
                label: row.label,
                value: Number(row.minor),
                color: i,
              })),
            ],
            links: [
              ...sources.map((row, i) => ({
                from: `source-${i}`,
                to: "month",
                value: Number(row.minor),
              })),
              ...uses.map((row, i) => ({
                from: "month",
                to: `use-${i}`,
                value: Number(row.minor),
              })),
            ],
          }
        : null;
    return { flow, geometry, sourceRows, useRows };
  });
  // These accessors are evaluated by the mounted branch only while the model
  // exists. Do not substitute zero amounts for a missing financial result.
  const currentModel = () => model() as NonNullable<ReturnType<typeof model>>;
  const geometry = () => model()?.geometry;
  const chart = () => geometry() as NonNullable<ReturnType<typeof geometry>>;
  const chosen = () =>
    geometry()
      ?.columns.flat()
      .find((row) => row.key === focus());
  function select(key: string) {
    focus.set(key === "month" || key === focus() ? null : key);
  }
  return (
    <Panel title={tr("资金流向")}>
      <If when={!monthly()}>
        <Label>{tr("按所选周结束日期所在的月份查看资金流。")}</Label>
        <Action
          label={tr("查看本周所属月份资金流")}
          id="show-month-flow"
          run={() =>
            props.onSelection({
              ...summary().selection,
              period: "month",
              back: monthBack(props.today, summary().current.to),
            })
          }
        />
      </If>
      <If when={monthly() && !complete()}>
        <Label>
          {flow()?.status === "empty"
            ? tr("本月没有可归入资金流向的收支或买入。")
            : tr("本月资金流向暂不可用。")}
        </Label>
      </If>
      <If when={monthly() && complete()}>
        <Metric
          scale="lead"
          value={money(currentModel().flow.total_minor, currency())}
          caption={tr("收入 %{v} · 动用结余 %{v1}", {
            v: money(currentModel().flow.source_minor, currency()),
            v1: money(currentModel().flow.drawn_minor, currency()),
          })}
        />
        <If when={!!geometry()}>
          <FlowChart
            label={tr("本月资金流向")}
            currency={currency()}
            columns={chart().columns.map((column) =>
              column.map((node) => ({
                ...node,
                dimmed: focus() !== null && node.key !== "month" && node.key !== focus(),
              })),
            )}
            links={chart().links}
            onNodePress={select}
            onLinkPress={(link) => select(link.from === "month" ? link.to : link.from)}
          />
          {chosen() ? (
            <ActionGroup
              items={[
                {
                  title: chosen()?.label ?? "",
                  value: money((chosen()?.value ?? 0).toString(), currency()),
                  id: "flow-reset",
                  onPress: () => focus.set(null),
                  sub: tr("已聚焦 · 点此恢复全部流向"),
                },
                ...(focus()?.startsWith("source-") && chosen()?.label !== tr("动用结余")
                  ? [
                      {
                        title: tr("查看本期普通收入记录"),
                        id: "flow-income-records",
                        onPress: () => props.breakdown("income-records"),
                      },
                    ]
                  : []),
                ...(focus()?.startsWith("use-") &&
                chosen()?.label !== tr("留存") &&
                chosen()?.label !== tr("买入持仓")
                  ? [
                      {
                        title: tr("查看本期支出分类"),
                        id: "flow-spending-categories",
                        onPress: () => props.breakdown("spending-categories"),
                      },
                    ]
                  : []),
              ]}
            />
          ) : (
            <Footnote>{tr("点选节点或流向查看金额；资金在本月汇集后分配。")}</Footnote>
          )}
        </If>
        <If when={!geometry()}>
          <Footnote>{tr("金额超出图形精确范围，以下保留完整金额。")}</Footnote>
          <Stack gap={4}>
            <Footnote>
              {tr("来源（%{source_count} 个分类）", {
                source_count: currentModel().flow.source_count,
              })}
            </Footnote>
            <Rows items={currentModel().sourceRows} />
          </Stack>
          <Stack gap={4}>
            <Footnote>
              {tr("用途（%{use_count} 个分类）", { use_count: currentModel().flow.use_count })}
            </Footnote>
            <Rows items={currentModel().useRows} />
          </Stack>
        </If>
        <Footnote>{tr("来自已确认的收支及持仓买入，转账不计入。归并项包含其全部金额。")}</Footnote>
      </If>
    </Panel>
  );
}

export function FinancePage(props: PageProps & { netFirst: boolean; day?: string }) {
  const selection = signal(props.selection);
  const day = signal("");
  void today()
    .then(day.set)
    .catch(() => {});
  const query = useQuery<NaviExtension.ReviewSummary>(
    ID,
    () => props.scope,
    () => ({ type: "review-summary", selection: selection() }),
    () => props.active !== false,
    () => "review-finance",
  );
  const breakdown = (kind: FinanceKind) => {
    const result = query.display();
    if (result) {
      openPage(props.run, "finance-breakdown", result.selection, { kind, category: "" });
    }
  };
  const utility = (target: FinanceTarget) => {
    const result = query.display();
    if (result) {
      props.run({ type: "open-review-finance", selection: result.selection, target });
    }
  };
  const compare = () => {
    const result = query.display();
    return result ? tr("对比期间：%{v}", { v: span(result.previous) }) : undefined;
  };
  return (
    <PageStack>
      <Period
        currencies
        selection={selection()}
        summary={query.display()}
        compare={compare()}
        pending={query.previous()}
        updating={query.loading()}
        onChange={selection.set}
      />
      <Resource {...query}>
        {(summary) => {
          const finance = () => summary().finance;
          const report = () => finance() as NaviExtension.ReviewFinance;
          return (
            <PageStack>
              <If when={!finance()}>
                <Label muted>{tr("当前没有获得财务汇总。")}</Label>
              </If>
              <If when={!!finance()}>
                {props.netFirst && (
                  <NetWorth
                    focus
                    net={report().net_worth}
                    breakdown={breakdown}
                    utility={utility}
                  />
                )}
                <CategoryFlow
                  focus={!props.netFirst}
                  title={tr("已记录支出")}
                  spending
                  flow={report().spending}
                  day={report().spending_daily.find((d) => d.day === props.day)}
                  currency={summary().selection.currency}
                  breakdown={breakdown}
                  utility={utility}
                />
                {summary().selection.period === "month" &&
                  summary().selection.currency === "CNY" && (
                    <Budget summary={summary()} open={() => utility({ type: "budget" })} />
                  )}
                <CategoryFlow
                  title={tr("已记录收入")}
                  spending={false}
                  flow={report().income}
                  currency={summary().selection.currency}
                  breakdown={breakdown}
                  utility={utility}
                />
                {day() && (
                  <CashFlow
                    summary={summary()}
                    today={day()}
                    onSelection={selection.set}
                    breakdown={breakdown}
                  />
                )}
                {!props.netFirst && (
                  <NetWorth net={report().net_worth} breakdown={breakdown} utility={utility} />
                )}
              </If>
            </PageStack>
          );
        }}
      </Resource>
    </PageStack>
  );
}

const LABELS: Record<FinanceKind, string> = {
  "spending-categories": tr("支出分类"),
  "income-categories": tr("收入分类"),
  investment: tr("投资收益明细"),
  openings: tr("期初录入明细"),
  adjustments: tr("余额调整明细"),
  "income-records": tr("收入记录"),
  "spending-records": tr("支出记录"),
  "selected-spending-records": tr("已记录支出"),
};
const STATUS = {
  "no-records": tr("所选期间没有相应记录。"),
  "missing-rates": tr("缺少汇率，无法计算完整分解。返回财务详情查看汇率入口。"),
  unavailable: tr("当前区间暂无法计算这项分解。"),
  complete: tr("所选期间没有相应记录。"),
};

function BreakdownRows(
  props: PageProps & {
    result: NaviExtension.ReviewFinanceDetail;
    query: InfiniteQueryResource<NaviExtension.ReviewFinanceDetail>;
  },
) {
  const result = () => props.result;
  const rows = computed(() => props.query.pages().flatMap((value) => value.page.items));
  const kind = () => result().kind;
  const selection = () => result().selection;
  const rowAction = (row: NaviExtension.ReviewFinanceDetailRow): (() => void) | undefined => {
    const currentKind = kind();
    if (row.type === "category" && currentKind === "spending-categories" && row.current_present) {
      return () =>
        openPage(props.run, "finance-breakdown", selection(), {
          kind: "selected-spending-records",
          category: row.account,
        });
    }
    if (row.type === "holding" && row.id !== null) {
      const id = row.id;
      return () =>
        props.run({
          type: "open-review-finance",
          selection: selection(),
          target: { type: "holding", id },
        });
    }
    if (
      row.type === "transaction" &&
      (currentKind === "income-records" ||
        currentKind === "spending-records" ||
        currentKind === "selected-spending-records" ||
        currentKind === "openings" ||
        currentKind === "adjustments")
    ) {
      return () =>
        props.run({
          type: "open-review-finance",
          selection: selection(),
          target: {
            type: "transaction",
            kind: currentKind,
            id: row.id,
            day: row.day,
            currency: row.currency,
          },
        });
    }
    return undefined;
  };
  const item = (row: NaviExtension.ReviewFinanceDetailRow, i: number): RowItem => {
    const onPress = rowAction(row);
    const details =
      row.type === "category"
        ? {
            title: row.name,
            value: row.current_present ? money(row.current_minor, selection().currency) : "—",
            sub: tr("前期 %{v}", {
              v: row.previous_present ? money(row.previous_minor, selection().currency) : "—",
            }),
            id: `category-spend-${i}`,
            actionLabel: tr("查看分类 · %{v}", { v: short(row.name, 52) }),
          }
        : row.type === "holding"
          ? {
              title: row.name,
              value: signedMoney(row.minor, "CNY"),
              sub: row.id === null ? tr("没有可打开的持仓对象") : undefined,
              id: `open-holding-${i}`,
              actionLabel: tr("查看持仓 · %{v}", { v: short(row.name, 52) }),
            }
          : {
              title: row.title,
              value: signedMoney(
                kind() === "selected-spending-records"
                  ? (-BigInt(row.minor)).toString()
                  : row.minor,
                row.currency,
              ),
              sub: dated(row.day),
              id: `open-transaction-${i}`,
              actionLabel: tr("查看记录 · %{v}", { v: short(row.title, 46) }),
            };
    return {
      title: details.title,
      value: details.value,
      sub: details.sub,
      id: onPress ? details.id : undefined,
      onPress,
      accessibilityLabel: onPress ? details.actionLabel : undefined,
    };
  };
  const note = () =>
    kind() === "spending-categories" || kind() === "income-categories"
      ? tr("金额币种 %{currency} · 对比期间 %{v} · — 表示无记录", {
          currency: selection().currency,
          v: span(result().previous),
        })
      : kind() === "income-records"
        ? tr("各原币种普通收入记录（不含投资）；不是折算为 CNY 的净资产贡献。")
        : kind() === "spending-records"
          ? tr("各原币种普通支出记录（不含投资）；不是折算为 CNY 的净资产贡献。")
          : kind() === "selected-spending-records"
            ? tr("金额币种 %{currency}", { currency: selection().currency })
            : tr("净资产贡献 · CNY 折算金额。");
  return (
    <PageStack>
      <ContextHeader
        title={result().selected_spending?.name ?? LABELS[kind()]}
        meta={`${periodLabel(selection())} · ${span(result().current)}`}
        note={note()}
      />
      {result().status !== "complete" || rows().length === 0 ? (
        <Label muted>{STATUS[result().status]}</Label>
      ) : (
        <Stack gap={8}>
          {() => {
            const spending = result().selected_spending;
            return spending ? (
              <Metric
                scale="lead"
                value={money(spending.total_minor, selection().currency)}
                caption={tr("共 %{total} 笔", { total: result().page.total })}
              />
            ) : (
              <Footnote>{tr("共 %{total} 项", { total: result().page.total })}</Footnote>
            );
          }}
          <ContinuousList
            items={rows()}
            keyExtractor={(row) =>
              row.type === "category"
                ? `category:${row.account}`
                : row.type === "holding"
                  ? JSON.stringify(["holding", row.id, row.name])
                  : JSON.stringify(["transaction", row.id, row.day, row.currency])
            }
            resource={props.query}
            testID="finance-list"
            estimatedItemSize={58}
          >
            {(row, index) => <Rows items={[item(row(), index())]} topHairline />}
          </ContinuousList>
        </Stack>
      )}
    </PageStack>
  );
}

export function FinanceBreakdownPage(
  props: PageProps & { feature: Extract<Feature, { route: "finance-breakdown" }> },
) {
  const query = useInfiniteQuery<NaviExtension.ReviewFinanceDetail>(
    ID,
    () => props.scope,
    (page) => ({
      type: "review-finance-detail",
      selection: props.feature.selection,
      kind: props.feature.kind,
      ...(props.feature.category ? { category: props.feature.category } : {}),
      page,
    }),
    () => props.active !== false,
    PAGE_SIZE,
    (value) => value.page,
  );
  return (
    <InfiniteContent
      query={query}
      render={(result) => <BreakdownRows {...props} result={result()} query={query} />}
    />
  );
}
