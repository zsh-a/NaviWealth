import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-task-detail-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "task-detail",
          params: {
            id: "2026-12-05:喝水",
          },
        },
        storage: {},
        state: {
          "edit-title": "记录饮水",
        },
      },
      event: {
        type: "query-result",
        id: "task",
        query: "private-rows",
        value: {
          table: "tasks",
          index: "by-key",
          equals: {
            key: "2026-12-05:喝水",
          },
          descending: false,
          page: {
            offset: 0,
            limit: 1,
            total: 1,
            items: [
              {
                id: "2026-12-05:喝水",
                values: {
                  key: "2026-12-05:喝水",
                  day: "2026-12-05",
                  title: "喝水",
                  done: false,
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
                  title: "事项详情",
                  children: [
                    {
                      type: "metric",
                      value: "喝水",
                      caption: "2026-12-05 · 待完成",
                    },
                    {
                      type: "button",
                      label: "标记完成",
                      action: "detail-toggle",
                      payload: {
                        row: {
                          id: "2026-12-05:喝水",
                          values: {
                            key: "2026-12-05:喝水",
                            day: "2026-12-05",
                            title: "喝水",
                            done: true,
                          },
                        },
                      },
                    },
                  ],
                },
                {
                  type: "card",
                  title: "修改事项",
                  children: [
                    {
                      type: "control",
                      control: {
                        key: "edit-title",
                        binding: "state",
                        label: "事项名称",
                        value: "记录饮水",
                        spec: {
                          type: "text",
                          max_chars: 40,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "button",
                      label: "保存新名称",
                      action: "task-save",
                      payload: {
                        previousId: "2026-12-05:喝水",
                        row: {
                          id: "2026-12-05:记录饮水",
                          values: {
                            key: "2026-12-05:记录饮水",
                            day: "2026-12-05",
                            title: "记录饮水",
                            done: false,
                          },
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "同一天名称不重复；重名时保留原事项。",
                    },
                    {
                      type: "button",
                      label: "删除事项",
                      action: "task-delete",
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
    id: "view-task-detail-save",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "task-detail",
          params: {
            id: "2026-12-05:喝水",
          },
        },
        storage: {},
        state: {
          "edit-title": "记录饮水",
        },
      },
      event: {
        type: "action",
        id: "task-save",
        payload: {
          previousId: "2026-12-05:喝水",
          row: {
            id: "2026-12-05:记录饮水",
            values: {
              key: "2026-12-05:记录饮水",
              day: "2026-12-05",
              title: "记录饮水",
              done: false,
            },
          },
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
                table: "tasks",
                id: "2026-12-05:喝水",
              },
              {
                type: "insert",
                table: "tasks",
                row: {
                  id: "2026-12-05:记录饮水",
                  values: {
                    key: "2026-12-05:记录饮水",
                    day: "2026-12-05",
                    title: "记录饮水",
                    done: false,
                  },
                },
              },
            ],
          },
        },
      },
    },
  },
  {
    id: "view-task-detail-delete",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "task-detail",
          params: {
            id: "2026-12-05:喝水",
          },
        },
        storage: {},
        state: {
          "confirm-delete": true,
        },
      },
      event: {
        type: "action",
        id: "task-confirm-delete",
        payload: {
          id: "2026-12-05:喝水",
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
                table: "tasks",
                id: "2026-12-05:喝水",
              },
            ],
          },
        },
      },
    },
  },
]);
