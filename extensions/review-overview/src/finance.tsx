// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { Budget } from "./budget";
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
        {net.status === "missing-rates" &&
          net.currencies
            .filter((currency) => currency !== "CNY")
            .map((currency) => (
              <button
                label={`查看 ${currency} 汇率`}
                action={`open-fx-${currency.toLowerCase()}`}
              />
            ))}
      </card>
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
    <card title="净资产变化（CNY）">
      <metric value={signedMoney(net.change_minor, "CNY")} />
      <text text={`${money(net.start_minor, "CNY")} → ${money(net.end_minor, "CNY")}`} />
      <text text={`经济变化 ${economic.total}`} />
      <list items={economic.rows} />
      <button label="查看各原币种普通收入记录" action="net-income-records" />
      <button label="查看各原币种支出记录" action="open-spending-records" />
      <button label="查看投资收益明细" action="open-investment" />
      <text text={`账务调整 ${bookkeeping.total}`} />
      <list items={bookkeeping.rows} />
      <text text="期初录入与余额调整是账务变化，不是投资收益。" />
      <button label="查看期初录入明细" action="open-openings" />
      <button label="查看余额调整明细" action="open-adjustments" />
      <button label="查看净资产趋势" action="open-trend" />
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
  const rows = flow.categories.slice(0, 3);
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
      {rows.length > 0 && <text text="这里显示分类净额；全部分类区分无记录与记录净额为零。" />}
      {flow.category_count > rows.length && (
        <text text={`已列 ${rows.length} / ${flow.category_count} 类`} />
      )}
      <button
        label={actionPrefix === "spend" ? "查看全部支出分类" : "查看全部收入分类"}
        action={actionPrefix === "spend" ? "open-spending-categories" : "open-income-categories"}
      />
      {actionPrefix === "spend" && flow.current_records > 0 && (
        <button label="查看本期支出记录" action="open-spending" />
      )}
      {actionPrefix === "income" && (
        <button label="查看普通收入记录" action="open-income-records" />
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
      {summary.selection.period === "month" && currency === "CNY" && <Budget summary={summary} />}
      <CategoryFlow
        title="已记录收入"
        actionPrefix="income"
        flow={finance.income}
        currency={currency}
      />
      <CashFlow summary={summary} today={today} />
      <NetWorth net={finance.net_worth} />
    </stack>
  );
}
