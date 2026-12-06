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
          id: "week",
          query: {
            type: "health",
            from: "2026-11-29",
            to: "2026-12-05",
          },
        },
      },
    },
  },
  {
    id: "view-page-select-month",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          period: "week",
          "weight-entry": "71.2",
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
            type: "health",
            from: "2026-11-06",
            to: "2026-12-05",
          },
        },
        state: {
          period: "month",
          "weight-entry": "71.2",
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
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          period: "week",
          "weight-entry": "71.2",
        },
      },
      event: {
        type: "query-result",
        id: "week",
        query: "health",
        value: {
          from: "2026-11-29",
          to: "2026-12-05",
          series: {
            weight: [
              {
                day: "2026-11-29",
                kg: 72.3,
              },
              {
                day: "2026-12-02",
                kg: 71.9,
              },
              {
                day: "2026-12-05",
                kg: 71.6,
              },
            ],
            nutrition: [
              {
                day: "2026-11-29",
                meals: 2,
                kcal: 1342.5,
                protein_g: 50.5,
                carbs_g: 180.0,
                fat_g: 44.1,
              },
              {
                day: "2026-12-04",
                meals: 3,
                kcal: 1822.0,
                protein_g: 85.0,
                carbs_g: 215.0,
                fat_g: 72.0,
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
                  type: "card",
                  title: "观察区间",
                  children: [
                    {
                      type: "text",
                      text: "2026-11-29 — 2026-12-05",
                    },
                    {
                      type: "button",
                      label: "近 7 天",
                      action: "week",
                    },
                    {
                      type: "button",
                      label: "近 30 天",
                      action: "month",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "体重变化",
                  children: [
                    {
                      type: "metric",
                      value: "71.6 kg",
                      caption: "最近实测 · 2026-12-05",
                    },
                    {
                      type: "sparkline",
                      label: "区间体重",
                      unit: "kg",
                      points: [
                        {
                          day: "2026-11-29",
                          value: 72.3,
                        },
                        {
                          day: "2026-11-30",
                          value: null,
                        },
                        {
                          day: "2026-12-01",
                          value: null,
                        },
                        {
                          day: "2026-12-02",
                          value: 71.9,
                        },
                        {
                          day: "2026-12-03",
                          value: null,
                        },
                        {
                          day: "2026-12-04",
                          value: null,
                        },
                        {
                          day: "2026-12-05",
                          value: 71.6,
                        },
                      ],
                    },
                    {
                      type: "text",
                      text: "共记录 3 天；缺测日不插值。",
                    },
                    {
                      type: "button",
                      label: "查看最近实测详情",
                      action: "observe-weight",
                      payload: {
                        day: "2026-12-05",
                      },
                    },
                  ],
                },
                {
                  type: "card",
                  title: "饮食记录",
                  children: [
                    {
                      type: "list",
                      items: [
                        {
                          title: "2026-12-04",
                          value: "1822.0 kcal",
                          sub: "记录 3 餐 · 蛋白质 85.0 g",
                        },
                        {
                          title: "2026-11-29",
                          value: "1342.5 kcal",
                          sub: "记录 2 餐 · 蛋白质 50.5 g",
                        },
                      ],
                    },
                    {
                      type: "text",
                      text: "共 2 个记录日；未记录日不计为零摄入。",
                    },
                    {
                      type: "button",
                      label: "查看最近饮食详情",
                      action: "observe-nutrition",
                      payload: {
                        day: "2026-12-04",
                      },
                    },
                  ],
                },
                {
                  type: "card",
                  title: "记录体重",
                  children: [
                    {
                      type: "control",
                      control: {
                        key: "weight-entry",
                        label: "实测体重（kg）",
                        value: "71.2",
                        spec: {
                          type: "text",
                          max_chars: 6,
                          allow_empty: true,
                        },
                        binding: "state",
                      },
                    },
                    {
                      type: "button",
                      label: "预览体重草稿",
                      action: "propose-weight",
                    },
                    {
                      type: "text",
                      text: "输入本次实测值（20–400 kg）并保存输入，再预览草稿。健康记录仅在宿主确认后才会保存。",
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
    id: "view-page-propose-weight",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          period: "week",
          "weight-entry": "71.2",
        },
      },
      event: {
        type: "action",
        id: "propose-weight",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "propose-records",
            records: [
              {
                kind: "weight",
                day: "2026-12-05",
                weight_kg: 71.2,
              },
            ],
          },
        },
      },
    },
  },
  {
    id: "view-page-month-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          period: "month",
          "weight-entry": "3000",
        },
      },
      event: {
        type: "query-result",
        id: "month",
        query: "health",
        value: {
          from: "2026-11-06",
          to: "2026-12-05",
          series: {
            weight: [],
            nutrition: [],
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
                  type: "card",
                  title: "观察区间",
                  children: [
                    {
                      type: "text",
                      text: "2026-11-06 — 2026-12-05",
                    },
                    {
                      type: "button",
                      label: "近 7 天",
                      action: "week",
                    },
                    {
                      type: "button",
                      label: "近 30 天",
                      action: "month",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "体重变化",
                  children: [
                    {
                      type: "text",
                      text: "所选区间没有体重记录。",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "饮食记录",
                  children: [
                    {
                      type: "text",
                      text: "所选区间没有饮食记录。",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "记录体重",
                  children: [
                    {
                      type: "control",
                      control: {
                        key: "weight-entry",
                        label: "实测体重（kg）",
                        value: "3000",
                        spec: {
                          type: "text",
                          max_chars: 6,
                          allow_empty: true,
                        },
                        binding: "state",
                      },
                    },
                    {
                      type: "text",
                      text: "输入本次实测值（20–400 kg）并保存输入，再预览草稿。健康记录仅在宿主确认后才会保存。",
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
    id: "view-page-observe-weight",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          period: "week",
          "weight-entry": "71.2",
        },
      },
      event: {
        type: "action",
        id: "observe-weight",
        payload: {
          day: "2026-12-05",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "open-page",
            route: "observation",
            params: {
              day: "2026-12-05",
            },
          },
        },
      },
    },
  },
]);
