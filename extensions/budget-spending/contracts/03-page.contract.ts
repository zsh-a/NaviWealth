import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-page-week-without-budget",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2027-01-03",
        scope: {
          type: "page",
        },
        storage: {},
      },
      event: {
        type: "query-result",
        id: "week",
        value: {
          currency: "CNY",
          from: "2026-12-28",
          to: "2027-01-03",
          total_minor: "0",
          categories: [],
          category_count: 0,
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
                      value: "¥0.00",
                      caption: "2026-12-28 — 2027-01-03",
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
                      type: "text",
                      text: "这段时间没有人民币支出记录。",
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
    id: "view-page-week-query",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2027-01-03",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          period: "week",
          "budget-yuan": 3600,
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "week",
          query: {
            type: "spending",
            from: "2026-12-28",
            to: "2027-01-03",
          },
        },
      },
    },
  },
]);
