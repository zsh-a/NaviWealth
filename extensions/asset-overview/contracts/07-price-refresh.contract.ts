import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "open-missing-usd-rate",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: { today: "2026-12-05", scope: { type: "tab", tab: "assets" }, storage: {} },
      event: { type: "action", id: "missing-rate-usd", payload: { currency: "USD" } },
      expected: {
        effect: {
          type: "command",
          command: { type: "open-missing-portfolio-rate", currency: "USD" },
        },
      },
    },
  },
  {
    id: "view-portfolio-price-refresh-loading",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: { type: "tab", tab: "assets" },
        storage: {},
      },
      event: {
        type: "query-result",
        id: "portfolio",
        query: "portfolio",
        value: {
          day: "2026-12-05",
          currency: "CNY",
          net_minor: "100",
          assets_minor: "100",
          debt_minor: "0",
          missing_currencies: [],
          has_values: true,
          accounts: { offset: 0, limit: 8, total: 0, items: [] },
          holdings: {
            offset: 0,
            limit: 8,
            total: 1,
            items: [
              {
                id: "fund",
                name: "基金",
                currency: "CNY",
                quantity_scaled: "1000000",
                cost_minor: "100",
                value_minor: "100",
                quote_day: "2026-12-04",
                price_scaled: "1000000",
                quote_source: "tencent",
                basis: "quote",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: "0",
              },
            ],
          },
          debts: { offset: 0, limit: 8, total: 0, items: [] },
          cash_subtotal: { minor: null, missing_currencies: [] },
          holdings_subtotal: { minor: "100", missing_currencies: [] },
          debt_subtotal: { minor: null, missing_currencies: [] },
          unrealized: { minor: "0", unavailable_count: 0 },
          allocation: {
            total_minor: "100",
            debt_minor: "0",
            excluded_currencies: [],
            negative_asset_accounts: 0,
            by_type: [{ key: "holdings", minor: "100", share_tenths: 1000, member_count: 1 }],
            by_currency: [{ key: "CNY", minor: "100", share_tenths: 1000, member_count: 1 }],
          },
          archived_account_count: 0,
          closed_holding_count: 0,
          quote_refresh: "loading",
          comparison: {
            from: "2026-11-05",
            to: "2026-12-05",
            start_minor: "100",
            end_minor: "100",
            change_minor: "0",
          },
        },
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "stack",
              children: [
                { type: "text", text: "正在刷新价格…" },
                {
                  type: "card",
                  title: "净资产",
                  children: [
                    { type: "metric", value: "CNY 1.00", caption: "2026-12-05" },
                    {
                      type: "list",
                      items: [
                        { title: "资产合计", value: "CNY 1.00" },
                        { title: "负债合计", value: "CNY 0.00" },
                      ],
                    },
                    { type: "text", text: "较 2026-11-05：CNY 0.00" },
                    { type: "text", text: "没有报价的持仓按成本估值，明细标明估值依据。" },
                    {
                      type: "button",
                      label: "查看资产估算历史",
                      action: "tool-asset-history",
                      payload: { tool: "asset-history" },
                    },
                  ],
                },
                {
                  type: "card",
                  title: "资产分布",
                  children: [
                    {
                      type: "bars",
                      items: [
                        { label: "持仓", value: 1000, max: 1000, display: "100.0% · CNY 1.00" },
                      ],
                    },
                    { type: "text", text: "按估值汇率折算的正资产占比。" },
                    { type: "button", label: "查看资产分布", action: "open-allocation" },
                  ],
                },
                {
                  type: "card",
                  title: "账户",
                  children: [
                    {
                      type: "stack",
                      children: [{ type: "list", items: [{ title: "账户合计", value: "—" }] }],
                    },
                    { type: "text", text: "暂无账户。" },
                  ],
                },
                {
                  type: "card",
                  title: "持仓",
                  children: [
                    {
                      type: "stack",
                      children: [
                        { type: "list", items: [{ title: "持仓合计", value: "CNY 1.00" }] },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        { type: "list", items: [{ title: "未实现盈亏", value: "CNY 0.00" }] },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "基金",
                          action: "holding-0",
                          payload: { id: "fund" },
                        },
                        {
                          type: "list",
                          items: [
                            {
                              title: "市值",
                              sub: "数量 1 · 报价 2026-12-04 · tencent",
                              value: "CNY 1.00",
                            },
                            { title: "持仓成本", value: "CNY 1.00" },
                            { title: "未实现盈亏", value: "CNY 0.00" },
                          ],
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [{ type: "text", text: "第 1–1 个 / 共 1 个持仓" }],
                    },
                  ],
                },
                {
                  type: "card",
                  title: "负债",
                  children: [
                    {
                      type: "stack",
                      children: [{ type: "list", items: [{ title: "负债合计", value: "—" }] }],
                    },
                    { type: "text", text: "暂无负债。" },
                  ],
                },
                {
                  type: "card",
                  title: "资产维护",
                  children: [
                    {
                      type: "button",
                      label: "新增记录",
                      action: "tool-new-entry",
                      payload: { tool: "new-entry" },
                    },
                    {
                      type: "button",
                      label: "导入账单",
                      action: "tool-statement-import",
                      payload: { tool: "statement-import" },
                    },
                    {
                      type: "button",
                      label: "价格与汇率",
                      action: "tool-prices-and-rates",
                      payload: { tool: "prices-and-rates" },
                    },
                    {
                      type: "button",
                      label: "净值快照",
                      action: "tool-asset-snapshots",
                      payload: { tool: "asset-snapshots" },
                    },
                  ],
                },
              ],
            },
          },
        ],
      },
    },
  },
]);
