import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-assets-portfolio",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "assets",
        },
        storage: {},
      },
      event: {
        type: "query-result",
        id: "portfolio",
        query: "portfolio",
        value: {
          day: "2026-12-05",
          currency: "CNY",
          net_minor: "9007199254773294",
          assets_minor: "9007199254783294",
          debt_minor: "10000",
          missing_currencies: ["USD"],
          accounts: {
            offset: 0,
            limit: 8,
            total: 9,
            items: [
              {
                id: "资产:银行",
                name: "银行",
                currency: "CNY",
                balance_minor: "9007199254740993",
                kind: "asset",
                archived: false,
                checked_day: "2026-12-05",
                fx_day: "2026-12-05",
                fx_source: "base",
              },
              {
                id: "资产/USD:海外账户",
                name: "海外账户",
                currency: "USD",
                balance_minor: "5000",
                kind: "asset",
                archived: false,
                checked_day: null,
                fx_day: null,
                fx_source: null,
              },
              {
                id: "资产:待核对",
                name: "待核对",
                currency: "CNY",
                balance_minor: null,
                kind: "asset",
                archived: false,
                checked_day: null,
                fx_day: "2026-12-05",
                fx_source: "base",
              },
              {
                id: "资产:已归档卡",
                name: "已归档卡",
                currency: "CNY",
                balance_minor: "1000",
                kind: "asset",
                archived: true,
                checked_day: "2026-12-01",
                fx_day: "2026-12-05",
                fx_source: "base",
              },
              {
                id: "资产:账户 1",
                name: "账户 1",
                currency: "CNY",
                balance_minor: "200",
                kind: "asset",
                archived: false,
                checked_day: null,
                fx_day: "2026-12-05",
                fx_source: "base",
              },
              {
                id: "资产:账户 2",
                name: "账户 2",
                currency: "CNY",
                balance_minor: "300",
                kind: "asset",
                archived: false,
                checked_day: null,
                fx_day: "2026-12-05",
                fx_source: "base",
              },
              {
                id: "资产:账户 3",
                name: "账户 3",
                currency: "CNY",
                balance_minor: "400",
                kind: "asset",
                archived: false,
                checked_day: null,
                fx_day: "2026-12-05",
                fx_source: "base",
              },
              {
                id: "资产:账户 4",
                name: "账户 4",
                currency: "CNY",
                balance_minor: "500",
                kind: "asset",
                archived: false,
                checked_day: null,
                fx_day: "2026-12-05",
                fx_source: "base",
              },
            ],
          },
          holdings: {
            offset: 0,
            limit: 8,
            total: 9,
            items: [
              {
                id: "fund-1",
                name: "基金 A",
                currency: "CNY",
                quantity_scaled: "1500000",
                cost_minor: "10000",
                value_minor: "12345",
                quote_day: "2026-12-04",
                price_scaled: "82300000",
                quote_source: "manual",
                basis: "quote",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: "2345",
              },
              {
                id: "fund-2",
                name: "基金 B",
                currency: "CNY",
                quantity_scaled: "2000000",
                cost_minor: "23456",
                value_minor: "23456",
                quote_day: null,
                price_scaled: null,
                quote_source: null,
                basis: "cost",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: null,
              },
              {
                id: "security-1",
                name: "持仓 1",
                currency: "CNY",
                quantity_scaled: "1000000",
                cost_minor: "500",
                value_minor: "500",
                quote_day: null,
                price_scaled: null,
                quote_source: null,
                basis: "cost",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: null,
              },
              {
                id: "security-2",
                name: "持仓 2",
                currency: "CNY",
                quantity_scaled: "1000000",
                cost_minor: "500",
                value_minor: "500",
                quote_day: null,
                price_scaled: null,
                quote_source: null,
                basis: "cost",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: null,
              },
              {
                id: "security-3",
                name: "持仓 3",
                currency: "CNY",
                quantity_scaled: "1000000",
                cost_minor: "500",
                value_minor: "500",
                quote_day: null,
                price_scaled: null,
                quote_source: null,
                basis: "cost",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: null,
              },
              {
                id: "security-4",
                name: "持仓 4",
                currency: "CNY",
                quantity_scaled: "1000000",
                cost_minor: "500",
                value_minor: "500",
                quote_day: null,
                price_scaled: null,
                quote_source: null,
                basis: "cost",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: null,
              },
              {
                id: "security-5",
                name: "持仓 5",
                currency: "CNY",
                quantity_scaled: "1000000",
                cost_minor: "500",
                value_minor: "500",
                quote_day: null,
                price_scaled: null,
                quote_source: null,
                basis: "cost",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: null,
              },
              {
                id: "security-6",
                name: "持仓 6",
                currency: "CNY",
                quantity_scaled: "1000000",
                cost_minor: "500",
                value_minor: "500",
                quote_day: null,
                price_scaled: null,
                quote_source: null,
                basis: "cost",
                fx_day: "2026-12-05",
                fx_source: "base",
                unrealized_minor: null,
              },
            ],
          },
          quote_refresh: "failed",
          comparison: null,
          archived_account_count: 1,
          closed_holding_count: 2,
          debts: {
            offset: 0,
            limit: 8,
            total: 1,
            items: [
              {
                id: "负债:信用卡",
                name: "信用卡",
                currency: "CNY",
                balance_minor: "10000",
                kind: "liability",
                archived: false,
                checked_day: "2026-12-04",
                fx_day: "2026-12-05",
                fx_source: "base",
              },
            ],
          },
          cash_subtotal: {
            minor: "9007199254743993",
            missing_currencies: ["USD"],
          },
          holdings_subtotal: {
            minor: "39301",
            missing_currencies: [],
          },
          debt_subtotal: {
            minor: "10000",
            missing_currencies: [],
          },
          has_values: true,
          unrealized: {
            minor: "2345",
            unavailable_count: 8,
          },
          allocation: {
            total_minor: "9007199254783294",
            debt_minor: "10000",
            excluded_currencies: ["USD"],
            negative_asset_accounts: 0,
            by_type: [
              {
                key: "bank",
                minor: "9007199254740993",
                share_tenths: 1000,
                member_count: 1,
              },
              {
                key: "holdings",
                minor: "39301",
                share_tenths: 0,
                member_count: 9,
              },
              {
                key: "unclassified-cash",
                minor: "3000",
                share_tenths: 0,
                member_count: 6,
              },
            ],
            by_currency: [
              {
                key: "CNY",
                minor: "9007199254783294",
                share_tenths: 1000,
                member_count: 16,
              },
            ],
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
                {
                  title: "价格刷新失败",
                  type: "card",
                  children: [
                    {
                      text: "仍使用已保存的价格（如有）。明细保留实际观测日期。",
                      type: "text",
                    },
                    {
                      label: "重试刷新价格",
                      action: "retry-portfolio-quotes",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "可折算净资产",
                  type: "card",
                  children: [
                    {
                      value: "CNY 90,071,992,547,732.94",
                      caption: "2026-12-05",
                      type: "metric",
                    },
                    {
                      items: [
                        {
                          title: "可折算资产合计",
                          value: "CNY 90,071,992,547,832.94",
                        },
                        {
                          title: "可折算负债合计",
                          value: "CNY 100.00",
                        },
                      ],
                      type: "list",
                    },
                    {
                      text: "缺少 USD 汇率，以上仅为可折算部分。明细保留原币金额。",
                      type: "text",
                    },
                    {
                      type: "button",
                      label: "查看 USD 汇率",
                      action: "missing-rate-usd",
                      payload: { currency: "USD" },
                    },
                    {
                      text: "没有报价的持仓按成本估值，明细标明估值依据。",
                      type: "text",
                    },
                    {
                      label: "查看资产估算历史",
                      action: "tool-asset-history",
                      type: "button",
                      payload: {
                        tool: "asset-history",
                      },
                    },
                  ],
                },
                {
                  title: "资产分布",
                  type: "card",
                  children: [
                    {
                      items: [
                        {
                          label: "银行账户",
                          value: 1000,
                          max: 1000,
                          display: "100.0% · CNY 90,071,992,547,409.93",
                        },
                        {
                          label: "持仓",
                          value: 0,
                          max: 1000,
                          display: "0.0% · CNY 393.01",
                        },
                        {
                          label: "资金账户",
                          value: 0,
                          max: 1000,
                          display: "0.0% · CNY 30.00",
                        },
                      ],
                      type: "bars",
                    },
                    {
                      text: "按估值汇率折算的正资产占比。",
                      type: "text",
                    },
                    {
                      text: "缺少 USD 汇率，相关资产未计入分布。",
                      type: "text",
                    },
                    {
                      text: "负债另计 CNY 100.00",
                      type: "text",
                    },
                    {
                      label: "查看资产分布",
                      action: "open-allocation",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "账户",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          items: [
                            {
                              title: "账户合计（可折算部分）",
                              value: "CNY 90,071,992,547,439.93",
                            },
                          ],
                          type: "list",
                        },
                        {
                          text: "缺少 USD 汇率；原币明细仍保留。",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "银行",
                          action: "account-0",
                          payload: {
                            id: "资产:银行",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "资产余额",
                              value: "CNY 90,071,992,547,409.93",
                              sub: "核对 2026-12-05",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "海外账户",
                          action: "account-1",
                          payload: {
                            id: "资产/USD:海外账户",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "资产余额",
                              value: "USD 50.00",
                              sub: "未核对 · 缺少汇率",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "待核对",
                          action: "account-2",
                          payload: {
                            id: "资产:待核对",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "资产余额",
                              value: "尚无确认余额",
                              sub: "未核对",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "已归档卡",
                          action: "account-3",
                          payload: {
                            id: "资产:已归档卡",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "资产余额",
                              value: "CNY 10.00",
                              sub: "已归档 · 核对 2026-12-01",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "账户 1",
                          action: "account-4",
                          payload: {
                            id: "资产:账户 1",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "资产余额",
                              value: "CNY 2.00",
                              sub: "未核对",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "账户 2",
                          action: "account-5",
                          payload: {
                            id: "资产:账户 2",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "资产余额",
                              value: "CNY 3.00",
                              sub: "未核对",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "账户 3",
                          action: "account-6",
                          payload: {
                            id: "资产:账户 3",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "资产余额",
                              value: "CNY 4.00",
                              sub: "未核对",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "账户 4",
                          action: "account-7",
                          payload: {
                            id: "资产:账户 4",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "资产余额",
                              value: "CNY 5.00",
                              sub: "未核对",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 个 / 共 9 个账户",
                          type: "text",
                        },
                        {
                          label: "下一页账户",
                          action: "accounts-next",
                          payload: {
                            offset: 8,
                          },
                          type: "button",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "持仓",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          items: [
                            {
                              title: "持仓合计",
                              value: "CNY 393.01",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          items: [
                            {
                              title: "已知未实现盈亏",
                              value: "CNY +23.45",
                            },
                          ],
                          type: "list",
                        },
                        {
                          text: "8 个持仓缺少可用报价或汇率，未计入盈亏。",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "基金 A",
                          action: "holding-0",
                          payload: {
                            id: "fund-1",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "市值",
                              value: "CNY 123.45",
                              sub: "数量 1.5 · 报价 2026-12-04 · manual",
                            },
                            {
                              title: "持仓成本",
                              value: "CNY 100.00",
                            },
                            {
                              title: "未实现盈亏",
                              value: "CNY +23.45",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "基金 B",
                          action: "holding-1",
                          payload: {
                            id: "fund-2",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "成本估值",
                              value: "CNY 234.56",
                              sub: "数量 2 · 暂无报价",
                            },
                            {
                              title: "持仓成本",
                              value: "CNY 234.56",
                            },
                            {
                              title: "未实现盈亏",
                              value: "—",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "持仓 1",
                          action: "holding-2",
                          payload: {
                            id: "security-1",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "成本估值",
                              value: "CNY 5.00",
                              sub: "数量 1 · 暂无报价",
                            },
                            {
                              title: "持仓成本",
                              value: "CNY 5.00",
                            },
                            {
                              title: "未实现盈亏",
                              value: "—",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "持仓 2",
                          action: "holding-3",
                          payload: {
                            id: "security-2",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "成本估值",
                              value: "CNY 5.00",
                              sub: "数量 1 · 暂无报价",
                            },
                            {
                              title: "持仓成本",
                              value: "CNY 5.00",
                            },
                            {
                              title: "未实现盈亏",
                              value: "—",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "持仓 3",
                          action: "holding-4",
                          payload: {
                            id: "security-3",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "成本估值",
                              value: "CNY 5.00",
                              sub: "数量 1 · 暂无报价",
                            },
                            {
                              title: "持仓成本",
                              value: "CNY 5.00",
                            },
                            {
                              title: "未实现盈亏",
                              value: "—",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "持仓 4",
                          action: "holding-5",
                          payload: {
                            id: "security-4",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "成本估值",
                              value: "CNY 5.00",
                              sub: "数量 1 · 暂无报价",
                            },
                            {
                              title: "持仓成本",
                              value: "CNY 5.00",
                            },
                            {
                              title: "未实现盈亏",
                              value: "—",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "持仓 5",
                          action: "holding-6",
                          payload: {
                            id: "security-5",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "成本估值",
                              value: "CNY 5.00",
                              sub: "数量 1 · 暂无报价",
                            },
                            {
                              title: "持仓成本",
                              value: "CNY 5.00",
                            },
                            {
                              title: "未实现盈亏",
                              value: "—",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "持仓 6",
                          action: "holding-7",
                          payload: {
                            id: "security-6",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "成本估值",
                              value: "CNY 5.00",
                              sub: "数量 1 · 暂无报价",
                            },
                            {
                              title: "持仓成本",
                              value: "CNY 5.00",
                            },
                            {
                              title: "未实现盈亏",
                              value: "—",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 个 / 共 9 个持仓",
                          type: "text",
                        },
                        {
                          label: "下一页持仓",
                          action: "holdings-next",
                          payload: {
                            offset: 8,
                          },
                          type: "button",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "负债",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          items: [
                            {
                              title: "负债合计",
                              value: "CNY 100.00",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "信用卡",
                          action: "debt-0",
                          payload: {
                            id: "负债:信用卡",
                          },
                          type: "button",
                        },
                        {
                          items: [
                            {
                              title: "负债余额",
                              value: "CNY 100.00",
                              sub: "核对 2026-12-04",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–1 个 / 共 1 个负债",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "资产维护",
                  type: "card",
                  children: [
                    {
                      label: "新增记录",
                      action: "tool-new-entry",
                      payload: {
                        tool: "new-entry",
                      },
                      type: "button",
                    },
                    {
                      label: "导入账单",
                      action: "tool-statement-import",
                      payload: {
                        tool: "statement-import",
                      },
                      type: "button",
                    },
                    {
                      label: "已归档账户（1）",
                      action: "tool-archived-accounts",
                      payload: {
                        tool: "archived-accounts",
                      },
                      type: "button",
                    },
                    {
                      label: "清仓记录（2）",
                      action: "tool-closed-holdings",
                      payload: {
                        tool: "closed-holdings",
                      },
                      type: "button",
                    },
                    {
                      label: "价格与汇率",
                      action: "tool-prices-and-rates",
                      payload: {
                        tool: "prices-and-rates",
                      },
                      type: "button",
                    },
                    {
                      label: "净值快照",
                      action: "tool-asset-snapshots",
                      payload: {
                        tool: "asset-snapshots",
                      },
                      type: "button",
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
  {
    id: "action-retry-portfolio-quotes",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: { type: "tab", tab: "assets" },
        storage: {},
      },
      event: { type: "action", id: "retry-portfolio-quotes" },
      expected: {
        effect: { type: "command", command: { type: "retry-portfolio-quotes" } },
      },
    },
  },
]);
