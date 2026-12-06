import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-body-trends-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "body-trends",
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
          "trend-days": "days-90",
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
          days: 90,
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
            from: "2026-09-02",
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
                day: "2026-09-02",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-09-03",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-04",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-05",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-06",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-07",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-08",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-09-09",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-10",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-11",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-12",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-13",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-14",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-09-15",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-16",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-17",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-18",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-19",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-20",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-09-21",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-22",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-23",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-24",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-25",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-26",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-09-27",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-28",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-29",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-09-30",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-01",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-02",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-10-03",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-04",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-05",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-06",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-07",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-08",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-10-09",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-10",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-11",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-12",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-13",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-14",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-10-15",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-16",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-17",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-18",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-19",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-20",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-10-21",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-22",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-23",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-24",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-25",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-26",
                kg: 71,
                trend_kg: 71,
              },
              {
                day: "2026-10-27",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-28",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-29",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-30",
                kg: null,
                trend_kg: null,
              },
              {
                day: "2026-10-31",
                kg: null,
                trend_kg: null,
              },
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
              status: "idle",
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
                  title: "体重与体脂趋势",
                  type: "card",
                  children: [
                    {
                      text: "上月 · 回顾至 2026-11-30",
                      type: "text",
                    },
                    {
                      control: {
                        key: "trend-days",
                        binding: "state",
                        label: "趋势窗口",
                        value: "days-90",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "days-30",
                              label: "近 30 天",
                            },
                            {
                              value: "days-90",
                              label: "近 90 天",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                    {
                      text: "2026-09-02 — 2026-11-30",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          value: "69.9 kg",
                          caption: "最近实测 · 2026-11-29",
                          type: "metric",
                        },
                      ],
                    },
                    {
                      label: "查看最近实测",
                      action: "open-latest-weight",
                      payload: {
                        day: "2026-11-29",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "窗口趋势变化",
                          value: "—",
                        },
                        {
                          title: "体重目标",
                          value: "68.0 kg",
                        },
                        {
                          title: "趋势与目标差值",
                          value: "+2.1 kg",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "身体资料与体重目标",
                      action: "open-body-profile",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "观察曲线",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "chart-mode",
                        binding: "state",
                        label: "曲线",
                        value: "trend",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "trend",
                              label: "体重趋势",
                            },
                            {
                              value: "raw",
                              label: "原始体重",
                            },
                            {
                              value: "fat",
                              label: "体脂估计",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "七日滚动体重趋势",
                          unit: "kg",
                          points: [
                            {
                              day: "2026-09-02",
                              value: 71,
                            },
                            {
                              day: "2026-09-03",
                              value: null,
                            },
                            {
                              day: "2026-09-04",
                              value: null,
                            },
                            {
                              day: "2026-09-05",
                              value: null,
                            },
                            {
                              day: "2026-09-06",
                              value: null,
                            },
                            {
                              day: "2026-09-07",
                              value: null,
                            },
                            {
                              day: "2026-09-08",
                              value: 71,
                            },
                            {
                              day: "2026-09-09",
                              value: null,
                            },
                            {
                              day: "2026-09-10",
                              value: null,
                            },
                            {
                              day: "2026-09-11",
                              value: null,
                            },
                            {
                              day: "2026-09-12",
                              value: null,
                            },
                            {
                              day: "2026-09-13",
                              value: null,
                            },
                            {
                              day: "2026-09-14",
                              value: 71,
                            },
                            {
                              day: "2026-09-15",
                              value: null,
                            },
                            {
                              day: "2026-09-16",
                              value: null,
                            },
                            {
                              day: "2026-09-17",
                              value: null,
                            },
                            {
                              day: "2026-09-18",
                              value: null,
                            },
                            {
                              day: "2026-09-19",
                              value: null,
                            },
                            {
                              day: "2026-09-20",
                              value: 71,
                            },
                            {
                              day: "2026-09-21",
                              value: null,
                            },
                            {
                              day: "2026-09-22",
                              value: null,
                            },
                            {
                              day: "2026-09-23",
                              value: null,
                            },
                            {
                              day: "2026-09-24",
                              value: null,
                            },
                            {
                              day: "2026-09-25",
                              value: null,
                            },
                            {
                              day: "2026-09-26",
                              value: 71,
                            },
                            {
                              day: "2026-09-27",
                              value: null,
                            },
                            {
                              day: "2026-09-28",
                              value: null,
                            },
                            {
                              day: "2026-09-29",
                              value: null,
                            },
                            {
                              day: "2026-09-30",
                              value: null,
                            },
                            {
                              day: "2026-10-01",
                              value: null,
                            },
                            {
                              day: "2026-10-02",
                              value: 71,
                            },
                            {
                              day: "2026-10-03",
                              value: null,
                            },
                            {
                              day: "2026-10-04",
                              value: null,
                            },
                            {
                              day: "2026-10-05",
                              value: null,
                            },
                            {
                              day: "2026-10-06",
                              value: null,
                            },
                            {
                              day: "2026-10-07",
                              value: null,
                            },
                            {
                              day: "2026-10-08",
                              value: 71,
                            },
                            {
                              day: "2026-10-09",
                              value: null,
                            },
                            {
                              day: "2026-10-10",
                              value: null,
                            },
                            {
                              day: "2026-10-11",
                              value: null,
                            },
                            {
                              day: "2026-10-12",
                              value: null,
                            },
                            {
                              day: "2026-10-13",
                              value: null,
                            },
                            {
                              day: "2026-10-14",
                              value: 71,
                            },
                            {
                              day: "2026-10-15",
                              value: null,
                            },
                            {
                              day: "2026-10-16",
                              value: null,
                            },
                            {
                              day: "2026-10-17",
                              value: null,
                            },
                            {
                              day: "2026-10-18",
                              value: null,
                            },
                            {
                              day: "2026-10-19",
                              value: null,
                            },
                            {
                              day: "2026-10-20",
                              value: 71,
                            },
                            {
                              day: "2026-10-21",
                              value: null,
                            },
                            {
                              day: "2026-10-22",
                              value: null,
                            },
                            {
                              day: "2026-10-23",
                              value: null,
                            },
                            {
                              day: "2026-10-24",
                              value: null,
                            },
                            {
                              day: "2026-10-25",
                              value: null,
                            },
                            {
                              day: "2026-10-26",
                              value: 71,
                            },
                            {
                              day: "2026-10-27",
                              value: null,
                            },
                            {
                              day: "2026-10-28",
                              value: null,
                            },
                            {
                              day: "2026-10-29",
                              value: null,
                            },
                            {
                              day: "2026-10-30",
                              value: null,
                            },
                            {
                              day: "2026-10-31",
                              value: null,
                            },
                            {
                              day: "2026-11-01",
                              value: null,
                            },
                            {
                              day: "2026-11-02",
                              value: null,
                            },
                            {
                              day: "2026-11-03",
                              value: null,
                            },
                            {
                              day: "2026-11-04",
                              value: null,
                            },
                            {
                              day: "2026-11-05",
                              value: null,
                            },
                            {
                              day: "2026-11-06",
                              value: null,
                            },
                            {
                              day: "2026-11-07",
                              value: null,
                            },
                            {
                              day: "2026-11-08",
                              value: null,
                            },
                            {
                              day: "2026-11-09",
                              value: null,
                            },
                            {
                              day: "2026-11-10",
                              value: null,
                            },
                            {
                              day: "2026-11-11",
                              value: null,
                            },
                            {
                              day: "2026-11-12",
                              value: null,
                            },
                            {
                              day: "2026-11-13",
                              value: null,
                            },
                            {
                              day: "2026-11-14",
                              value: null,
                            },
                            {
                              day: "2026-11-15",
                              value: null,
                            },
                            {
                              day: "2026-11-16",
                              value: null,
                            },
                            {
                              day: "2026-11-17",
                              value: null,
                            },
                            {
                              day: "2026-11-18",
                              value: null,
                            },
                            {
                              day: "2026-11-19",
                              value: null,
                            },
                            {
                              day: "2026-11-20",
                              value: null,
                            },
                            {
                              day: "2026-11-21",
                              value: null,
                            },
                            {
                              day: "2026-11-22",
                              value: null,
                            },
                            {
                              day: "2026-11-23",
                              value: null,
                            },
                            {
                              day: "2026-11-24",
                              value: null,
                            },
                            {
                              day: "2026-11-25",
                              value: null,
                            },
                            {
                              day: "2026-11-26",
                              value: null,
                            },
                            {
                              day: "2026-11-27",
                              value: null,
                            },
                            {
                              day: "2026-11-28",
                              value: null,
                            },
                            {
                              day: "2026-11-29",
                              value: 70.1,
                            },
                            {
                              day: "2026-11-30",
                              value: 70.1,
                            },
                          ],
                          reference: {
                            value: 68,
                            label: "体重目标",
                          },
                          inspect: true,
                          connect_observed: false,
                          type: "sparkline",
                        },
                        {
                          text: "趋势由原生七日测量计算；缺测趋势保持断开。",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "实测日期",
                  type: "card",
                  children: [
                    {
                      text: "第 1–8 / 共 13 次实测",
                      type: "text",
                    },
                    {
                      label: "2026-11-29 · 69.9 kg",
                      action: "weight-day-2026-11-29",
                      payload: {
                        day: "2026-11-29",
                      },
                      type: "button",
                    },
                    {
                      label: "2026-11-27 · 70.0 kg",
                      action: "weight-day-2026-11-27",
                      payload: {
                        day: "2026-11-27",
                      },
                      type: "button",
                    },
                    {
                      label: "2026-11-24 · 70.5 kg",
                      action: "weight-day-2026-11-24",
                      payload: {
                        day: "2026-11-24",
                      },
                      type: "button",
                    },
                    {
                      label: "2026-10-26 · 71.0 kg",
                      action: "weight-day-2026-10-26",
                      payload: {
                        day: "2026-10-26",
                      },
                      type: "button",
                    },
                    {
                      label: "2026-10-20 · 71.0 kg",
                      action: "weight-day-2026-10-20",
                      payload: {
                        day: "2026-10-20",
                      },
                      type: "button",
                    },
                    {
                      label: "2026-10-14 · 71.0 kg",
                      action: "weight-day-2026-10-14",
                      payload: {
                        day: "2026-10-14",
                      },
                      type: "button",
                    },
                    {
                      label: "2026-10-08 · 71.0 kg",
                      action: "weight-day-2026-10-08",
                      payload: {
                        day: "2026-10-08",
                      },
                      type: "button",
                    },
                    {
                      label: "2026-10-02 · 71.0 kg",
                      action: "weight-day-2026-10-02",
                      payload: {
                        day: "2026-10-02",
                      },
                      type: "button",
                    },
                    {
                      label: "下一页实测",
                      action: "weight-next",
                      payload: {
                        offset: 8,
                      },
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
