import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "tool-default-estimate",
    type: "tool",
    case: {
      tool_id: "today-estimate",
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
        text: "Derived from today’s recorded events/coffee and owner-set estimates. This is not measured caffeine or medical advice.",
        facts: [
          {
            id: "coffee-cups",
            label: "今日记录咖啡（杯）",
            value: 2,
            unit: "count",
          },
          {
            id: "estimated-caffeine",
            label: "今日咖啡因估算",
            value: 190,
            unit: "milligrams",
          },
          {
            id: "personal-limit",
            label: "个人设定每日上限",
            value: 250,
            unit: "milligrams",
          },
          {
            id: "caffeine-per-cup",
            label: "每杯咖啡因估算",
            value: 95,
            unit: "milligrams_per_cup",
          },
        ],
      },
    },
  },
  {
    id: "tool-custom-estimate",
    type: "tool",
    case: {
      tool_id: "today-estimate",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "today",
        },
        storage: {
          limitMg: 275,
          mgPerCup: 100,
        },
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
        text: "Derived from today’s recorded events/coffee and owner-set estimates. This is not measured caffeine or medical advice.",
        facts: [
          {
            id: "coffee-cups",
            label: "今日记录咖啡（杯）",
            value: 2,
            unit: "count",
          },
          {
            id: "estimated-caffeine",
            label: "今日咖啡因估算",
            value: 200,
            unit: "milligrams",
          },
          {
            id: "personal-limit",
            label: "个人设定每日上限",
            value: 275,
            unit: "milligrams",
          },
          {
            id: "caffeine-per-cup",
            label: "每杯咖啡因估算",
            value: 100,
            unit: "milligrams_per_cup",
          },
        ],
      },
    },
  },
]);
