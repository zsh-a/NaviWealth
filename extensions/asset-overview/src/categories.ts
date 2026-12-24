import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";

type Portfolio = NaviExtension.PortfolioSummary;
export function emptyPortfolio(data: Portfolio): boolean {
  return !data.has_values && !data.accounts.total && !data.holdings.total && !data.debts.total;
}

export function categories(data: Portfolio | undefined) {
  const items = [
    ...(data && (data.holdings.total || data.closed_holding_count)
      ? [{ value: "holdings", label: tr("持仓") }]
      : []),
    ...(data && (data.accounts.total || data.archived_account_count)
      ? [{ value: "accounts", label: tr("账户") }]
      : []),
    ...(data?.watchlist?.length ? [{ value: "watch", label: tr("自选") }] : []),
    ...(data?.debts.total ? [{ value: "debts", label: tr("负债") }] : []),
  ];
  const active = data && (data.holdings.total || data.accounts.total || data.debts.total);
  return active && items.length > 1 ? [{ value: "all", label: tr("全部") }, ...items] : items;
}
