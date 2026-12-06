import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-closed-holdings-list",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "closed-holdings",
          params: {},
        },
        storage: {},
      },
      event: {
        type: "query-result",
        id: "archive",
        query: "asset-archive",
        value: {
          kind: "closed-holdings",
          page: {
            offset: 0,
            limit: 8,
            total: 2,
            items: [
              {
                type: "holding",
                id: "closed-fund",
                name: "已清仓基金",
                currency: "CNY",
                closed_at: "2026-12-04T15:00:00",
              },
              {
                type: "holding",
                id: "closed-overseas",
                name: "海外股票",
                currency: "USD",
                closed_at: "2026-11-11T13:00:00",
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
              title: "清仓持仓",
              type: "card",
              children: [
                {
                  type: "stack",
                  children: [
                    {
                      label: "已清仓基金",
                      action: "holding-0",
                      payload: {
                        id: "closed-fund",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "清仓日期",
                          sub: "CNY",
                          value: "2026-12-04",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  type: "stack",
                  children: [
                    {
                      label: "海外股票",
                      action: "holding-1",
                      payload: {
                        id: "closed-overseas",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "清仓日期",
                          sub: "USD",
                          value: "2026-11-11",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  text: "第 1–2 个 / 共 2 个持仓",
                  type: "text",
                },
                {
                  label: "打开原生列表",
                  action: "archive-native",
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
    id: "view-closed-holdings-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "closed-holdings",
          params: {},
        },
        storage: {},
      },
      event: {
        type: "action",
        id: "holding-0",
        payload: {
          id: "closed-fund",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "open-holding",
            id: "closed-fund",
          },
        },
      },
    },
  },
  {
    id: "view-closed-holdings-native",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "closed-holdings",
          params: {},
        },
        storage: {},
      },
      event: {
        type: "action",
        id: "archive-native",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "open-native-asset-archive",
            kind: "closed-holdings",
          },
        },
      },
    },
  },
]);
