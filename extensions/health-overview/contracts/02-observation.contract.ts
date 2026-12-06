import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-observation-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "observation",
          params: {
            day: "2026-12-05",
          },
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "observation",
          query: {
            type: "health",
            from: "2026-12-05",
            to: "2026-12-05",
          },
        },
      },
    },
  },
  {
    id: "view-observation-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "observation",
          params: {
            day: "2026-12-05",
          },
        },
        storage: {},
      },
      event: {
        type: "query-result",
        id: "observation",
        query: "health",
        value: {
          from: "2026-12-05",
          to: "2026-12-05",
          series: {
            weight: [
              {
                day: "2026-12-05",
                kg: 71.6,
              },
            ],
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
                  title: "当日健康记录",
                  children: [
                    {
                      type: "text",
                      text: "2026-12-05",
                    },
                    {
                      type: "metric",
                      value: "71.6 kg",
                      caption: "实测体重",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "饮食记录",
                  children: [
                    {
                      type: "text",
                      text: "当日没有饮食记录。",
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
