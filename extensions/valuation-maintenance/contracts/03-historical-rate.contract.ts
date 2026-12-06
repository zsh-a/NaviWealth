import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-historical-rate-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "historical-rate",
          params: {
            currency: "USD",
            from: "2026-08-15",
            to: "2026-08-30",
          },
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "historical-rates",
          query: {
            type: "historical-rates",
            page: {
              offset: 0,
              limit: 8,
            },
          },
        },
        state: {
          "scope-key": '["historical-rate","USD","2026-08-15","2026-08-30"]',
          "historical-rate-offset": 0,
        },
      },
    },
  },
  {
    id: "view-historical-rate-usd-august",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "historical-rate",
          params: {
            currency: "USD",
            from: "2026-08-15",
            to: "2026-08-30",
          },
        },
        storage: {},
        state: {
          "scope-key": '["historical-rate","USD","2026-08-15","2026-08-30"]',
          "historical-rate-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "historical-rates",
        query: "historical-rates",
        value: {
          currency: "USD",
          from: "2026-08-15",
          to: "2026-08-30",
          opening: null,
          missing: {
            from: "2026-08-15",
            to: "2026-08-20",
          },
          rates: {
            offset: 0,
            limit: 8,
            total: 2,
            items: [
              {
                day: "2026-08-28",
                rate_scaled: "7173456",
                source: "frankfurter:ecb",
              },
              {
                day: "2026-08-21",
                rate_scaled: "7181234",
                source: "manual",
              },
            ],
          },
          next: null,
          status: {
            state: "loading",
            failed_at: null,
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
                  title: "USD → CNY",
                  type: "card",
                  children: [
                    {
                      text: "2026-08-15 — 2026-08-30",
                      type: "text",
                    },
                    {
                      text: "缺少汇率 · 2026-08-15 — 2026-08-20",
                      type: "text",
                    },
                    {
                      text: "历史刷新：正在加载…",
                      type: "text",
                    },
                    {
                      label: "手动补录汇率",
                      action: "edit-historical-rate",
                      payload: {
                        day: "2026-08-15",
                      },
                      type: "button",
                    },
                  ],
                },
                {
                  title: "区间内实际汇率记录",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-08-28 · frankfurter:ecb",
                          type: "text",
                        },
                        {
                          text: "7.173456",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-08-28 汇率",
                          action: "edit-historical-rate-0",
                          payload: {
                            day: "2026-08-28",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-08-21 · 手动录入",
                          type: "text",
                        },
                        {
                          text: "7.181234",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-08-21 汇率",
                          action: "edit-historical-rate-1",
                          payload: {
                            day: "2026-08-21",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–2 / 共 2 个汇率",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  label: "打开原生历史汇率",
                  action: "native-detail",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-historical-rate-usd-november",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "historical-rate",
          params: {
            currency: "USD",
            from: "2026-11-15",
            to: "2026-11-30",
          },
        },
        storage: {},
        state: {
          "scope-key": '["historical-rate","USD","2026-11-15","2026-11-30"]',
          "historical-rate-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "historical-rates",
        query: "historical-rates",
        value: {
          currency: "USD",
          from: "2026-11-15",
          to: "2026-11-30",
          opening: {
            day: "2026-11-13",
            rate_scaled: "7145678",
            source: "frankfurter:ecb",
          },
          missing: null,
          rates: {
            offset: 0,
            limit: 8,
            total: 11,
            items: [
              {
                day: "2026-11-30",
                rate_scaled: "7100000",
                source: "manual",
              },
              {
                day: "2026-11-27",
                rate_scaled: "7103123",
                source: "frankfurter:ecb",
              },
              {
                day: "2026-11-26",
                rate_scaled: "7106246",
                source: "frankfurter:ecb",
              },
              {
                day: "2026-11-25",
                rate_scaled: "7109369",
                source: "frankfurter:ecb",
              },
              {
                day: "2026-11-24",
                rate_scaled: "7112492",
                source: "frankfurter:ecb",
              },
              {
                day: "2026-11-23",
                rate_scaled: "7115615",
                source: "frankfurter:ecb",
              },
              {
                day: "2026-11-20",
                rate_scaled: "7118738",
                source: "frankfurter:ecb",
              },
              {
                day: "2026-11-19",
                rate_scaled: "7121861",
                source: "frankfurter:ecb",
              },
            ],
          },
          next: null,
          status: {
            state: "ready",
            failed_at: null,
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
                  title: "USD → CNY",
                  type: "card",
                  children: [
                    {
                      text: "2026-11-15 — 2026-11-30",
                      type: "text",
                    },
                    {
                      text: "历史刷新：记录已就绪。",
                      type: "text",
                    },
                    {
                      label: "手动补录汇率",
                      action: "edit-historical-rate",
                      payload: {
                        day: "2026-11-15",
                      },
                      type: "button",
                    },
                    {
                      label: "重试获取",
                      action: "retry-historical-rate",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "期初汇率",
                  type: "card",
                  children: [
                    {
                      value: "7.145678",
                      caption: "2026-11-13",
                      type: "metric",
                    },
                    {
                      text: "frankfurter:ecb",
                      type: "text",
                    },
                    {
                      text: "区间开始前最近一次留存，作为期初汇率。",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "区间内实际汇率记录",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-30 · 手动录入",
                          type: "text",
                        },
                        {
                          text: "7.1",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-30 汇率",
                          action: "edit-historical-rate-0",
                          payload: {
                            day: "2026-11-30",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-27 · frankfurter:ecb",
                          type: "text",
                        },
                        {
                          text: "7.103123",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-27 汇率",
                          action: "edit-historical-rate-1",
                          payload: {
                            day: "2026-11-27",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-26 · frankfurter:ecb",
                          type: "text",
                        },
                        {
                          text: "7.106246",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-26 汇率",
                          action: "edit-historical-rate-2",
                          payload: {
                            day: "2026-11-26",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-25 · frankfurter:ecb",
                          type: "text",
                        },
                        {
                          text: "7.109369",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-25 汇率",
                          action: "edit-historical-rate-3",
                          payload: {
                            day: "2026-11-25",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-24 · frankfurter:ecb",
                          type: "text",
                        },
                        {
                          text: "7.112492",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-24 汇率",
                          action: "edit-historical-rate-4",
                          payload: {
                            day: "2026-11-24",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-23 · frankfurter:ecb",
                          type: "text",
                        },
                        {
                          text: "7.115615",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-23 汇率",
                          action: "edit-historical-rate-5",
                          payload: {
                            day: "2026-11-23",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-20 · frankfurter:ecb",
                          type: "text",
                        },
                        {
                          text: "7.118738",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-20 汇率",
                          action: "edit-historical-rate-6",
                          payload: {
                            day: "2026-11-20",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-19 · frankfurter:ecb",
                          type: "text",
                        },
                        {
                          text: "7.121861",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-19 汇率",
                          action: "edit-historical-rate-7",
                          payload: {
                            day: "2026-11-19",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 / 共 11 个汇率",
                          type: "text",
                        },
                        {
                          label: "下一页汇率",
                          action: "historical-rates-next",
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
                  label: "打开原生历史汇率",
                  action: "native-detail",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-historical-rate-hkd-january",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "historical-rate",
          params: {
            currency: "HKD",
            from: "2025-01-01",
            to: "2025-01-15",
          },
        },
        storage: {},
        state: {
          "scope-key": '["historical-rate","HKD","2025-01-01","2025-01-15"]',
          "historical-rate-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "historical-rates",
        query: "historical-rates",
        value: {
          currency: "HKD",
          from: "2025-01-01",
          to: "2025-01-15",
          opening: null,
          missing: {
            from: "2025-01-01",
            to: "2025-01-15",
          },
          rates: {
            offset: 0,
            limit: 8,
            total: 0,
            items: [],
          },
          next: {
            day: "2025-01-20",
            rate_scaled: "934567",
            source: "frankfurter:ecb",
          },
          status: {
            state: "empty",
            failed_at: null,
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
                  title: "HKD → CNY",
                  type: "card",
                  children: [
                    {
                      text: "2025-01-01 — 2025-01-15",
                      type: "text",
                    },
                    {
                      text: "缺少汇率 · 2025-01-01 — 2025-01-15",
                      type: "text",
                    },
                    {
                      text: "历史刷新：未返回可用记录。",
                      type: "text",
                    },
                    {
                      label: "手动补录汇率",
                      action: "edit-historical-rate",
                      payload: {
                        day: "2025-01-01",
                      },
                      type: "button",
                    },
                    {
                      label: "重试获取",
                      action: "retry-historical-rate",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "区间内实际汇率记录",
                  type: "card",
                  children: [
                    {
                      text: "区间内暂无可用汇率。",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "共 0 个汇率",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "下一条汇率记录",
                  type: "card",
                  children: [
                    {
                      value: "0.934567",
                      caption: "2025-01-20",
                      type: "metric",
                    },
                    {
                      text: "frankfurter:ecb",
                      type: "text",
                    },
                    {
                      text: "区间结束后的第一条留存，仅作参考，不用于区间估值。",
                      type: "text",
                    },
                  ],
                },
                {
                  label: "打开原生历史汇率",
                  action: "native-detail",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-historical-rate-next",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "historical-rate",
          params: {
            currency: "USD",
            from: "2026-11-15",
            to: "2026-11-30",
          },
        },
        storage: {},
        state: {
          "scope-key": '["historical-rate","USD","2026-11-15","2026-11-30"]',
          "historical-rate-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "historical-rates-next",
        payload: {
          offset: 8,
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "historical-rates",
          query: {
            type: "historical-rates",
            page: {
              offset: 8,
              limit: 8,
            },
          },
        },
        state: {
          "scope-key": '["historical-rate","USD","2026-11-15","2026-11-30"]',
          "historical-rate-offset": 8,
        },
      },
    },
  },
  {
    id: "view-historical-rate-edit",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "historical-rate",
          params: {
            currency: "USD",
            from: "2026-08-15",
            to: "2026-08-30",
          },
        },
        storage: {},
        state: {
          "scope-key": '["historical-rate","USD","2026-08-15","2026-08-30"]',
          "historical-rate-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "edit-historical-rate",
        payload: {
          day: "2026-08-15",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "valuation-action",
            target: {
              type: "edit-historical-rate",
              day: "2026-08-15",
            },
          },
        },
      },
    },
  },
  {
    id: "view-historical-rate-retry",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "historical-rate",
          params: {
            currency: "HKD",
            from: "2025-01-01",
            to: "2025-01-15",
          },
        },
        storage: {},
        state: {
          "scope-key": '["historical-rate","HKD","2025-01-01","2025-01-15"]',
          "historical-rate-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "retry-historical-rate",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "valuation-action",
            target: {
              type: "retry-historical-rate",
            },
          },
        },
      },
    },
  },
  {
    id: "view-historical-rate-native-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "historical-rate",
          params: {
            currency: "USD",
            from: "2026-11-15",
            to: "2026-11-30",
          },
        },
        storage: {},
        state: {
          "scope-key": '["historical-rate","USD","2026-11-15","2026-11-30"]',
          "historical-rate-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "native-detail",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "valuation-action",
            target: {
              type: "native-detail",
            },
          },
        },
      },
    },
  },
]);
