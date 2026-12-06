import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-finance-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "finance",
          params: {
            period: "month",
            back: 1,
            currency: "CNY",
          },
        },
        storage: {},
        state: {
          "period-selection": "month-1",
          currency: "CNY",
        },
      },
      event: {
        type: "query-result",
        id: "review",
        query: "review-summary",
        value: {
          selection: {
            period: "month",
            back: 1,
            currency: "CNY",
          },
          current: {
            from: "2026-11-01",
            to: "2026-11-30",
          },
          previous: {
            from: "2026-10-01",
            to: "2026-10-31",
          },
          previous_full: {
            from: "2026-10-01",
            to: "2026-10-31",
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
            budget_minor: "100000",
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
            cash_flow: {
              status: "complete",
              total_minor: "500000",
              source_minor: "500000",
              buys_minor: "30000",
              kept_minor: "346544",
              drawn_minor: "0",
              source_count: 3,
              use_count: 2,
              sources: [
                {
                  label: "工资",
                  minor: "400000",
                  count: 1,
                },
                {
                  label: "其他",
                  minor: "100000",
                  count: 2,
                },
              ],
              uses: [
                {
                  label: "餐饮",
                  minor: "100000",
                  count: 1,
                },
                {
                  label: "交通",
                  minor: "23456",
                  count: 1,
                },
              ],
            },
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
              weight_days: 3,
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
                day: "2026-11-01",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-02",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-03",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-04",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-05",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-06",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-07",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-08",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-09",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-10",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-11",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-12",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-13",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-14",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-15",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-16",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-17",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-18",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-19",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-20",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-21",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-22",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-23",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-24",
                kcal: 1400,
                weight_kg: 70.5,
              },
              {
                day: "2026-11-25",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-26",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-27",
                kcal: 1600,
                weight_kg: 70,
              },
              {
                day: "2026-11-28",
                kcal: null,
                weight_kg: null,
              },
              {
                day: "2026-11-29",
                kcal: null,
                weight_kg: 69.9,
              },
              {
                day: "2026-11-30",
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
                unit: "次",
                current: "2",
                previous: "1",
                owner_name: "通用事件",
                daily: [
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "0",
                  "1",
                  "0",
                  "0",
                  "1",
                  "0",
                  "0",
                  "0",
                ],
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
                        value: "month-1",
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
                      text: "上月 · 2026-11-01 — 2026-11-30",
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
                  text: "对比期间：2026-10-01 — 2026-10-31",
                  type: "text",
                },
                {
                  title: "已记录支出",
                  type: "card",
                  children: [
                    {
                      value: "CNY 1,234.56",
                      type: "metric",
                    },
                    {
                      text: "前期 CNY 1,000.00 · 本期 2 笔 / 前期 1 笔",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          label: "餐饮 · 本期",
                          value: 100000,
                          max: 100000,
                          display: "CNY 1,000.00",
                        },
                        {
                          label: "餐饮 · 前期",
                          value: 100000,
                          max: 100000,
                          display: "CNY 1,000.00",
                        },
                        {
                          label: "交通 · 本期",
                          value: 23456,
                          max: 100000,
                          display: "CNY 234.56",
                        },
                        {
                          label: "交通 · 前期",
                          value: 0,
                          max: 100000,
                          display: "CNY 0.00",
                        },
                      ],
                      type: "bars",
                    },
                    {
                      items: [
                        {
                          title: "餐饮",
                          value: "CNY 1,000.00",
                          sub: "前期 CNY 1,000.00",
                        },
                        {
                          title: "交通",
                          value: "CNY 234.56",
                          sub: "前期 CNY 0.00",
                        },
                      ],
                      type: "list",
                    },
                    {
                      text: "这里显示分类净额；全部分类区分无记录与记录净额为零。",
                      type: "text",
                    },
                    {
                      label: "查看全部支出分类",
                      action: "open-spending-categories",
                      type: "button",
                    },
                    {
                      label: "查看本期支出记录",
                      action: "open-spending",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "月预算",
                  type: "card",
                  children: [
                    {
                      value: "CNY 1,000.00",
                      type: "metric",
                    },
                    {
                      label: "预算使用",
                      display: "123%",
                      value: 10001,
                      max: 10000,
                      over: true,
                      type: "progress",
                    },
                    {
                      text: "已超预算 CNY 234.56",
                      type: "text",
                    },
                    {
                      label: "修改月预算",
                      action: "open-budget",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "已记录收入",
                  type: "card",
                  children: [
                    {
                      value: "CNY 5,000.00",
                      type: "metric",
                    },
                    {
                      text: "前期 CNY 4,400.00 · 本期 1 笔 / 前期 1 笔",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          label: "工资 · 本期",
                          value: 500000,
                          max: 500000,
                          display: "CNY 5,000.00",
                        },
                        {
                          label: "工资 · 前期",
                          value: 440000,
                          max: 500000,
                          display: "CNY 4,400.00",
                        },
                      ],
                      type: "bars",
                    },
                    {
                      items: [
                        {
                          title: "工资",
                          value: "CNY 5,000.00",
                          sub: "前期 CNY 4,400.00",
                        },
                      ],
                      type: "list",
                    },
                    {
                      text: "这里显示分类净额；全部分类区分无记录与记录净额为零。",
                      type: "text",
                    },
                    {
                      label: "查看全部收入分类",
                      action: "open-income-categories",
                      type: "button",
                    },
                    {
                      label: "查看普通收入记录",
                      action: "open-income-records",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "资金流向",
                  type: "card",
                  children: [
                    {
                      value: "CNY 5,000.00",
                      caption: "资金流向总额",
                      type: "metric",
                    },
                    {
                      text: "收入 CNY 5,000.00 · 动用结余 CNY 0.00",
                      type: "text",
                    },
                    {
                      label: "本月资金流向",
                      unit: "CNY",
                      currency: "CNY",
                      columns: [
                        [
                          {
                            key: "source-0",
                            label: "工资",
                            value: 400000,
                          },
                          {
                            key: "source-1",
                            label: "其他",
                            value: 100000,
                          },
                        ],
                        [
                          {
                            key: "month",
                            label: "本月",
                            value: 500000,
                          },
                        ],
                        [
                          {
                            key: "use-0",
                            label: "餐饮",
                            value: 100000,
                          },
                          {
                            key: "use-1",
                            label: "交通",
                            value: 23456,
                          },
                          {
                            key: "use-2",
                            label: "买入持仓",
                            value: 30000,
                          },
                          {
                            key: "use-3",
                            label: "留存",
                            value: 346544,
                          },
                        ],
                      ],
                      links: [
                        {
                          from: "source-0",
                          to: "month",
                          value: 400000,
                        },
                        {
                          from: "source-1",
                          to: "month",
                          value: 100000,
                        },
                        {
                          from: "month",
                          to: "use-0",
                          value: 100000,
                        },
                        {
                          from: "month",
                          to: "use-1",
                          value: 23456,
                        },
                        {
                          from: "month",
                          to: "use-2",
                          value: 30000,
                        },
                        {
                          from: "month",
                          to: "use-3",
                          value: 346544,
                        },
                      ],
                      type: "sankey",
                    },
                    {
                      text: "来源（3 个分类）",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "工资",
                          value: "CNY 4,000.00",
                        },
                        {
                          title: "其他",
                          sub: "2 类归并",
                          value: "CNY 1,000.00",
                        },
                      ],
                      type: "list",
                    },
                    {
                      text: "用途（2 个分类）",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "餐饮",
                          value: "CNY 1,000.00",
                        },
                        {
                          title: "交通",
                          value: "CNY 234.56",
                        },
                        {
                          title: "买入持仓",
                          value: "CNY 300.00",
                        },
                        {
                          title: "留存",
                          value: "CNY 3,465.44",
                        },
                      ],
                      type: "list",
                    },
                    {
                      text: "来自已确认的收支及持仓买入，转账不计入。归并项包含其全部金额。",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "净资产变化（CNY）",
                  type: "card",
                  children: [
                    {
                      value: "CNY +1,000.00",
                      type: "metric",
                    },
                    {
                      text: "CNY 100,000.00 → CNY 101,000.00",
                      type: "text",
                    },
                    {
                      text: "经济变化 CNY +3,775.44",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "收入",
                          value: "CNY +5,000.00",
                        },
                        {
                          title: "支出",
                          value: "CNY −1,234.56",
                        },
                        {
                          title: "投资收益",
                          value: "CNY +10.00",
                        },
                        {
                          title: "汇率",
                          value: "CNY 0.00",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "查看各原币种普通收入记录",
                      action: "net-income-records",
                      type: "button",
                    },
                    {
                      label: "查看各原币种支出记录",
                      action: "open-spending-records",
                      type: "button",
                    },
                    {
                      label: "查看投资收益明细",
                      action: "open-investment",
                      type: "button",
                    },
                    {
                      text: "账务调整 CNY −2,775.44",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "期初录入",
                          value: "CNY 0.00",
                        },
                        {
                          title: "余额调整",
                          value: "CNY −2,775.44",
                        },
                      ],
                      type: "list",
                    },
                    {
                      text: "期初录入与余额调整是账务变化，不是投资收益。",
                      type: "text",
                    },
                    {
                      label: "查看期初录入明细",
                      action: "open-openings",
                      type: "button",
                    },
                    {
                      label: "查看余额调整明细",
                      action: "open-adjustments",
                      type: "button",
                    },
                    {
                      label: "查看净资产趋势",
                      action: "open-trend",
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
