import type { ActionProps, ToolbarItem } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { emptyPortfolio } from "./categories";
import { tr } from "./i18n";

type Portfolio = NaviExtension.PortfolioSummary;
export const entryTools = [
  {
    label: tr("新建账户"),
    id: "tool-create-account",
    run: { type: "open-asset-tool", tool: "create-account" },
    icon: "plus",
  },
  {
    label: tr("导入账单"),
    id: "tool-statement-import",
    run: { type: "open-asset-tool", tool: "statement-import" },
    icon: "import",
  },
] as const;

const addWatch = {
  label: tr("添加自选"),
  id: "watchlist",
  icon: "plus",
  run: { type: "open-asset-tool", tool: "watchlist" },
} as const;

export function addTools(section: string): ToolbarItem {
  if (section === "watch") {
    return addWatch;
  }
  const buy = {
    label: tr("买入证券"),
    id: "tool-buy",
    icon: "chart",
    run: { type: "open-asset-tool", tool: "buy-security" },
  } as const;
  const debt = {
    label: tr("新增负债"),
    id: "tool-debt",
    icon: "card",
    run: { type: "open-asset-tool", tool: "create-debt" },
  } as const;
  const items = [entryTools[0], buy, addWatch, debt];
  const first = section === "holdings" ? buy : section === "debts" ? debt : entryTools[0];
  return {
    label: tr("新增资产"),
    icon: "plus",
    id: "asset-add",
    menu: [first, ...items.filter((item) => item !== first)],
  };
}

export function assetTools(
  data: Portfolio | undefined,
  convention?: ActionProps,
  ask?: ActionProps,
  search?: () => void,
): ToolbarItem {
  const hasAssets = data && !emptyPortfolio(data);
  const tools: ActionProps[] = [];
  if (search) {
    tools.push({ label: tr("搜索资产"), icon: "search", id: "search-assets", run: search });
  }
  if (hasAssets) {
    tools.push(
      {
        label: tr("转账"),
        id: "tool-transfer",
        icon: "send",
        run: { type: "open-asset-tool", tool: "transfer" },
      },
      entryTools[1],
      {
        label: tr("现金流预测"),
        id: "tool-forecast",
        icon: "chart",
        run: { type: "open-asset-tool", tool: "cash-flow" },
      },
    );
  } else if (!data?.watchlist.length) {
    tools.push(addWatch);
  }
  tools.push({
    label: tr("汇率"),
    id: "tool-exchange-rates",
    icon: "bank",
    run: { type: "open-asset-tool", tool: "exchange-rates" },
  });
  if (data?.holdings.total || data?.watchlist.length) {
    tools.push({
      label: tr("刷新行情"),
      id: "tool-refresh",
      icon: "chart",
      disabled: data.quote_refresh === "loading",
      run: { type: "open-asset-tool", tool: "refresh-quotes" },
    });
  }
  if (ask) {
    tools.push(ask);
  }
  if (convention) {
    tools.push(convention);
  }
  return { label: tr("更多资产工具"), id: "asset-tools", menu: tools };
}
