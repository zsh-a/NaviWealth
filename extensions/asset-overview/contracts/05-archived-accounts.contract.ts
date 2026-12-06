import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-archived-accounts-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "archived-accounts",
          params: {},
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "archive",
          query: {
            type: "asset-archive",
            kind: "archived-accounts",
            page: {
              offset: 0,
              limit: 8,
            },
          },
        },
      },
    },
  },
  {
    id: "view-archived-accounts-list",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "archived-accounts",
          params: {},
        },
        storage: {},
      },
      event: {
        type: "query-result",
        id: "archive",
        query: "asset-archive",
        value: {
          kind: "archived-accounts",
          page: {
            offset: 0,
            limit: 8,
            total: 9,
            items: [
              {
                type: "account",
                id: "负债:信用卡",
                name: "信用卡",
                currency: "CNY",
                balance_minor: "-12345",
                kind: "liability",
                purpose: "消费信用",
              },
              {
                type: "account",
                id: "资产/USD:海外账户",
                name: "海外账户",
                currency: "USD",
                balance_minor: "5000",
                kind: "asset",
                purpose: "银行账户",
              },
              {
                type: "account",
                id: "资产:停用账户 1",
                name: "停用账户 1",
                currency: "CNY",
                balance_minor: "9007199254740993",
                kind: "asset",
                purpose: "现金",
              },
              {
                type: "account",
                id: "资产:停用账户 2",
                name: "停用账户 2",
                currency: "CNY",
                balance_minor: "200",
                kind: "asset",
                purpose: "现金",
              },
              {
                type: "account",
                id: "资产:停用账户 3",
                name: "停用账户 3",
                currency: "CNY",
                balance_minor: "300",
                kind: "asset",
                purpose: "现金",
              },
              {
                type: "account",
                id: "资产:停用账户 4",
                name: "停用账户 4",
                currency: "CNY",
                balance_minor: "400",
                kind: "asset",
                purpose: "现金",
              },
              {
                type: "account",
                id: "资产:未观察账户",
                name: "未观察账户",
                currency: "CNY",
                balance_minor: null,
                kind: "asset",
                purpose: "资产账户",
              },
              {
                type: "account",
                id: "资产:核对零账户",
                name: "核对零账户",
                currency: "CNY",
                balance_minor: "0",
                kind: "asset",
                purpose: "银行账户",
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
              title: "已停用账户",
              type: "card",
              children: [
                {
                  type: "stack",
                  children: [
                    {
                      label: "信用卡",
                      action: "account-0",
                      payload: {
                        id: "负债:信用卡",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "负债余额",
                          sub: "消费信用 · CNY",
                          value: "CNY −123.45",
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
                      label: "海外账户",
                      action: "account-1",
                      payload: {
                        id: "资产/USD:海外账户",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "资产余额",
                          sub: "银行账户 · USD",
                          value: "USD 50.00",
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
                      label: "停用账户 1",
                      action: "account-2",
                      payload: {
                        id: "资产:停用账户 1",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "资产余额",
                          sub: "现金 · CNY",
                          value: "CNY 90,071,992,547,409.93",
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
                      label: "停用账户 2",
                      action: "account-3",
                      payload: {
                        id: "资产:停用账户 2",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "资产余额",
                          sub: "现金 · CNY",
                          value: "CNY 2.00",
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
                      label: "停用账户 3",
                      action: "account-4",
                      payload: {
                        id: "资产:停用账户 3",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "资产余额",
                          sub: "现金 · CNY",
                          value: "CNY 3.00",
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
                      label: "停用账户 4",
                      action: "account-5",
                      payload: {
                        id: "资产:停用账户 4",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "资产余额",
                          sub: "现金 · CNY",
                          value: "CNY 4.00",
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
                      label: "未观察账户",
                      action: "account-6",
                      payload: {
                        id: "资产:未观察账户",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "资产余额",
                          sub: "资产账户 · CNY",
                          value: "尚无确认余额",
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
                      label: "核对零账户",
                      action: "account-7",
                      payload: {
                        id: "资产:核对零账户",
                      },
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "资产余额",
                          sub: "银行账户 · CNY",
                          value: "CNY 0.00",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  text: "第 1–8 个 / 共 9 个账户",
                  type: "text",
                },
                {
                  label: "下一页",
                  action: "archive-next",
                  payload: {
                    offset: 8,
                  },
                  type: "button",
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
    id: "view-archived-accounts-next",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "archived-accounts",
          params: {},
        },
        storage: {},
      },
      event: {
        type: "action",
        id: "archive-next",
        payload: {
          offset: 8,
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "archive",
          query: {
            type: "asset-archive",
            kind: "archived-accounts",
            page: {
              offset: 8,
              limit: 8,
            },
          },
        },
        state: {
          "archive-offset": 8,
        },
      },
    },
  },
  {
    id: "view-archived-accounts-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "archived-accounts",
          params: {},
        },
        storage: {},
      },
      event: {
        type: "action",
        id: "account-0",
        payload: {
          id: "负债:信用卡",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "open-account",
            id: "负债:信用卡",
          },
        },
      },
    },
  },
]);
