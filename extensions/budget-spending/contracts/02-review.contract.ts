import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-review-month-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "review",
        },
        storage: {},
      },
      event: {
        type: "query-result",
        id: "month",
        value: {
          currency: "CNY",
          from: "2026-12-01",
          to: "2026-12-05",
          total_minor: "9007199254740893",
          categories: [
            {
              name: "餐饮",
              minor: "9007199254740993",
            },
            {
              name: "购物",
              minor: "-100",
            },
          ],
          category_count: 2,
        },
        query: "spending",
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "stack",
              children: [
                {
                  type: "card",
                  title: "人民币净支出",
                  children: [
                    {
                      type: "metric",
                      value: "¥90,071,992,547,408.93",
                      caption: "2026-12-01 — 2026-12-05",
                    },
                    {
                      type: "text",
                      text: "已确认的人民币支出，包含退款。",
                    },
                  ],
                },
                {
                  type: "button",
                  label: "本月至今",
                  action: "month",
                },
                {
                  type: "button",
                  label: "近 7 天",
                  action: "week",
                },
                {
                  type: "card",
                  title: "支出分类",
                  children: [
                    {
                      type: "list",
                      items: [
                        {
                          title: "餐饮",
                          value: "¥90,071,992,547,409.93",
                        },
                        {
                          title: "购物",
                          value: "−¥1.00",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "card",
                  title: "预算",
                  children: [
                    {
                      type: "control",
                      control: {
                        key: "budget-yuan",
                        label: "拟设月预算",
                        value: 3000,
                        spec: {
                          type: "stepper",
                          min: 100,
                          max: 100000,
                          step: 100,
                          unit: "元",
                        },
                        binding: "state",
                      },
                    },
                    {
                      type: "button",
                      label: "预览月预算草稿",
                      action: "propose-budget",
                    },
                    {
                      type: "text",
                      text: "拟议金额并非当前预算，只有在宿主草稿中确认后才会生效。",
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
    id: "view-review-select-month",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "review",
        },
        storage: {},
        state: {
          period: "week",
        },
      },
      event: {
        type: "action",
        id: "month",
      },
      expected: {
        effect: {
          type: "query",
          id: "month",
          query: {
            type: "spending",
            from: "2026-12-01",
            to: "2026-12-05",
          },
        },
        state: {
          period: "month",
        },
      },
    },
  },
]);
