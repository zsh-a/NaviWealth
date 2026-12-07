import { effect, signal } from "nsh";
import { today, useQuery } from "../../native-sdk/runtime";
import { chartMinor, flowAmount, money, short, signedMoney, span } from "./format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import {
  type Feature,
  type FinanceKind,
  monthBack,
  periodLabel,
  type Selection,
} from "./selection";
import { Action, Bars, Figure, Flow, Label, Pager, Panel, Resource, Row, Rows, Stack } from "./ui";

type Currency = NaviExtension.CurrencyCode;
type FinanceTarget = NaviExtension.ReviewFinanceTarget;
const PAGE_SIZE = 8;

function Budget(props: { summary: NaviExtension.ReviewSummary; open: () => void }) {
  const { finance, selection, current } = props.summary;
  if (!finance || finance.budget_minor === null) {
    return (
      <Panel title="月预算">
        <Label>尚未设置月预算。</Label>
        <Action label="设置月预算" id="open-budget" onPress={props.open} />
      </Panel>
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
    <Panel title="月预算">
      <Figure value={money(finance.budget_minor, "CNY")} />
      <Bars items={[{ label: "预算使用", value: geometry, max: 10000, display: `${pct}%` }]} />
      {selection.back === 0 && (
        <Label small muted>
          第 {elapsed}/{days} 天 · 日历节奏参考 {money(pace.toString(), "CNY")}
        </Label>
      )}
      <Label>
        {diff < 0n ? "已超预算" : "预算剩余"} {money((diff < 0n ? -diff : diff).toString(), "CNY")}
      </Label>
      <Action label="修改月预算" id="open-budget" onPress={props.open} />
    </Panel>
  );
}

function NetWorth(props: {
  net: NaviExtension.ReviewNetWorth;
  breakdown: (kind: FinanceKind) => void;
  utility: (target: FinanceTarget) => void;
}) {
  const net = props.net;
  if (net.status !== "complete") {
    return (
      <Panel title="净资产变化（CNY）">
        <Label>
          {net.status === "missing-rates"
            ? `缺少汇率：${net.currencies.join("、")}`
            : net.status === "no-records"
              ? "没有足够的资产记录。"
              : "当前区间无法估值。"}
        </Label>
        {net.status === "missing-rates" &&
          net.currencies
            .filter((currency): currency is "USD" | "HKD" => currency !== "CNY")
            .map((currency) => (
              <Action
                label={`查看 ${currency} 汇率`}
                id={`open-fx-${currency.toLowerCase()}`}
                onPress={() => props.utility({ type: "exchange-rate", currency })}
              />
            ))}
      </Panel>
    );
  }
  const c = net.contributions;
  const group = (rows: [string, string][]) => ({
    total: signedMoney(rows.reduce((sum, [, minor]) => sum + BigInt(minor), 0n).toString(), "CNY"),
    rows: rows.map(([title, minor]) => ({ title, value: signedMoney(minor, "CNY") })),
  });
  const economic = group([
    ["收入", c.income_minor],
    ["支出", c.spending_minor],
    ["投资收益", c.investment_minor],
    ["汇率", c.exchange_minor],
  ]);
  const bookkeeping = group([
    ["期初录入", c.openings_minor],
    ["余额调整", c.adjustments_minor],
  ]);
  return (
    <Panel title="净资产变化（CNY）">
      <Figure value={signedMoney(net.change_minor, "CNY")} large />
      <Label>
        {money(net.start_minor, "CNY")} → {money(net.end_minor, "CNY")}
      </Label>
      <Label>经济变化 {economic.total}</Label>
      <Rows items={economic.rows} />
      <Action
        label="查看各原币种普通收入记录"
        id="net-income-records"
        onPress={() => props.breakdown("income-records")}
      />
      <Action
        label="查看各原币种支出记录"
        id="open-spending-records"
        onPress={() => props.breakdown("spending-records")}
      />
      <Action
        label="查看投资收益明细"
        id="open-investment"
        onPress={() => props.breakdown("investment")}
      />
      <Label>账务调整 {bookkeeping.total}</Label>
      <Rows items={bookkeeping.rows} />
      <Label small muted>
        期初录入与余额调整是账务变化，不是投资收益。
      </Label>
      <Action
        label="查看期初录入明细"
        id="open-openings"
        onPress={() => props.breakdown("openings")}
      />
      <Action
        label="查看余额调整明细"
        id="open-adjustments"
        onPress={() => props.breakdown("adjustments")}
      />
      <Action
        label="查看净资产趋势"
        id="open-trend"
        onPress={() => props.utility({ type: "trend" })}
      />
    </Panel>
  );
}

function CategoryFlow(props: {
  title: string;
  spending: boolean;
  flow: NaviExtension.ReviewFlow;
  currency: Currency;
  breakdown: (kind: FinanceKind) => void;
  utility: (target: FinanceTarget) => void;
}) {
  const { flow, currency } = props;
  const rows = flow.categories.slice(0, 3);
  const pairs = rows.flatMap((row) => [
    { label: `${short(row.name, 100)} · 本期`, minor: row.current_minor },
    { label: `${short(row.name, 100)} · 前期`, minor: row.previous_minor },
  ]);
  const values = pairs.map((pair) => chartMinor(pair.minor));
  const safe = values.every((value): value is number => value !== null);
  const max = Math.max(0, ...values.map((value) => Math.abs(value ?? 0)));
  return (
    <Panel title={props.title}>
      <Figure value={flowAmount(flow.current_minor, flow.current_records, currency)} />
      <Label>
        前期 {flowAmount(flow.previous_minor, flow.previous_records, currency)} · 本期{" "}
        {flow.current_records} 笔 / 前期 {flow.previous_records} 笔
      </Label>
      {safe && max > 0 && (
        <Bars
          items={pairs.map((pair, i) => ({
            label: pair.label,
            value: values[i],
            max,
            display: money(pair.minor, currency),
          }))}
        />
      )}
      {safe && max > 0 && pairs.some((pair) => pair.minor.startsWith("-")) && (
        <Label small muted>
          条形长度表示绝对值；负号保留退款或冲回净额。
        </Label>
      )}
      {!safe && <Label>金额超出图形精确范围，以下保留完整金额。</Label>}
      {rows.length > 0 && (
        <Rows
          items={rows.map((row) => ({
            title: row.name,
            value: money(row.current_minor, currency),
            sub: `前期 ${money(row.previous_minor, currency)}`,
          }))}
        />
      )}
      {rows.length > 0 && (
        <Label small muted>
          这里显示分类净额；全部分类区分无记录与记录净额为零。
        </Label>
      )}
      {flow.category_count > rows.length && (
        <Label small muted>
          已列 {rows.length} / {flow.category_count} 类
        </Label>
      )}
      <Action
        label={props.spending ? "查看全部支出分类" : "查看全部收入分类"}
        id={props.spending ? "open-spending-categories" : "open-income-categories"}
        onPress={() =>
          props.breakdown(props.spending ? "spending-categories" : "income-categories")
        }
      />
      {props.spending ? (
        flow.current_records > 0 && (
          <Action
            label="查看本期支出记录"
            id="open-spending"
            onPress={() => props.utility({ type: "spending" })}
          />
        )
      ) : (
        <Action
          label="查看普通收入记录"
          id="open-income-records"
          onPress={() => props.breakdown("income-records")}
        />
      )}
    </Panel>
  );
}

function CashFlow(props: {
  summary: NaviExtension.ReviewSummary;
  today: string;
  onSelection: (selection: Selection) => void;
}) {
  const summary = props.summary;
  const flow = summary.finance?.cash_flow ?? null;
  const currency = summary.selection.currency;
  if (summary.selection.period !== "month") {
    return (
      <Panel title="资金流向">
        <Label>按所选周结束日期所在的月份查看资金流。</Label>
        <Action
          label="查看本周所属月份资金流"
          id="show-month-flow"
          onPress={() =>
            props.onSelection({
              ...summary.selection,
              period: "month",
              back: monthBack(props.today, summary.current.to),
            })
          }
        />
      </Panel>
    );
  }
  if (flow?.status !== "complete") {
    return (
      <Panel title="资金流向">
        <Label>
          {flow?.status === "empty"
            ? "本月没有可归入资金流向的收支或买入。"
            : "本月资金流向暂不可用。"}
        </Label>
      </Panel>
    );
  }
  const sources = [...flow.sources],
    uses = [...flow.uses];
  if (flow.drawn_minor !== "0") {
    sources.push({ label: "动用结余", minor: flow.drawn_minor, count: 1 });
  }
  if (flow.buys_minor !== "0") {
    uses.push({ label: "买入持仓", minor: flow.buys_minor, count: 1 });
  }
  if (flow.kept_minor !== "0") {
    uses.push({ label: "留存", minor: flow.kept_minor, count: 1 });
  }
  const total = chartMinor(flow.total_minor);
  const sourceRows = sources.map((row) => ({
    title: row.label,
    value: money(row.minor, currency),
    sub: row.count > 1 ? `${row.count} 类归并` : undefined,
  }));
  const useRows = uses.map((row) => ({
    title: row.label,
    value: money(row.minor, currency),
    sub: row.count > 1 ? `${row.count} 类归并` : undefined,
  }));
  // Only bounded exact positive minor values feed numeric geometry.
  const geometry =
    total !== null && total > 0
      ? {
          rows: [
            ...sources.map((row) => ({ label: row.label, value: Number(row.minor) })),
            { label: "本月", value: total },
            ...uses.map((row) => ({ label: row.label, value: Number(row.minor) })),
          ],
          links: [
            ...sources.map((row, i) => ({
              source: i,
              target: sources.length,
              value: Number(row.minor),
            })),
            ...uses.map((row, i) => ({
              source: sources.length,
              target: sources.length + 1 + i,
              value: Number(row.minor),
            })),
          ],
        }
      : null;
  return (
    <Panel title="资金流向">
      <Figure value={money(flow.total_minor, currency)} caption="资金流向总额" />
      <Label>
        收入 {money(flow.source_minor, currency)} · 动用结余 {money(flow.drawn_minor, currency)}
      </Label>
      {geometry ? <Flow {...geometry} /> : <Label>金额超出图形精确范围，以下保留完整金额。</Label>}
      <Label>来源（{flow.source_count} 个分类）</Label>
      <Rows items={sourceRows} />
      <Label>用途（{flow.use_count} 个分类）</Label>
      <Rows items={useRows} />
      <Label small muted>
        来自已确认的收支及持仓买入，转账不计入。归并项包含其全部金额。
      </Label>
    </Panel>
  );
}

export function FinancePage(props: PageProps) {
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
  );
  const breakdown = (kind: FinanceKind) =>
    openPage(props.run, "finance-breakdown", selection(), { kind });
  const utility = (target: FinanceTarget) =>
    props.run({ type: "open-review-finance", selection: selection(), target });
  return (
    <Stack>
      <Period selection={selection()} summary={query.data()} onChange={selection.set} />
      <Resource {...query}>
        {(summary) => {
          const finance = summary.finance;
          if (!finance) {
            return <Label>当前没有获得财务汇总。</Label>;
          }
          return (
            <Stack>
              <Label small muted>
                对比期间：{span(summary.previous)}
              </Label>
              <CategoryFlow
                title="已记录支出"
                spending
                flow={finance.spending}
                currency={summary.selection.currency}
                breakdown={breakdown}
                utility={utility}
              />
              {summary.selection.period === "month" && summary.selection.currency === "CNY" && (
                <Budget summary={summary} open={() => utility({ type: "budget" })} />
              )}
              <CategoryFlow
                title="已记录收入"
                spending={false}
                flow={finance.income}
                currency={summary.selection.currency}
                breakdown={breakdown}
                utility={utility}
              />
              {day() && <CashFlow summary={summary} today={day()} onSelection={selection.set} />}
              <NetWorth net={finance.net_worth} breakdown={breakdown} utility={utility} />
            </Stack>
          );
        }}
      </Resource>
    </Stack>
  );
}

const LABELS: Record<FinanceKind, string> = {
  "spending-categories": "支出分类",
  "income-categories": "收入分类",
  investment: "投资收益明细",
  openings: "期初录入明细",
  adjustments: "余额调整明细",
  "income-records": "收入记录",
  "spending-records": "支出记录",
};
const STATUS = {
  "no-records": "所选期间没有相应记录。",
  "missing-rates": "缺少汇率，无法计算完整分解。返回财务详情查看汇率入口。",
  unavailable: "当前区间暂无法计算这项分解。",
  complete: "所选期间没有相应记录。",
};

function BreakdownRows(
  props: PageProps & {
    result: NaviExtension.ReviewFinanceDetail;
    onOffset: (offset: number) => void;
  },
) {
  const { result } = props,
    { page, kind, selection } = result;
  const rowAction = (row: NaviExtension.ReviewFinanceDetailRow): (() => void) | undefined => {
    if (row.type === "category" && kind === "spending-categories" && row.current_present) {
      return () => props.run({ type: "open-review-category", selection, category: row.account });
    }
    if (row.type === "holding" && row.id !== null) {
      const id = row.id;
      return () =>
        props.run({ type: "open-review-finance", selection, target: { type: "holding", id } });
    }
    if (
      row.type === "transaction" &&
      (kind === "income-records" ||
        kind === "spending-records" ||
        kind === "openings" ||
        kind === "adjustments")
    ) {
      return () =>
        props.run({
          type: "open-review-finance",
          selection,
          target: { type: "transaction", kind, id: row.id, day: row.day, currency: row.currency },
        });
    }
    return undefined;
  };
  return (
    <Panel title={LABELS[kind]}>
      <Label>
        {periodLabel(selection)} · {span(result.current)}
      </Label>
      {kind === "spending-categories" || kind === "income-categories" ? (
        <Stack gap={4}>
          <Label small muted>
            金额币种 {selection.currency} · 对比期间 {span(result.previous)}
          </Label>
          <Label small muted>
            — 表示该期没有记录；0.00 是实际记录净额为零。
          </Label>
        </Stack>
      ) : (
        <Label small muted>
          {kind === "income-records"
            ? "各原币种普通收入记录（不含投资）；不是折算为 CNY 的净资产贡献。"
            : kind === "spending-records"
              ? "各原币种普通支出记录（不含投资）；不是折算为 CNY 的净资产贡献。"
              : "净资产贡献 · CNY 折算金额。"}
        </Label>
      )}
      {result.status !== "complete" || page.items.length === 0 ? (
        <Label>{STATUS[result.status]}</Label>
      ) : (
        <Stack>
          {page.items.map((row, i) => {
            const onPress = rowAction(row);
            const details =
              row.type === "category"
                ? {
                    title: row.name,
                    value: row.current_present ? money(row.current_minor, selection.currency) : "—",
                    subtitle: `前期 ${row.previous_present ? money(row.previous_minor, selection.currency) : "—"}`,
                    id: `category-spend-${i}`,
                    actionLabel: `查看分类 · ${short(row.name, 52)}`,
                  }
                : row.type === "holding"
                  ? {
                      title: row.name,
                      value: signedMoney(row.minor, "CNY"),
                      subtitle: row.id === null ? "没有可打开的持仓对象" : undefined,
                      id: `open-holding-${i}`,
                      actionLabel: `查看持仓 · ${short(row.name, 52)}`,
                    }
                  : {
                      title: row.title,
                      value: signedMoney(row.minor, row.currency),
                      subtitle: row.day,
                      id: `open-transaction-${i}`,
                      actionLabel: `查看记录 · ${short(row.title, 46)}`,
                    };
            return (
              <Stack gap={0}>
                <Row title={details.title} value={details.value} subtitle={details.subtitle} />
                {onPress && (
                  <Action label={details.actionLabel} id={details.id} onPress={onPress} />
                )}
              </Stack>
            );
          })}
          <Pager
            offset={page.offset}
            count={page.items.length}
            limit={page.limit}
            total={page.total}
            noun="项"
            id="finance"
            onChange={props.onOffset}
          />
        </Stack>
      )}
    </Panel>
  );
}

export function FinanceBreakdownPage(
  props: PageProps & { feature: Extract<Feature, { route: "finance-breakdown" }> },
) {
  const offset = signal(0);
  const query = useQuery<NaviExtension.ReviewFinanceDetail>(
    ID,
    () => props.scope,
    () => ({
      type: "review-finance-detail",
      selection: props.feature.selection,
      kind: props.feature.kind,
      page: { offset: offset(), limit: PAGE_SIZE },
    }),
    () => props.active !== false,
  );
  effect(() => {
    const page = query.data()?.page;
    if (page && !query.loading() && page.offset > 0 && page.offset >= page.total) {
      offset.set(Math.max(0, Math.floor((page.total - 1) / PAGE_SIZE) * PAGE_SIZE));
    }
  });
  return (
    <Resource {...query}>
      {(result) => <BreakdownRows {...props} result={result} onOffset={offset.set} />}
    </Resource>
  );
}
