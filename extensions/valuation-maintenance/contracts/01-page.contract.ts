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
        views: [
          {
            slot: "extension-page",
            view: {
              title: "估值维护",
              type: "card",
              children: [
                {
                  text: "查看实际保存的汇率、收盘价版本与估值来源；修改和刷新由原生流程处理。",
                  type: "text",
                },
                {
                  label: "打开价格与汇率",
                  action: "open-valuation",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-page-open-valuation",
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
      event: {
        type: "action",
        id: "open-valuation",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "open-page",
            route: "valuation",
            params: {
              security: "",
              currency: "",
              section: "rates",
            },
          },
        },
      },
    },
  },
]);
