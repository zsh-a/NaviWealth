import { formatNativeAmount, minorParts } from "naviwealth-sdk/assets/money";
import { ActionButton, Caption, Card, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";

export const PAGE_SIZE = 8;
export type Period = NaviExtension.AssetHistoryPeriod;
export const PERIODS: readonly { value: Period; label: string }[] = [
  { value: "week", label: "近 7 天" },
  { value: "month", label: "近 30 天" },
  { value: "quarter", label: "近 90 天" },
  { value: "year-to-date", label: "今年以来" },
  { value: "year", label: "近 1 年" },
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
    <Card title="资产估算历史">
      <Caption text="按账本、持仓与当时已知汇率重新计算历史日期的净资产。" />
      <ActionButton label="查看资产估算历史" action="open-history" />
    </Card>
  );
}
export function Denied(): JSX.Element {
  return (
    <Card title="资产估算历史">
      <Caption text="请允许读取完整资产历史，才能查看长期估值及变化来源。" />
    </Card>
  );
}
export function Pager(props: {
  page: NaviExtension.Page<unknown>;
  prefix: string;
  noun: string;
}): JSX.Element {
  return () => {
    const { page, prefix, noun } = props;
    const { offset, limit, items, total } = page;
    return (
      <Stack>
        <Caption
          text={
            total === 0
              ? `共 0 ${noun}`
              : `第 ${offset + 1}–${offset + items.length} / 共 ${total} ${noun}`
          }
        />
        {offset > 0 && (
          <ActionButton
            label={`上一页${noun}`}
            action={`${prefix}-prev`}
            payload={{ offset: Math.max(0, offset - limit) }}
          />
        )}
        {offset + items.length < total && (
          <ActionButton
            label={`下一页${noun}`}
            action={`${prefix}-next`}
            payload={{ offset: offset + limit }}
          />
        )}
      </Stack>
    );
  };
}
