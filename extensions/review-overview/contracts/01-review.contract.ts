import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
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
        effect: {
          type: "query",
          id: "overview-reading",
          query: {
            type: "review-reading",
            selection: {
              period: "week",
              back: 1,
              currency: "CNY",
            },
            page: {
              offset: 0,
              limit: 12,
            },
          },
        },
        state: {
          "period-selection": "week-1",
          currency: "CNY",
          "review-overview-stage": {
            period: {
              type: "section",
              children: [
                {
                  type: "segments",
                  label: "期间",
                  options: [
                    {
                      label: "本周",
                      action: "period-week-0",
                      selected: false,
                    },
                    {
                      label: "上周",
                      action: "period-week-1",
                      selected: true,
                      detail: "2026-11-23 — 2026-11-29",
                    },
                    {
                      label: "上月",
                      action: "period-month-1",
                      selected: false,
                    },
                  ],
                },
                {
                  text: "上周 · 2026-11-23 — 2026-11-29",
                  type: "text",
                },
              ],
            },
            figures: {
              type: "row",
              children: [
                {
                  type: "figure",
                  label: "支出",
                  value: "CNY 1,234.56",
                  scale: "tile",
                },
                {
                  type: "figure",
                  label: "净资产变化",
                  value: "CNY +1,000.00",
                  scale: "tile",
                },
                {
                  type: "figure",
                  label: "体重变化",
                  value: "−0.5 kg",
                  scale: "tile",
                },
                {
                  type: "figure",
                  label: "日均摄入",
                  value: "1500 kcal",
                  scale: "tile",
                  caption: "仅记录日",
                },
              ],
            },
            topics: {
              type: "section",
              children: [
                {
                  type: "action-row",
                  label: "查看财务详情",
                  subtitle: "收入 CNY 5,000.00 · 前期支出 CNY 1,000.00",
                  action: "open-finance",
                  icon: "transaction",
                },
                {
                  type: "action-row",
                  label: "查看身体详情",
                  subtitle: "1500 kcal/日 · 平均睡眠 7 小时 0 分",
                  action: "open-body",
                  icon: "weight",
                },
                {
                  type: "action-row",
                  label: "查看事件详情",
                  subtitle: "散步 2 天",
                  value: "1 种",
                  action: "open-events",
                  icon: "event",
                },
                {
                  type: "action-row",
                  label: "查看与编辑笔记",
                  subtitle: "晚饭后散步十分钟。",
                  value: "1 条",
                  action: "open-notes",
                  icon: "edit",
                },
              ],
              title: "分项回顾",
            },
            controls: {
              type: "section",
              title: "回顾期间",
              children: [
                {
                  type: "row",
                  children: [
                    {
                      label: "较早一期",
                      action: "older",
                      type: "action-button",
                      variant: "ghost",
                    },
                    {
                      label: "较近一期",
                      action: "newer",
                      type: "action-button",
                      variant: "ghost",
                    },
                  ],
                },
                {
                  type: "segments",
                  label: "金额币种",
                  options: [
                    {
                      label: "CNY",
                      action: "currency-cny",
                      selected: true,
                    },
                    {
                      label: "HKD",
                      action: "currency-hkd",
                      selected: false,
                    },
                    {
                      label: "USD",
                      action: "currency-usd",
                      selected: false,
                    },
                  ],
                },
              ],
            },
          },
        },
      },
    },
  },
  {
    id: "view-review-reading-overview",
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
          "review-overview-stage": {
            period: {
              type: "section",
              children: [
                {
                  type: "segments",
                  label: "期间",
                  options: [
                    {
                      label: "本周",
                      action: "period-week-0",
                      selected: false,
                    },
                    {
                      label: "上周",
                      action: "period-week-1",
                      selected: true,
                      detail: "2026-11-23 — 2026-11-29",
                    },
                    {
                      label: "上月",
                      action: "period-month-1",
                      selected: false,
                    },
                  ],
                },
                {
                  text: "上周 · 2026-11-23 — 2026-11-29",
                  type: "text",
                },
              ],
            },
            figures: {
              type: "row",
              children: [
                {
                  type: "figure",
                  label: "支出",
                  value: "CNY 1,234.56",
                  scale: "tile",
                },
                {
                  type: "figure",
                  label: "净资产变化",
                  value: "CNY +1,000.00",
                  scale: "tile",
                },
                {
                  type: "figure",
                  label: "体重变化",
                  value: "−0.5 kg",
                  scale: "tile",
                },
                {
                  type: "figure",
                  label: "日均摄入",
                  value: "1500 kcal",
                  scale: "tile",
                  caption: "仅记录日",
                },
              ],
            },
            topics: {
              type: "section",
              children: [
                {
                  type: "action-row",
                  label: "查看财务详情",
                  subtitle: "收入 CNY 5,000.00 · 前期支出 CNY 1,000.00",
                  action: "open-finance",
                  icon: "transaction",
                },
                {
                  type: "action-row",
                  label: "查看身体详情",
                  subtitle: "1500 kcal/日 · 平均睡眠 7 小时 0 分",
                  action: "open-body",
                  icon: "weight",
                },
                {
                  type: "action-row",
                  label: "查看事件详情",
                  subtitle: "散步 2 天",
                  value: "1 种",
                  action: "open-events",
                  icon: "event",
                },
                {
                  type: "action-row",
                  label: "查看与编辑笔记",
                  subtitle: "晚饭后散步十分钟。",
                  value: "1 条",
                  action: "open-notes",
                  icon: "edit",
                },
              ],
              title: "分项回顾",
            },
            controls: {
              type: "section",
              title: "回顾期间",
              children: [
                {
                  type: "row",
                  children: [
                    {
                      label: "较早一期",
                      action: "older",
                      type: "action-button",
                      variant: "ghost",
                    },
                    {
                      label: "较近一期",
                      action: "newer",
                      type: "action-button",
                      variant: "ghost",
                    },
                  ],
                },
                {
                  type: "segments",
                  label: "金额币种",
                  options: [
                    {
                      label: "CNY",
                      action: "currency-cny",
                      selected: true,
                    },
                    {
                      label: "HKD",
                      action: "currency-hkd",
                      selected: false,
                    },
                    {
                      label: "USD",
                      action: "currency-usd",
                      selected: false,
                    },
                  ],
                },
              ],
            },
          },
        },
      },
      event: {
        type: "query-result",
        id: "overview-reading",
        query: "review-reading",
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
          status: {
            status: "idle",
          },
        },
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "page",
              children: [
                {
                  type: "section",
                  children: [
                    {
                      type: "segments",
                      label: "期间",
                      options: [
                        {
                          label: "本周",
                          action: "period-week-0",
                          selected: false,
                        },
                        {
                          label: "上周",
                          action: "period-week-1",
                          selected: true,
                          detail: "2026-11-23 — 2026-11-29",
                        },
                        {
                          label: "上月",
                          action: "period-month-1",
                          selected: false,
                        },
                      ],
                    },
                    {
                      text: "上周 · 2026-11-23 — 2026-11-29",
                      type: "text",
                    },
                  ],
                },
                {
                  type: "row",
                  children: [
                    {
                      type: "figure",
                      label: "支出",
                      value: "CNY 1,234.56",
                      scale: "tile",
                    },
                    {
                      type: "figure",
                      label: "净资产变化",
                      value: "CNY +1,000.00",
                      scale: "tile",
                    },
                    {
                      type: "figure",
                      label: "体重变化",
                      value: "−0.5 kg",
                      scale: "tile",
                    },
                    {
                      type: "figure",
                      label: "日均摄入",
                      value: "1500 kcal",
                      scale: "tile",
                      caption: "仅记录日",
                    },
                  ],
                },
                {
                  type: "surface",
                  children: [
                    {
                      type: "section",
                      children: [
                        {
                          type: "text",
                          text: "让 AI 读一读所选期间，看看哪里变了。",
                        },
                        {
                          type: "action-button",
                          label: "生成解读",
                          variant: "tonal",
                          icon: "sparkle",
                          action: "generate-reading",
                        },
                        {
                          type: "text",
                          text: "只发送本期汇总数字及名称，不包含逐条记录、笔记或照片。解读中的数字由应用计算。",
                        },
                        {
                          type: "action-row",
                          label: "打开 AI 回顾与追问",
                          subtitle: "查看完整解读、计算依据或手动提问",
                          action: "open-reading",
                          icon: "sparkle",
                        },
                      ],
                      title: "本期解读",
                    },
                  ],
                },
                {
                  type: "stack",
                  children: [
                    {
                      type: "row",
                      children: [
                        {
                          type: "action-button",
                          label: "钱都花在哪了？",
                          variant: "tonal",
                          action: "reading-suggestion-0",
                          payload: {
                            question: "钱都花在哪了？",
                          },
                        },
                        {
                          type: "action-button",
                          label: "和上一期比呢？",
                          variant: "tonal",
                          action: "reading-suggestion-1",
                          payload: {
                            question: "和上一期比呢？",
                          },
                        },
                      ],
                    },
                    {
                      type: "row",
                      children: [
                        {
                          type: "action-button",
                          label: "体重有什么变化？",
                          variant: "tonal",
                          action: "reading-suggestion-2",
                          payload: {
                            question: "体重有什么变化？",
                          },
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "surface",
                  children: [
                    {
                      type: "section",
                      children: [
                        {
                          type: "action-row",
                          label: "查看财务详情",
                          subtitle: "收入 CNY 5,000.00 · 前期支出 CNY 1,000.00",
                          action: "open-finance",
                          icon: "transaction",
                        },
                        {
                          type: "action-row",
                          label: "查看身体详情",
                          subtitle: "1500 kcal/日 · 平均睡眠 7 小时 0 分",
                          action: "open-body",
                          icon: "weight",
                        },
                        {
                          type: "action-row",
                          label: "查看事件详情",
                          subtitle: "散步 2 天",
                          value: "1 种",
                          action: "open-events",
                          icon: "event",
                        },
                        {
                          type: "action-row",
                          label: "查看与编辑笔记",
                          subtitle: "晚饭后散步十分钟。",
                          value: "1 条",
                          action: "open-notes",
                          icon: "edit",
                        },
                      ],
                      title: "分项回顾",
                    },
                  ],
                },
                {
                  type: "section",
                  title: "回顾期间",
                  children: [
                    {
                      type: "row",
                      children: [
                        {
                          label: "较早一期",
                          action: "older",
                          type: "action-button",
                          variant: "ghost",
                        },
                        {
                          label: "较近一期",
                          action: "newer",
                          type: "action-button",
                          variant: "ghost",
                        },
                      ],
                    },
                    {
                      type: "segments",
                      label: "金额币种",
                      options: [
                        {
                          label: "CNY",
                          action: "currency-cny",
                          selected: true,
                        },
                        {
                          label: "HKD",
                          action: "currency-hkd",
                          selected: false,
                        },
                        {
                          label: "USD",
                          action: "currency-usd",
                          selected: false,
                        },
                      ],
                    },
                  ],
                },
              ],
              title: "回顾",
            },
          },
        ],
        state: {
          "period-selection": "week-1",
          currency: "CNY",
        },
      },
    },
  },
]);
