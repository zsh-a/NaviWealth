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
              title: "净值快照",
              type: "card",
              children: [
                {
                  text: "查看每次实际留存的净资产及当时的账户、持仓和汇率。后续账本或行情的变化不会修改已经保存的快照。",
                  type: "text",
                },
                {
                  label: "打开净值快照",
                  action: "open-snapshots",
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
    id: "view-page-open-snapshots",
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
      event: {
        type: "action",
        id: "open-snapshots",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "open-page",
            route: "snapshots",
            params: {},
          },
        },
      },
    },
  },
]);
