// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { CashFlow } from "./cashflow";
import { chartMinor, flowAmount, money, short, signedMoney, span } from "./format";

type Props = {
  finance: NaviExtension.ReviewFinance;
  currency: NaviExtension.CurrencyCode;
  previous: NaviExtension.ReviewSpan;
};

function compare(flow: NaviExtension.ReviewFlow, currency: NaviExtension.CurrencyCode): string {
  const previous = flowAmount(flow.previous_minor, flow.previous_records, currency);
  return `前期 ${previous} · 本期 ${flow.current_records} 笔 / 前期 ${flow.previous_records} 笔`;
}

function netReason(net: Exclude<NaviExtension.ReviewNetWorth, { status: "complete" }>): string {
  return net.status === "missing-rates"
    ? `缺少汇率：${net.currencies.join("、")}`
    : net.status === "no-records"
      ? "没有足够的资产记录。"
      : "当前区间无法估值。";
}

function NetWorth({ net }: { net: NaviExtension.ReviewNetWorth }): JSX.Element {
  if (net.status !== "complete") {
    return (
      <card title="净资产变化（CNY）">
        <text text={netReason(net)} />
      </card>
    );
  }
  const c = net.contributions;
  const components = [
    ["收入", c.income_minor],
    ["支出", c.spending_minor],
    ["投资收益", c.investment_minor],
    ["期初录入", c.openings_minor],
    ["余额调整", c.adjustments_minor],
    ["汇率", c.exchange_minor],
  ].filter(([, minor]) => minor !== "0");
  return (
    <card title="净资产变化（CNY）">
      <metric value={signedMoney(net.change_minor, "CNY")} />
      <text text={`${money(net.start_minor, "CNY")} → ${money(net.end_minor, "CNY")}`} />
      {components.length > 0 && (
        <list
          items={components.map(([title, minor]) => ({ title, value: signedMoney(minor, "CNY") }))}
        />
      )}
    </card>
  );
}

function CategoryFlow({
  title,
  actionPrefix,
  flow,
  currency,
}: {
  title: string;
  actionPrefix: string;
  flow: NaviExtension.ReviewFlow;
  currency: NaviExtension.CurrencyCode;
}): JSX.Element {
  const rows = flow.categories.slice(0, 6);
  const pairs = rows.flatMap((row) => [
    { label: `${short(row.name, 100)} · 本期`, minor: row.current_minor },
    { label: `${short(row.name, 100)} · 前期`, minor: row.previous_minor },
  ]);
  const values = pairs.map((p) => chartMinor(p.minor));
  const safe = values.every((v) => v !== null);
  const max = Math.max(0, ...values.map((v) => v ?? 0));
  const bars =
    safe && max > 0
      ? pairs.map((p, i) => ({
          label: p.label,
          value: values[i],
          max,
          display: money(p.minor, currency),
        }))
      : null;
  return (
    <card title={title}>
      <metric value={flowAmount(flow.current_minor, flow.current_records, currency)} />
      <text text={compare(flow, currency)} />
      {bars && <bars items={bars} />}
      {bars && pairs.some((pair) => pair.minor.startsWith("-")) && (
        <text text="条形长度表示绝对值；负号保留退款或冲回净额。" />
      )}
      {!safe && <text text="金额超出图形精确范围，以下保留完整金额。" />}
      {rows.length > 0 && (
        <list
          items={rows.map((row) => ({
            title: row.name,
            value: money(row.current_minor, currency),
            sub: `前期 ${money(row.previous_minor, currency)}`,
          }))}
        />
      )}
      {rows.map(
        (row, index) =>
          actionPrefix === "spend" &&
          row.current_minor !== "0" && (
            <button
              label={`查看分类 · ${short(row.name, 52)}`}
              action={`category-${actionPrefix}-${index}`}
              payload={{ account: row.account }}
            />
          ),
      )}
      {flow.category_count > rows.length && (
        <text text={`已列 ${rows.length} / ${flow.category_count} 类，完整分类见原生财务。`} />
      )}
    </card>
  );
}

export function Finance({ finance, currency, previous }: Props): JSX.Element {
  return (
    <card title="财务">
      <text text={`对比期间：${span(previous)}`} />
      <list
        items={[
          {
            title: "已记录支出",
            value: flowAmount(
              finance.spending.current_minor,
              finance.spending.current_records,
              currency,
            ),
            sub: compare(finance.spending, currency),
          },
          {
            title: "已记录收入",
            value: flowAmount(
              finance.income.current_minor,
              finance.income.current_records,
              currency,
            ),
            sub: compare(finance.income, currency),
          },
        ]}
      />
      {finance.budget_minor !== null && (
        <text text={`月预算 ${money(finance.budget_minor, "CNY")}`} />
      )}
      {finance.net_worth.status !== "complete" && (
        <text text={`净资产变化：${netReason(finance.net_worth)}`} />
      )}
      <button label="查看财务详情" action="open-finance" />
    </card>
  );
}

export function FinanceDetail({
  summary,
  today,
}: {
  summary: NaviExtension.ReviewSummary;
  today: string;
}): JSX.Element {
  const finance = summary.finance;
  const currency = summary.selection.currency;
  if (!finance) {
    return <text text="当前没有获得财务汇总。" />;
  }
  return (
    <stack>
      <text text={`对比期间：${span(summary.previous)}`} />
      <CategoryFlow
        title="已记录支出"
        actionPrefix="spend"
        flow={finance.spending}
        currency={currency}
      />
      {finance.budget_minor !== null && (
        <text text={`月预算 ${money(finance.budget_minor, "CNY")}`} />
      )}
      <CategoryFlow
        title="已记录收入"
        actionPrefix="income"
        flow={finance.income}
        currency={currency}
      />
      <CashFlow summary={summary} today={today} />
      <NetWorth net={finance.net_worth} />
      <button label="打开原生财务 · 完整分类与预算" action="open-native" />
    </stack>
  );
}
