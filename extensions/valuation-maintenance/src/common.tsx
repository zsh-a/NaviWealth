import { formatMillionths } from "naviwealth-sdk/assets/money";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Choice,
  formatObservedTime,
  formatValuationSource,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";

export type SectionKind = "rates" | "closes" | "changes";
export type { SectionKind as Section };
export type Period = NaviExtension.HoldingPeriod;
export type RateCurrency = NaviExtension.ValuationRateCurrency;
export type AffectedItem = NonNullable<
  NaviExtension.ValuationRatesResult["affected"]
>["items"][number];
export const PAGE_SIZE = 8;
export const VERSION_PAGE_SIZE = 6;
export const PERIODS = ASSET_PERIODS;

export { formatObservedTime };

export function closeKey(key: NaviExtension.ValuationCloseKey): string {
  return JSON.stringify([key.market, key.symbol, key.currency, key.day]);
}

export function sourceLabel(source: string | null): string {
  return formatValuationSource(source);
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

/** Surface status only when actively loading or needing attention; ready stays quiet. */
export function statusNotice(status: NaviExtension.ValuationRateStatus | null): string | null {
  if (status === null || status.state === "ready") {
    return null;
  }
  switch (status.state) {
    case "loading":
      return "正在刷新…";
    case "empty":
      return "暂未获取到新记录";
    case "failed":
      return status.failed_at === null
        ? "刷新失败"
        : `刷新失败 · ${formatObservedTime(status.failed_at)}`;
  }
}

export function Denied(): JSX.Element {
  return (
    <Section title="估值维护">
      <Caption text="请在扩展权限中允许读取估值记录，才能查看汇率、收盘价版本和变动记录。" />
    </Section>
  );
}

export function Entry(): JSX.Element {
  return (
    <Section title="估值维护">
      <Caption text="查看实际保存的汇率、收盘价版本与估值来源；修改和刷新由原生流程处理。" />
      <ActionRow label="打开价格与汇率" action="open-valuation" />
    </Section>
  );
}

export function Sections(props: { security: string | null; section: SectionKind }): JSX.Element {
  const options: { value: SectionKind; label: string; shortLabel?: string }[] = [
    ...(props.security === null ? [{ value: "rates" as const, label: "汇率" }] : []),
    { value: "closes", label: "收盘价版本", shortLabel: "收盘价" },
    { value: "changes", label: "估值变动", shortLabel: "变动记录" },
  ];
  return (
    <Stack gap={6}>
      <Choice controlKey="section" label="维护内容" value={props.section} options={options} />
      <If when={props.security !== null}>
        <Caption text="仅显示当前持仓标的的记录。" />
      </If>
    </Stack>
  );
}
