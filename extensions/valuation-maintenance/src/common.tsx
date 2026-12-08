import { formatMillionths } from "naviwealth-sdk/assets/money";
import { ActionButton, Caption, Card, Choice, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";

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
    <Card title="估值维护">
      <Caption text="请在扩展权限中允许读取估值记录，才能查看汇率、收盘价版本和变动记录。" />
    </Card>
  );
}
export function Entry(): JSX.Element {
  return (
    <Card title="估值维护">
      <Caption text="查看实际保存的汇率、收盘价版本与估值来源；修改和刷新由原生流程处理。" />
      <ActionButton label="打开价格与汇率" action="open-valuation" />
    </Card>
  );
}
export function Sections(props: { security: string | null; section: Section }): JSX.Element {
  const options: { value: Section; label: string }[] = [
    ...(props.security === null ? [{ value: "rates" as const, label: "汇率" }] : []),
    { value: "closes", label: "收盘价版本" },
    { value: "changes", label: "估值变动" },
  ];
  return (
    <Card title="维护范围">
      <If when={props.security !== null}>
        <Caption text="仅呈现当前持仓标的的记录。" />
      </If>
      <Choice controlKey="section" label="维护内容" value={props.section} options={options} />
    </Card>
  );
}
export function Pager(props: {
  page: NaviExtension.Page<unknown>;
  prefix: string;
  noun: string;
  label: string;
  disabled?: boolean;
}): JSX.Element {
  return (
    <Stack>
      <Caption
        text={
          (props.page.total === 0
            ? `共 0 ${props.noun}`
            : `第 ${props.page.offset + 1}–${props.page.offset + props.page.items.length} / 共 ${props.page.total} ${props.noun}`) +
          (props.disabled ? " · 上次结果" : "")
        }
      />
      <If when={props.page.offset > 0}>
        <ActionButton
          label={`上一页${props.label}`}
          action={`${props.prefix}-prev`}
          payload={{ offset: Math.max(0, props.page.offset - props.page.limit) }}
          disabled={props.disabled}
        />
      </If>
      <If when={props.page.offset + props.page.items.length < props.page.total}>
        <ActionButton
          label={`下一页${props.label}`}
          action={`${props.prefix}-next`}
          payload={{ offset: props.page.offset + props.page.limit }}
          disabled={props.disabled}
        />
      </If>
    </Stack>
  );
}
