// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { flowAmount, money, signedMoney, span } from "./format";

type Props = {
  finance: NaviExtension.ReviewFinance;
  currency: NaviExtension.CurrencyCode;
  previous: NaviExtension.ReviewSpan;
};

function Flow({
  title,
  flow,
  currency,
}: {
  title: string;
  flow: NaviExtension.ReviewFlow;
  currency: NaviExtension.CurrencyCode;
}): JSX.Element {
  const current = flowAmount(flow.current_minor, flow.current_records, currency);
  const previous = flowAmount(flow.previous_minor, flow.previous_records, currency);
  const rows = flow.categories.slice(0, 6).map((category) => ({
    title: category.name,
    value: money(category.current_minor, currency),
    sub: `前期 ${money(category.previous_minor, currency)}`,
  }));
  return (
    <stack>
      <metric value={current} caption={title} />
      <text
        text={`前期 ${previous} · 本期 ${flow.current_records} 笔 / 前期 ${flow.previous_records} 笔`}
      />
      {rows.length > 0 && <list items={rows} />}
      {flow.category_count > rows.length && (
        <text text={`已列 ${rows.length} / ${flow.category_count} 类，完整分类见财务详情。`} />
      )}
    </stack>
  );
}

function NetWorth({ net }: { net: NaviExtension.ReviewNetWorth }): JSX.Element {
  if (net.status !== "complete") {
    const reason =
      net.status === "missing-rates"
        ? `缺少汇率：${net.currencies.join("、")}`
        : net.status === "no-records"
          ? "没有足够的资产记录。"
          : "当前区间无法估值。";
    return <text text={`净资产变化：${reason}`} />;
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
    <stack>
      <metric value={signedMoney(net.change_minor, "CNY")} caption="净资产变化（CNY）" />
      <text text={`${money(net.start_minor, "CNY")} → ${money(net.end_minor, "CNY")}`} />
      {components.length > 0 && (
        <list
          items={components.map(([title, minor]) => ({ title, value: signedMoney(minor, "CNY") }))}
        />
      )}
    </stack>
  );
}

export function Finance({ finance, currency, previous }: Props): JSX.Element {
  return (
    <card title="财务">
      <text text={`对比期间：${span(previous)}`} />
      <Flow title="已记录支出" flow={finance.spending} currency={currency} />
      {finance.budget_minor !== null && (
        <text text={`月预算 ${money(finance.budget_minor, "CNY")}`} />
      )}
      <Flow title="已记录收入" flow={finance.income} currency={currency} />
      <NetWorth net={finance.net_worth} />
      <button label="查看财务详情" action="open-finance" />
    </card>
  );
}
