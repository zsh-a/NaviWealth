import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-page-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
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
              title: "资产估算历史",
              type: "card",
              children: [
                {
                  text: "按账本、持仓与当时已知汇率重新计算历史日期的净资产。",
                  type: "text",
                },
                {
                  label: "查看资产估算历史",
                  action: "open-history",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
]);
