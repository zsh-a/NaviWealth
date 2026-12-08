import { formatNativeAmount, minorParts } from "naviwealth-sdk/assets/money";
import { ActionButton, ActionRow, Caption, Section, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { View } from "nsh";

export const PAGE_SIZE = 8;
export type Period = NaviExtension.AssetHistoryPeriod;
export const PERIODS: readonly { value: Period; label: string; shortLabel?: string }[] = [
  { value: "week", label: "近 7 天", shortLabel: "7天" },
  { value: "month", label: "近 30 天", shortLabel: "30天" },
  { value: "quarter", label: "近 90 天", shortLabel: "90天" },
  { value: "year-to-date", label: "今年以来", shortLabel: "今年" },
  { value: "year", label: "近 1 年", shortLabel: "1年" },
  { value: "all", label: "全部" },
];

export function money(amount: string | null): string {
  return amount === null ? "—" : formatNativeAmount(amount, "CNY");
}
export function change(amount: string): string {
  const { sign, decimal } = minorParts(amount);
  return `CNY ${BigInt(amount) > 0n ? "+" : sign}${decimal}`;
}
export function pointStatus(row: NaviExtension.PortfolioHistoryPoint): string {
  if (row.net_minor !== null) {
    return money(row.net_minor);
  }
  return row.status === "missing-fx"
    ? `缺少汇率：${row.missing_currencies.join("、")}`
    : "估值不完整";
}
export function chartValue(minor: string | null): number | null {
  if (minor === null) {
    return null;
  }
  const value = BigInt(minor);
  const limit = 100_000_000_000_000n;
  if (value < -limit || value > limit) {
    return null;
  }
  const amount = Number(value) / 100;
  return BigInt(Math.round(amount * 100)) === value ? amount : null;
}
export function Entry(): JSX.Element {
  return (
    <Section title="资产估算历史">
      <Caption text="按账本、持仓与当时已知汇率重新计算历史日期的净资产。" />
      <ActionRow label="查看资产估算历史" action="open-history" />
    </Section>
  );
}
export function Denied(): JSX.Element {
  return (
    <Section title="资产估算历史">
      <Caption text="请允许读取完整资产历史，才能查看长期估值及变化来源。" />
    </Section>
  );
}
export function Pager(props: {
  page: NaviExtension.Page<unknown>;
  prefix: string;
  noun: string;
  disabled?: boolean;
}): JSX.Element {
  return (
    <Stack gap={4}>
      <Caption
        text={
          (props.page.total === 0
            ? `共 0 ${props.noun}`
            : `第 ${props.page.offset + 1}–${props.page.offset + props.page.items.length} / 共 ${props.page.total} ${props.noun}`) +
          (props.disabled ? " · 上次结果" : "")
        }
      />
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 8 }}>
        <If when={props.page.offset > 0}>
          <ActionButton
            label={`上一页${props.noun}`}
            action={`${props.prefix}-prev`}
            payload={{ offset: Math.max(0, props.page.offset - props.page.limit) }}
            variant="ghost"
            disabled={props.disabled}
          />
        </If>
        <If when={props.page.offset + props.page.items.length < props.page.total}>
          <ActionButton
            label={`下一页${props.noun}`}
            action={`${props.prefix}-next`}
            payload={{ offset: props.page.offset + props.page.limit }}
            variant="ghost"
            disabled={props.disabled}
          />
        </If>
      </View>
    </Stack>
  );
}
