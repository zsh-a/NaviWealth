import { formatMillionths } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

export type Section = "rates" | "closes" | "changes";
export type Period = NaviExtension.HoldingPeriod;
export type RateCurrency = NaviExtension.ValuationRateCurrency;
export const PAGE_SIZE = 8;
export const VERSION_PAGE_SIZE = 6;
export const PERIODS: readonly { value: Period; label: string }[] = [
  { value: "week", label: "近 7 天" },
  { value: "month", label: "近 30 天" },
  { value: "quarter", label: "近 90 天" },
  { value: "year-to-date", label: "今年以来" },
  { value: "year", label: "近 1 年" },
  { value: "all", label: "全部" },
];

export function sourceLabel(source: string | null): string {
  switch (source) {
    case "manual":
      return "手动录入";
    case "manual_retracted":
      return "手动记录已撤回";
    case "tencent":
      return "腾讯行情";
    default:
      return source ?? "来源未记录";
  }
}
const MARKETS: Partial<Record<string, string>> = {
  cn_a: "A 股",
  hk_stock: "港股",
  us_stock: "美股",
};
export function marketLabel(market: string): string {
  return MARKETS[market] ?? market;
}
export function price(minor: string, currency: string | null): string {
  const value = formatMillionths(minor, true);
  return currency === null ? `${value}（币种未记录）` : `${currency} ${value}`;
}
export function refreshSupported(period: Period): boolean {
  return period !== "week" && period !== "month";
}
export function statusText(status: NaviExtension.ValuationRateStatus | null): string {
  if (status === null) {
    return "暂无刷新状态。";
  }
  switch (status.state) {
    case "loading":
      return "正在加载…";
    case "ready":
      return "记录已就绪。";
    case "empty":
      return "未返回可用记录。";
    case "failed":
      return status.failed_at === null ? "加载失败。" : `加载失败 · ${status.failed_at}`;
  }
}

export function Denied(): JSX.Element {
  return (
    <card title="估值维护">
      <text text="请在扩展权限中允许读取估值记录，才能查看汇率、收盘价版本和变动记录。" />
    </card>
  );
}
export function Entry(): JSX.Element {
  return (
    <card title="估值维护">
      <text text="查看实际保存的汇率、收盘价版本与估值来源；修改和刷新由原生流程处理。" />
      <button label="打开价格与汇率" action="open-valuation" />
    </card>
  );
}
export function Sections({
  security,
  section,
}: {
  security: string | null;
  section: Section;
}): JSX.Element {
  const options: { value: Section; label: string }[] = [
    ...(security === null ? [{ value: "rates" as const, label: "汇率" }] : []),
    { value: "closes", label: "收盘价版本" },
    { value: "changes", label: "估值变动" },
  ];
  return (
    <card title="维护范围">
      {security !== null && <text text="仅呈现当前持仓标的的记录。" />}
      <control
        control={{
          key: "section",
          label: "维护内容",
          binding: "state",
          value: section,
          spec: { type: "chips", options },
        }}
      />
    </card>
  );
}
export function NativeDetail({
  label = "打开原生价格与汇率",
}: {
  label?: string;
} = {}): JSX.Element {
  return <button label={label} action="native-detail" />;
}
export function Pager({
  page,
  prefix,
  noun,
  label,
}: {
  page: NaviExtension.Page<unknown>;
  prefix: string;
  noun: string;
  label: string;
}): JSX.Element {
  return (
    <stack>
      <text
        text={
          page.total === 0
            ? `共 0 ${noun}`
            : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} ${noun}`
        }
      />
      {page.offset > 0 && (
        <button
          label={`上一页${label}`}
          action={`${prefix}-prev`}
          payload={{ offset: Math.max(0, page.offset - page.limit) }}
        />
      )}
      {page.offset + page.items.length < page.total && (
        <button
          label={`下一页${label}`}
          action={`${prefix}-next`}
          payload={{ offset: page.offset + page.limit }}
        />
      )}
    </stack>
  );
}
