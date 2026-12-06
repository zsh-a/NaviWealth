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
          id: "journal",
          query: {
            type: "private-rows",
            table: "activity",
            index: "by-day",
            equals: {},
            page: {
              offset: 0,
              limit: 8,
            },
            descending: true,
          },
        },
        state: {
          category: "all",
          "query-key": "all",
          offset: 0,
          "delete-id": null,
        },
      },
    },
  },
  {
    id: "view-page-journal",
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
          category: "all",
          "query-key": "all",
          offset: 0,
          "delete-id": null,
        },
      },
      event: {
        type: "query-result",
        id: "journal",
        query: "private-rows",
        value: {
          table: "activity",
          index: "by-day",
          equals: {},
          descending: true,
          page: {
            offset: 0,
            limit: 8,
            total: 2,
            items: [
              {
                id: "00000000000000000000000000000001",
                values: {
                  day: "2026-12-05",
                  kind: "record-confirmed",
                  count: 3,
                  kinds: "transaction,weight",
                },
              },
              {
                id: "00000000000000000000000000000002",
                values: {
                  day: "2026-12-04",
                  kind: "import-committed",
                  count: 12,
                  kinds: null,
                },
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
                  title: "记录活动",
                  children: [
                    {
                      type: "text",
                      text: "事件观察已开启。确认记录或导入后，只有你应用建议，活动摘要才会保存。",
                    },
                    {
                      type: "text",
                      text: "只保留活动日期、类型和数量，不读取金额、食物、身体数值或对话内容。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "category",
                        binding: "state",
                        label: "活动类型",
                        value: "all",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "all",
                              label: "全部",
                            },
                            {
                              value: "record-confirmed",
                              label: "记录确认",
                            },
                            {
                              value: "import-committed",
                              label: "账单导入",
                            },
                          ],
                        },
                      },
                    },
                  ],
                },
                {
                  type: "card",
                  title: "已保存日志",
                  children: [
                    {
                      type: "text",
                      text: "共 2 条活动",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "list",
                          items: [
                            {
                              title: "记录确认",
                              value: "3 条",
                              sub: "2026-12-05",
                            },
                          ],
                        },
                        {
                          type: "text",
                          text: "记录类型：交易、体重",
                        },
                        {
                          type: "button",
                          label: "删除日志",
                          action: "ask-delete-0",
                          payload: {
                            id: "00000000000000000000000000000001",
                          },
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "list",
                          items: [
                            {
                              title: "账单导入",
                              value: "12 条",
                              sub: "2026-12-04",
                            },
                          ],
                        },
                        {
                          type: "button",
                          label: "删除日志",
                          action: "ask-delete-1",
                          payload: {
                            id: "00000000000000000000000000000002",
                          },
                        },
                      ],
                    },
                    {
                      type: "text",
                      text: "第 1–2 条 / 共 2 条",
                    },
                    {
                      type: "text",
                      text: "按活动日期排序，同一天内不表示先后顺序。",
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
    id: "view-page-filter-imports",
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
          category: "import-committed",
          "query-key": "all",
          offset: 8,
          "delete-id": null,
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "journal",
          query: {
            type: "private-rows",
            table: "activity",
            index: "by-kind",
            equals: {
              kind: "import-committed",
            },
            page: {
              offset: 0,
              limit: 8,
            },
            descending: true,
          },
        },
        state: {
          category: "import-committed",
          "query-key": "import-committed",
          offset: 0,
          "delete-id": null,
        },
      },
    },
  },
  {
    id: "view-page-deletion-preview",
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
          category: "all",
          "query-key": "all",
          offset: 0,
          "delete-id": "00000000000000000000000000000001",
        },
      },
      event: {
        type: "query-result",
        id: "journal",
        query: "private-rows",
        value: {
          table: "activity",
          index: "by-day",
          equals: {},
          descending: true,
          page: {
            offset: 0,
            limit: 8,
            total: 2,
            items: [
              {
                id: "00000000000000000000000000000001",
                values: {
                  day: "2026-12-05",
                  kind: "record-confirmed",
                  count: 3,
                  kinds: "transaction,weight",
                },
              },
              {
                id: "00000000000000000000000000000002",
                values: {
                  day: "2026-12-04",
                  kind: "import-committed",
                  count: 12,
                  kinds: null,
                },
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
                  title: "记录活动",
                  children: [
                    {
                      type: "text",
                      text: "事件观察已开启。确认记录或导入后，只有你应用建议，活动摘要才会保存。",
                    },
                    {
                      type: "text",
                      text: "只保留活动日期、类型和数量，不读取金额、食物、身体数值或对话内容。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "category",
                        binding: "state",
                        label: "活动类型",
                        value: "all",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "all",
                              label: "全部",
                            },
                            {
                              value: "record-confirmed",
                              label: "记录确认",
                            },
                            {
                              value: "import-committed",
                              label: "账单导入",
                            },
                          ],
                        },
                      },
                    },
                  ],
                },
                {
                  type: "card",
                  title: "已保存日志",
                  children: [
                    {
                      type: "text",
                      text: "共 2 条活动",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "list",
                          items: [
                            {
                              title: "记录确认",
                              value: "3 条",
                              sub: "2026-12-05",
                            },
                          ],
                        },
                        {
                          type: "text",
                          text: "记录类型：交易、体重",
                        },
                        {
                          type: "text",
                          text: "删除这条已保存的活动摘要？原始记录不会改变。",
                        },
                        {
                          type: "button",
                          label: "确认删除日志",
                          action: "confirm-delete",
                          payload: {
                            id: "00000000000000000000000000000001",
                          },
                        },
                        {
                          type: "button",
                          label: "取消删除",
                          action: "cancel-delete",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "list",
                          items: [
                            {
                              title: "账单导入",
                              value: "12 条",
                              sub: "2026-12-04",
                            },
                          ],
                        },
                        {
                          type: "button",
                          label: "删除日志",
                          action: "ask-delete-1",
                          payload: {
                            id: "00000000000000000000000000000002",
                          },
                        },
                      ],
                    },
                    {
                      type: "text",
                      text: "第 1–2 条 / 共 2 条",
                    },
                    {
                      type: "text",
                      text: "按活动日期排序，同一天内不表示先后顺序。",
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
    id: "view-page-confirm-delete",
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
          category: "all",
          "query-key": "all",
          offset: 0,
          "delete-id": "00000000000000000000000000000001",
        },
      },
      event: {
        type: "action",
        id: "confirm-delete",
        payload: {
          id: "00000000000000000000000000000001",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "private-transaction",
            operations: [
              {
                type: "delete",
                table: "activity",
                id: "00000000000000000000000000000001",
              },
            ],
          },
        },
      },
    },
  },
]);
