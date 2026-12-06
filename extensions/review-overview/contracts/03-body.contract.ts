import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-body-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "body",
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
        id: "body-detail",
        query: "review-body-detail",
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
          days: 30,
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
          trend: {
            from: "2026-11-01",
            to: "2026-11-30",
            latest: {
              day: "2026-11-29",
              kg: 69.9,
            },
            goal_kg: 68,
            change_kg: null,
            goal_delta_kg: 2.13333333333334,
            points: [
              {
                day: "2026-11-01",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-02",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-03",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-04",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-05",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-06",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-07",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-08",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-09",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-10",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-11",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-12",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-13",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-14",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-15",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-16",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-17",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-18",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-19",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-20",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-21",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-22",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-23",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-24",
                kg: 70.5,
                trend_kg: null,
              },
              {
                day: "2026-11-25",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-26",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-27",
                kg: 70,
                trend_kg: null,
              },
              {
                day: "2026-11-28",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-11-29",
                kg: 69.9,
                trend_kg: 70.13333333333334,
              },
              {
                day: "2026-11-30",
                kg: null,
                trend_kg: 70.13333333333334,
              },
            ],
            fat: [
              {
                day: "2026-11-24",
                algorithm: 0,
                label: "Segal",
                percent: 25,
              },
              {
                day: "2026-11-27",
                algorithm: 0,
                label: "Segal",
                percent: 24.5,
              },
              {
                day: "2026-11-29",
                algorithm: 1,
                label: "Wu 2015",
                percent: 26,
              },
            ],
          },
          garmin: {
            previous_covered: false,
            sync_supported: true,
            state: {
              status: "failed",
              reason: "network",
            },
            current_counts: {
              sleep_seconds: 2,
              sleep_score: 2,
              resting_hr: 2,
              hrv_ms: 2,
              body_battery_high: 2,
              steps: 2,
              stress_avg: 2,
              burned_kcal: 2,
            },
            previous_counts: {
              sleep_seconds: 1,
              sleep_score: 1,
              resting_hr: 1,
              hrv_ms: 1,
              body_battery_high: 1,
              steps: 1,
              stress_avg: 1,
              burned_kcal: 1,
            },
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
                  text: "前期完整区间：2026-10-01 — 2026-10-31",
                  type: "text",
                },
                {
                  title: "饮食与摄入",
                  type: "card",
                  children: [
                    {
                      value: "1500 kcal/日",
                      caption: "已记录日日均摄入",
                      type: "metric",
                    },
                    {
                      text: "前期 1000 kcal/日 · 本期 2 天 / 前期 1 天有饮食记录",
                      type: "text",
                    },
                    {
                      text: "当前每日目标 1800 kcal",
                      type: "text",
                    },
                    {
                      label: "查看与修改每日目标",
                      action: "open-calorie-goal",
                      type: "button",
                    },
                    {
                      label: "月度摄入日历",
                      unit: "kcal",
                      start: "2026-11-01",
                      values: [
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        null,
                        1400,
                        null,
                        null,
                        1600,
                        null,
                        null,
                        null,
                      ],
                      max: 1800,
                      day_actions: [
                        {
                          day: "2026-11-24",
                          action: "day-2026-11-24",
                          payload: {
                            day: "2026-11-24",
                          },
                        },
                        {
                          day: "2026-11-27",
                          action: "day-2026-11-27",
                          payload: {
                            day: "2026-11-27",
                          },
                        },
                        {
                          day: "2026-11-29",
                          action: "day-2026-11-29",
                          payload: {
                            day: "2026-11-29",
                          },
                        },
                      ],
                      marks: ["2026-11-24", "2026-11-27", "2026-11-29"],
                      mark_label: "有体重记录",
                      type: "calendar-heatmap",
                    },
                    {
                      text: "空白为未记录；体重标记表示有实测。点有记录的日期打开当天记录。",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "蛋白质",
                          value: "90.0 g/日",
                        },
                        {
                          title: "碳水化合物",
                          value: "180.0 g/日",
                        },
                        {
                          title: "脂肪",
                          value: "50.0 g/日",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  title: "体重与身体成分",
                  type: "card",
                  children: [
                    {
                      value: "−0.5 kg",
                      caption: "所选周期体重趋势变化",
                      type: "metric",
                    },
                    {
                      text: "前期 — · 本期 3 天 / 前期 1 天有体重观测",
                      type: "text",
                    },
                    {
                      text: "最近实测 2026-11-29 · 69.9 kg",
                      type: "text",
                    },
                    {
                      label: "查看体重与体脂趋势",
                      action: "open-body-trends",
                      type: "button",
                    },
                    {
                      label: "身体资料与体脂算法",
                      action: "open-body-profile",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "恢复与消耗",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "Garmin 已连接",
                          type: "text",
                        },
                        {
                          text: "本期已覆盖 · 前期覆盖不足",
                          type: "text",
                        },
                        {
                          text: "Garmin 网络请求失败，可重试。",
                          type: "text",
                        },
                        {
                          label: "重试同步本期及前期",
                          action: "sync-garmin",
                          type: "button",
                        },
                        {
                          label: "Garmin 连接设置",
                          action: "open-garmin-settings",
                          type: "button",
                        },
                      ],
                    },
                    {
                      text: "本期 2 天 / 前期 1 天有恢复数据。",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "平均睡眠",
                          value: "7 小时 0 分",
                          sub: "本期 2 天 · 前期 6 小时 0 分（1 天）",
                        },
                        {
                          title: "睡眠评分",
                          value: "80 分",
                          sub: "本期 2 天 · 前期 72 分（1 天）",
                        },
                        {
                          title: "静息心率",
                          value: "60 bpm",
                          sub: "本期 2 天 · 前期 63 bpm（1 天）",
                        },
                        {
                          title: "HRV",
                          value: "42.0 ms",
                          sub: "本期 2 天 · 前期 37.0 ms（1 天）",
                        },
                        {
                          title: "身体电量峰值",
                          value: "75 分",
                          sub: "本期 2 天 · 前期 62 分（1 天）",
                        },
                        {
                          title: "日均步数",
                          value: "8000 步",
                          sub: "本期 2 天 · 前期 6500 步（1 天）",
                        },
                        {
                          title: "平均压力",
                          value: "20 分",
                          sub: "本期 2 天 · 前期 24 分（1 天）",
                        },
                        {
                          title: "日均消耗",
                          value: "2200 kcal",
                          sub: "本期 2 天 · 前期 2050 kcal（1 天）",
                        },
                      ],
                      type: "list",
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
