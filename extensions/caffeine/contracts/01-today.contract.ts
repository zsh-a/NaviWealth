import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-today-estimate",
    type: "view",
    case: {
      slot: "today-cards",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "today",
        },
        storage: {},
        shared: [
          {
            provider: "events",
            version: "1.1.0",
            records: [
              {
                kind: {
                  id: "coffee",
                  name: "咖啡",
                  value: {
                    type: "quantity",
                    unit: "杯",
                    step: 1,
                  },
                  pinned: true,
                },
                events: [
                  {
                    extension_id: "events",
                    kind_id: "coffee",
                    day: "2026-12-05",
                    at_ms: 1796461200000,
                    value: {
                      type: "quantity",
                      value: 2,
                    },
                  },
                ],
              },
            ],
            facts: [],
          },
        ],
      },
      expected: {
        views: [
          {
            slot: "today-cards",
            view: {
              type: "card",
              title: "今日咖啡因",
              children: [
                {
                  type: "metric",
                  value: "190 mg",
                  caption: "今日记录 2 杯 · 估算",
                },
                {
                  type: "progress",
                  label: "个人上限（mg）",
                  value: 190,
                  max: 250,
                  over: false,
                },
                {
                  type: "text",
                  text: "按每杯 95 mg 估算 · 来源：今日「咖啡」事件",
                },
              ],
            },
          },
        ],
      },
    },
  },
]);
