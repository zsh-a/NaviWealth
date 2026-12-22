import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  formatObservedTime,
  formatValuationSource,
  Section,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { tr } from "./i18n";

export type Period = NaviExtension.HoldingPeriod;
export type RateCurrency = NaviExtension.ValuationRateCurrency;
export type AffectedItem = NonNullable<
  NaviExtension.ValuationRatesResult["affected"]
>["items"][number];
export const PAGE_SIZE = 8;
export const PERIODS = ASSET_PERIODS;

export function sourceLabel(source: string | null): string {
  return formatValuationSource(source);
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
      return tr("正在刷新…");
    case "empty":
      return tr("暂未获取到新记录");
    case "failed":
      return status.failed_at === null
        ? tr("刷新失败")
        : tr("刷新失败 · %{v}", { v: formatObservedTime(status.failed_at) });
  }
}

export function Entry(): JSX.Element {
  return (
    <Section title={tr("汇率")}>
      <Caption text={tr("查看实际保存的汇率；修改和刷新由原生流程处理。")} />
      <ActionRow
        label={tr("打开汇率")}
        id="open-valuation"
        run={{ type: "open-page", route: "valuation", params: { currency: "" } }}
      />
    </Section>
  );
}
