import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-allocation-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "allocation",
          params: {},
        },
        storage: {},
        state: {
          "allocation-dimension": "type",
          "allocation-key": "bank",
          "allocation-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "allocation",
        query: "portfolio-allocation",
        value: {
          day: "2026-12-05",
          allocation: {
            total_minor: "100000",
            debt_minor: "0",
            excluded_currencies: [],
            negative_asset_accounts: 0,
            by_type: [
              {
                key: "bank",
                minor: "60000",
                share_tenths: 600,
                member_count: 6,
              },
              {
                key: "holdings",
                minor: "40000",
                share_tenths: 400,
                member_count: 1,
              },
            ],
            by_currency: [
              {
                key: "CNY",
                minor: "82000",
                share_tenths: 820,
                member_count: 6,
              },
              {
                key: "HKD",
                minor: "18000",
                share_tenths: 180,
                member_count: 1,
              },
            ],
          },
          dimension: "type",
          key: "bank",
          members: {
            offset: 0,
            limit: 5,
            total: 6,
            items: [
              {
                id: "资产/HKD:港币银行",
                kind: "account",
                name: "港币银行",
                currency: "HKD",
                native_minor: "20000",
                cny_minor: "18000",
                at_cost: false,
              },
              {
                id: "资产:Bank 0",
                kind: "account",
                name: "银行 0",
                currency: "CNY",
                native_minor: "12000",
                cny_minor: "12000",
                at_cost: false,
              },
              {
                id: "资产:Bank 1",
                kind: "account",
                name: "银行 1",
                currency: "CNY",
                native_minor: "10000",
                cny_minor: "10000",
                at_cost: false,
              },
              {
                id: "资产:Bank 2",
                kind: "account",
                name: "银行 2",
                currency: "CNY",
                native_minor: "8000",
                cny_minor: "8000",
                at_cost: false,
              },
              {
                id: "资产:Bank 3",
                kind: "account",
                name: "银行 3",
                currency: "CNY",
                native_minor: "7000",
                cny_minor: "7000",
                at_cost: false,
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
                  title: "资产分布",
                  type: "section",
                  children: [
                    {
                      text: "2026-12-05",
                      type: "text",
                    },
                    {
                      type: "figure",
                      label: "可折算正资产",
                      value: "CNY 1,000.00",
                      scale: "lead",
                    },
                    {
                      type: "segments",
                      options: [
                        {
                          label: "按类型",
                          action: "allocation-type",
                          selected: true,
                        },
                        {
                          label: "按币种",
                          action: "allocation-currency",
                          selected: false,
                        },
                      ],
                    },
                    {
                      text: "当前按资产类型",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          label: "银行账户",
                          value: 600,
                          max: 1000,
                          display: "60.0% · CNY 600.00",
                        },
                        {
                          label: "持仓",
                          value: 400,
                          max: 1000,
                          display: "40.0% · CNY 400.00",
                        },
                      ],
                      type: "bars",
                    },
                    {
                      label: "已选 · 银行账户 · 60.0%",
                      action: "allocation-slice-0",
                      payload: {
                        key: "bank",
                      },
                      type: "action-row",
                    },
                    {
                      label: "查看 · 持仓 · 40.0%",
                      action: "allocation-slice-1",
                      payload: {
                        key: "holdings",
                      },
                      type: "action-row",
                    },
                    {
                      label: "全部分组",
                      action: "allocation-all",
                      type: "action-row",
                    },
                    {
                      text: "只计算正资产占比；金额为实际估值，不包含负债或负余额。",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "资产在哪里",
                  type: "section",
                  children: [
                    {
                      label: "本页成员及其余资产",
                      currency: "CNY",
                      unit: "CNY",
                      columns: [
                        [
                          {
                            key: "slice",
                            label: "银行账户",
                            value: 60000,
                          },
                        ],
                        [
                          {
                            key: "member-0",
                            label: "港币银行",
                            value: 18000,
                          },
                          {
                            key: "member-1",
                            label: "银行 0",
                            value: 12000,
                          },
                          {
                            key: "member-2",
                            label: "银行 1",
                            value: 10000,
                          },
                          {
                            key: "member-3",
                            label: "银行 2",
                            value: 8000,
                          },
                          {
                            key: "member-4",
                            label: "银行 3",
                            value: 7000,
                          },
                          {
                            key: "other",
                            label: "其余 1 项",
                            value: 5000,
                          },
                        ],
                      ],
                      links: [
                        {
                          from: "slice",
                          to: "member-0",
                          value: 18000,
                        },
                        {
                          from: "slice",
                          to: "member-1",
                          value: 12000,
                        },
                        {
                          from: "slice",
                          to: "member-2",
                          value: 10000,
                        },
                        {
                          from: "slice",
                          to: "member-3",
                          value: 8000,
                        },
                        {
                          from: "slice",
                          to: "member-4",
                          value: 7000,
                        },
                        {
                          from: "slice",
                          to: "other",
                          value: 5000,
                        },
                      ],
                      type: "sankey",
                    },
                    {
                      text: "显示本页成员，其余成员合并为一项。下方可逐页查看。",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "银行账户",
                  type: "section",
                  children: [
                    {
                      text: "60.0% · CNY 600.00",
                      type: "text",
                    },
                    {
                      text: "第 1–5 个 / 共 6 个成员",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "港币银行",
                          action: "allocation-account-0",
                          payload: {
                            id: "资产/HKD:港币银行",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "账户余额",
                              value: "HKD 200.00",
                            },
                            {
                              title: "折算 CNY",
                              value: "CNY 180.00",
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
                          label: "银行 0",
                          action: "allocation-account-1",
                          payload: {
                            id: "资产:Bank 0",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "账户余额",
                              value: "CNY 120.00",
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
                          label: "银行 1",
                          action: "allocation-account-2",
                          payload: {
                            id: "资产:Bank 1",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "账户余额",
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
                          label: "银行 2",
                          action: "allocation-account-3",
                          payload: {
                            id: "资产:Bank 2",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "账户余额",
                              value: "CNY 80.00",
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
                          label: "银行 3",
                          action: "allocation-account-4",
                          payload: {
                            id: "资产:Bank 3",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "账户余额",
                              value: "CNY 70.00",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      label: "下一页成员",
                      action: "allocation-next",
                      payload: {
                        offset: 5,
                      },
                      type: "action-button",
                      variant: "ghost",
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
