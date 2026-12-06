import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-review-open",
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
      expected: {
        effect: {
          type: "query",
          id: "review",
          query: {
            type: "review-summary",
            selection: {
              period: "week",
              back: 1,
              currency: "CNY",
            },
          },
        },
        state: {
          "period-selection": "week-1",
          currency: "CNY",
        },
      },
    },
  },
  {
    id: "view-review-summary",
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
          "period-selection": "week-1",
          currency: "CNY",
        },
      },
      event: {
        type: "query-result",
        id: "review",
        query: "review-summary",
        value: {
          selection: {
            period: "week",
            back: 1,
            currency: "CNY",
          },
          current: {
            from: "2026-11-23",
            to: "2026-11-29",
          },
          previous: {
            from: "2026-11-16",
            to: "2026-11-22",
          },
          previous_full: {
            from: "2026-11-16",
            to: "2026-11-22",
          },
          finance: {
            spending: {
              current_minor: "123456",
              current_records: 2,
              previous_minor: "100000",
              previous_records: 1,
              category_count: 2,
              categories: [
                {
                  name: "餐饮",
                  current_minor: "100000",
                  previous_minor: "100000",
                  account: "支出:餐饮",
                },
                {
                  name: "交通",
                  current_minor: "23456",
                  previous_minor: "0",
                  account: "支出:交通",
                },
              ],
            },
            income: {
              current_minor: "500000",
              current_records: 1,
              previous_minor: "440000",
              previous_records: 1,
              category_count: 1,
              categories: [
                {
                  name: "工资",
                  current_minor: "500000",
                  previous_minor: "440000",
                  account: "收入:工资",
                },
              ],
            },
            budget_minor: null,
            net_worth: {
              status: "complete",
              start_minor: "10000000",
              end_minor: "10100000",
              change_minor: "100000",
              contributions: {
                income_minor: "500000",
                spending_minor: "-123456",
                investment_minor: "1000",
                openings_minor: "0",
                adjustments_minor: "-277544",
                exchange_minor: "0",
              },
            },
            cash_flow: null,
          },
          health: {
            current: {
              logged_days: 2,
              average: {
                kcal: 1500,
                protein_g: 90,
                carbs_g: 180,
                fat_g: 50,
              },
              weight_days: 2,
              weight_change_kg: -0.5,
              recovery: {
                measured_days: 2,
                sleep_seconds: 25200,
                sleep_score: 80,
                resting_hr: 60,
                hrv_ms: 42,
                body_battery_high: 75,
                steps: 8000,
                stress_avg: 20,
                burned_kcal: 2200,
                burned_days: 2,
              },
            },
            previous: {
              logged_days: 1,
              average: {
                kcal: 1000,
                protein_g: 60,
                carbs_g: 120,
                fat_g: 40,
              },
              weight_days: 1,
              weight_change_kg: null,
              recovery: {
                measured_days: 1,
                sleep_seconds: 21600,
                sleep_score: 72,
                resting_hr: 63,
                hrv_ms: 37,
                body_battery_high: 62,
                steps: 6500,
                stress_avg: 24,
                burned_kcal: 2050,
                burned_days: 1,
              },
            },
            daily: [
              {
                day: "2026-11-23",
                kcal: 1400,
                weight_kg: 70.5,
              },
              {
                day: "2026-11-24",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-25",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-26",
                kcal: 1600,
                weight_kg: 70,
              },
              {
                day: "2026-11-27",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-28",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-29",
                kcal: null,
                weight_kg: null,
              },
            ],
            garmin_connected: true,
            garmin_covered: true,
            goal_kcal: 1800,
          },
          events: {
            total: 1,
            items: [
              {
                owner: "events",
                kind: "walk",
                name: "散步",
                unit: "天",
                current: "2",
                previous: "1",
                owner_name: "通用事件",
                daily: ["1", "0", "0", "1", "0", "0", "0"],
              },
            ],
          },
          notes: {
            items: [
              {
                day: "2026-11-24",
                text: "晚饭后散步十分钟。",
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
                  title: "回顾期间",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "period-selection",
                        binding: "state",
                        label: "期间",
                        value: "week-1",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "week-0",
                              label: "本周",
                            },
                            {
                              value: "week-1",
                              label: "上周",
                            },
                            {
                              value: "month-1",
                              label: "上月",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                    {
                      text: "上周 · 2026-11-23 — 2026-11-29",
                      type: "text",
                    },
                    {
                      label: "较早一期",
                      action: "older",
                      type: "button",
                    },
                    {
                      label: "较近一期",
                      action: "newer",
                      type: "button",
                    },
                    {
                      control: {
                        key: "currency",
                        binding: "state",
                        label: "金额币种",
                        value: "CNY",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "CNY",
                              label: "CNY",
                            },
                            {
                              value: "HKD",
                              label: "HKD",
                            },
                            {
                              value: "USD",
                              label: "USD",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                  ],
                },
                {
                  type: "stack",
                  children: [
                    {
                      items: [
                        {
                          title: "支出",
                          value: "CNY 1,234.56",
                        },
                        {
                          title: "净资产变化",
                          value: "CNY +1,000.00",
                        },
                        {
                          title: "体重变化",
                          value: "−0.5 kg",
                        },
                        {
                          title: "日均摄入",
                          sub: "仅记录日",
                          value: "1500 kcal",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "打开 AI 回顾与追问",
                      action: "open-reading",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "财务",
                  type: "card",
                  children: [
                    {
                      text: "对比期间：2026-11-16 — 2026-11-22",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "已记录支出",
                          value: "CNY 1,234.56",
                          sub: "前期 CNY 1,000.00 · 本期 2 笔 / 前期 1 笔",
                        },
                        {
                          title: "已记录收入",
                          value: "CNY 5,000.00",
                          sub: "前期 CNY 4,400.00 · 本期 1 笔 / 前期 1 笔",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "查看财务详情",
                      action: "open-finance",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "身体",
                  type: "card",
                  children: [
                    {
                      text: "前期完整区间：2026-11-16 — 2026-11-22",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "已记录日的平均摄入",
                          value: "1500 kcal/日",
                          sub: "本期 2 天 / 前期 1 天",
                        },
                        {
                          title: "体重变化",
                          value: "−0.5 kg",
                          sub: "本期 2 天有实测",
                        },
                        {
                          title: "平均睡眠",
                          value: "7 小时 0 分",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "查看身体详情",
                      action: "open-body",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "事件",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "前期完整区间：2026-11-16 — 2026-11-22",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "散步",
                              value: "2 天",
                              sub: "前期 1 天",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                    {
                      label: "查看事件详情",
                      action: "open-events",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "复盘笔记",
                  type: "card",
                  children: [
                    {
                      text: "本期 1 条",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-24",
                          type: "text",
                        },
                        {
                          text: "晚饭后散步十分钟。",
                          type: "text",
                        },
                      ],
                    },
                    {
                      label: "查看与编辑笔记",
                      action: "open-notes",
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
]);
