import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-page-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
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
      },
    },
  },
  {
    id: "view-page-select-week",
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
          period: "month",
          "budget-yuan": 3500,
        },
      },
      event: {
        type: "action",
        id: "week",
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
        state: {
          period: "week",
          "budget-yuan": 3500,
        },
      },
    },
  },
  {
    id: "view-page-week-result",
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
          "budget-yuan": 3500,
        },
      },
      event: {
        type: "query-result",
        id: "week",
        value: {
          currency: "CNY",
          from: "2026-12-28",
          to: "2027-01-03",
          total_minor: "248500",
          categories: [
            {
              name: "分类 1",
              minor: "7000",
            },
            {
              name: "分类 2",
              minor: "6900",
            },
            {
              name: "分类 3",
              minor: "6800",
            },
            {
              name: "分类 4",
              minor: "6700",
            },
            {
              name: "分类 5",
              minor: "6600",
            },
            {
              name: "分类 6",
              minor: "6500",
            },
            {
              name: "分类 7",
              minor: "6400",
            },
            {
              name: "分类 8",
              minor: "6300",
            },
            {
              name: "分类 9",
              minor: "6200",
            },
            {
              name: "分类 10",
              minor: "6100",
            },
            {
              name: "分类 11",
              minor: "6000",
            },
            {
              name: "分类 12",
              minor: "5900",
            },
            {
              name: "分类 13",
              minor: "5800",
            },
            {
              name: "分类 14",
              minor: "5700",
            },
            {
              name: "分类 15",
              minor: "5600",
            },
            {
              name: "分类 16",
              minor: "5500",
            },
            {
              name: "分类 17",
              minor: "5400",
            },
            {
              name: "分类 18",
              minor: "5300",
            },
            {
              name: "分类 19",
              minor: "5200",
            },
            {
              name: "分类 20",
              minor: "5100",
            },
            {
              name: "分类 21",
              minor: "5000",
            },
            {
              name: "分类 22",
              minor: "4900",
            },
            {
              name: "分类 23",
              minor: "4800",
            },
            {
              name: "分类 24",
              minor: "4700",
            },
            {
              name: "分类 25",
              minor: "4600",
            },
            {
              name: "分类 26",
              minor: "4500",
            },
            {
              name: "分类 27",
              minor: "4400",
            },
            {
              name: "分类 28",
              minor: "4300",
            },
            {
              name: "分类 29",
              minor: "4200",
            },
            {
              name: "分类 30",
              minor: "4100",
            },
            {
              name: "分类 31",
              minor: "4000",
            },
            {
              name: "分类 32",
              minor: "3900",
            },
            {
              name: "分类 33",
              minor: "3800",
            },
            {
              name: "分类 34",
              minor: "3700",
            },
            {
              name: "分类 35",
              minor: "3600",
            },
            {
              name: "分类 36",
              minor: "3500",
            },
            {
              name: "分类 37",
              minor: "3400",
            },
            {
              name: "分类 38",
              minor: "3300",
            },
            {
              name: "分类 39",
              minor: "3200",
            },
            {
              name: "分类 40",
              minor: "3100",
            },
            {
              name: "分类 41",
              minor: "3000",
            },
            {
              name: "分类 42",
              minor: "2900",
            },
            {
              name: "分类 43",
              minor: "2800",
            },
            {
              name: "分类 44",
              minor: "2700",
            },
            {
              name: "分类 45",
              minor: "2600",
            },
            {
              name: "分类 46",
              minor: "2500",
            },
            {
              name: "分类 47",
              minor: "2400",
            },
            {
              name: "分类 48",
              minor: "2300",
            },
            {
              name: "分类 49",
              minor: "2200",
            },
            {
              name: "分类 50",
              minor: "2100",
            },
            {
              name: "分类 51",
              minor: "2000",
            },
            {
              name: "分类 52",
              minor: "1900",
            },
            {
              name: "分类 53",
              minor: "1800",
            },
            {
              name: "分类 54",
              minor: "1700",
            },
            {
              name: "分类 55",
              minor: "1600",
            },
            {
              name: "分类 56",
              minor: "1500",
            },
            {
              name: "分类 57",
              minor: "1400",
            },
            {
              name: "分类 58",
              minor: "1300",
            },
            {
              name: "分类 59",
              minor: "1200",
            },
            {
              name: "分类 60",
              minor: "1100",
            },
            {
              name: "分类 61",
              minor: "1000",
            },
            {
              name: "分类 62",
              minor: "900",
            },
            {
              name: "分类 63",
              minor: "800",
            },
            {
              name: "分类 64",
              minor: "700",
            },
          ],
          category_count: 70,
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
                      value: "¥2,485.00",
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
                      type: "list",
                      items: [
                        {
                          title: "分类 1",
                          value: "¥70.00",
                        },
                        {
                          title: "分类 2",
                          value: "¥69.00",
                        },
                        {
                          title: "分类 3",
                          value: "¥68.00",
                        },
                        {
                          title: "分类 4",
                          value: "¥67.00",
                        },
                        {
                          title: "分类 5",
                          value: "¥66.00",
                        },
                        {
                          title: "分类 6",
                          value: "¥65.00",
                        },
                        {
                          title: "分类 7",
                          value: "¥64.00",
                        },
                        {
                          title: "分类 8",
                          value: "¥63.00",
                        },
                        {
                          title: "分类 9",
                          value: "¥62.00",
                        },
                        {
                          title: "分类 10",
                          value: "¥61.00",
                        },
                      ],
                    },
                    {
                      type: "text",
                      text: "仅显示 70 个分类中金额排序前 10 项，净支出合计涵盖所有分类。",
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
                        value: 3500,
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
    id: "view-page-propose-budget",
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
          "budget-yuan": 3500,
        },
      },
      event: {
        type: "action",
        id: "propose-budget",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "propose-records",
            records: [
              {
                kind: "budget",
                day: "2027-01-03",
                budget: {
                  monthly: "3500.00",
                },
              },
            ],
          },
        },
      },
    },
  },
]);
