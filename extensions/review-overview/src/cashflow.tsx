// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { chartMinor, money, short } from "./format";
import { monthBack } from "./selection";

type Complete = Extract<NaviExtension.ReviewCashFlow, { status: "complete" }>;
type Bucket = NaviExtension.ReviewCashFlowBucket;
type Chart = { columns: NaviExtension.FlowNode[][]; links: NaviExtension.FlowLink[] };

function chart(flow: Complete): Chart | null {
  const total = chartMinor(flow.total_minor);
  if (total === null || total === 0) {
    return null;
  }
  const sources = [...flow.sources];
  if (flow.drawn_minor !== "0") {
    sources.push({ label: "动用结余", minor: flow.drawn_minor, count: 1 });
  }
  const uses = [...flow.uses];
  if (flow.buys_minor !== "0") {
    uses.push({ label: "买入持仓", minor: flow.buys_minor, count: 1 });
  }
  if (flow.kept_minor !== "0") {
    uses.push({ label: "留存", minor: flow.kept_minor, count: 1 });
  }
  const nodes = (buckets: Bucket[], prefix: string): NaviExtension.FlowNode[] =>
    buckets.map((item, i) => ({
      key: `${prefix}-${i}`,
      label: short(item.label, 40),
      value: Number(item.minor),
    }));
  // Every positive bucket is bounded by the host-validated total; no lossy
  // conversion can reach the chart after the total's exact bound check.
  const left = nodes(sources, "source");
  const right = nodes(uses, "use");
  const middle = [{ key: "month", label: "本月", value: total }];
  const links = [
    ...left.map((node) => ({ from: node.key, to: "month", value: node.value })),
    ...right.map((node) => ({ from: "month", to: node.key, value: node.value })),
  ];
  return { columns: [left, middle, right], links };
}

function bucketRows(
  buckets: Bucket[],
  currency: NaviExtension.CurrencyCode,
): { title: string; sub?: string; value: string }[] {
  return buckets.map((item) => ({
    title: item.label,
    ...(item.count > 1 ? { sub: `${item.count} 类归并` } : {}),
    value: money(item.minor, currency),
  }));
}

export function CashFlow({
  summary,
  today,
}: {
  summary: NaviExtension.ReviewSummary;
  today: string;
}): JSX.Element {
  const flow = summary.finance?.cash_flow ?? null;
  const currency = summary.selection.currency;
  if (summary.selection.period !== "month") {
    return (
      <card title="资金流向">
        <text text="按所选周结束日期所在的月份查看资金流。" />
        <button
          label="查看本周所属月份资金流"
          action="show-month-flow"
          payload={{ back: monthBack(today, summary.current.to) }}
        />
      </card>
    );
  }
  if (flow?.status !== "complete") {
    return (
      <card title="资金流向">
        <text
          text={
            flow?.status === "empty"
              ? "本月没有可归入资金流向的收支或买入。"
              : "本月资金流向暂不可用。"
          }
        />
      </card>
    );
  }
  const geometry = chart(flow);
  const sourceRows = bucketRows(flow.sources, currency);
  if (flow.drawn_minor !== "0") {
    sourceRows.push({ title: "动用结余", value: money(flow.drawn_minor, currency) });
  }
  const useRows = bucketRows(flow.uses, currency);
  if (flow.buys_minor !== "0") {
    useRows.push({ title: "买入持仓", value: money(flow.buys_minor, currency) });
  }
  if (flow.kept_minor !== "0") {
    useRows.push({ title: "留存", value: money(flow.kept_minor, currency) });
  }
  return (
    <card title="资金流向">
      <metric value={money(flow.total_minor, currency)} caption="资金流向总额" />
      <text
        text={`收入 ${money(flow.source_minor, currency)} · 动用结余 ${money(flow.drawn_minor, currency)}`}
      />
      {geometry ? (
        <sankey
          label="本月资金流向"
          unit={currency}
          currency={currency}
          columns={geometry.columns}
          links={geometry.links}
        />
      ) : (
        <text text="金额超出图形精确范围，以下保留完整金额。" />
      )}
      <text text={`来源（${flow.source_count} 个分类）`} />
      <list items={sourceRows} />
      <text text={`用途（${flow.use_count} 个分类）`} />
      <list items={useRows} />
      <text text="来自已确认的收支及持仓买入，转账不计入。归并项包含其全部金额。" />
    </card>
  );
}
