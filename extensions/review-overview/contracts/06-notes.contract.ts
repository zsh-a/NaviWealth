import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-notes-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "notes",
          params: {
            period: "week",
            back: 1,
            currency: "CNY",
          },
        },
        storage: {},
        state: {
          "period-selection": "week-1",
          currency: "CNY",
          "notes-period": "week-1",
          offset: 0,
        },
      },
      event: {
        type: "query-result",
        id: "notes",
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
                text: "一段完整原文。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。结束。",
              },
              {
                day: "2026-11-28",
                text: "今天散了步。",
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
                  title: "写下本期观察",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "note-day",
                        binding: "state",
                        label: "笔记日期",
                        value: "2026-11-28",
                        spec: {
                          type: "date",
                          min: "2026-11-23",
                          max: "2026-11-29",
                        },
                      },
                      type: "control",
                    },
                    {
                      label: "编辑所选日期笔记",
                      action: "edit-note",
                      payload: {
                        day: "2026-11-28",
                      },
                      type: "button",
                    },
                  ],
                },
                {
                  title: "本期笔记",
                  type: "card",
                  children: [
                    {
                      text: "第 1–2 / 共 2 条笔记",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-28",
                          type: "text",
                        },
                        {
                          text: "今天散了步。",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-28 笔记",
                          action: "edit-note-0",
                          payload: {
                            day: "2026-11-28",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-24",
                          type: "text",
                        },
                        {
                          text: "一段完整原文。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记录之后的观察。持续记",
                          type: "text",
                        },
                        {
                          text: "录之后的观察。持续记录之后的观察。持续记录之后的观察。结束。",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-24 笔记",
                          action: "edit-note-1",
                          payload: {
                            day: "2026-11-24",
                          },
                          type: "button",
                        },
                      ],
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "period-selection": "week-1",
          currency: "CNY",
          "notes-period": "week-1",
          offset: 0,
          "note-day": "2026-11-28",
        },
      },
    },
  },
]);
