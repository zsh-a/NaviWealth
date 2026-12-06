import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-settings-estimate",
    type: "view",
    case: {
      slot: "settings",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "settings",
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
            slot: "settings",
            view: {
              type: "card",
              title: "估算设置",
              children: [
                {
                  type: "control",
                  control: {
                    key: "limitMg",
                    label: "每日个人上限",
                    value: 250,
                    spec: {
                      type: "stepper",
                      min: 50,
                      max: 1000,
                      step: 25,
                      unit: "mg",
                    },
                  },
                },
                {
                  type: "control",
                  control: {
                    key: "mgPerCup",
                    label: "每杯咖啡因",
                    value: 95,
                    spec: {
                      type: "stepper",
                      min: 5,
                      max: 500,
                      step: 5,
                      unit: "mg",
                    },
                  },
                },
                {
                  type: "text",
                  text: "这些是你自行设定的估算参数，不是医疗建议。",
                },
              ],
            },
          },
        ],
      },
    },
  },
]);
