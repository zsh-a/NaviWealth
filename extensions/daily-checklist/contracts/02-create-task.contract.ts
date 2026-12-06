import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-create-task-form",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "create-task",
          params: {
            day: "2026-12-05",
          },
        },
        storage: {},
        state: {
          "new-title": "喝水",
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
            total: 0,
            items: [],
          },
        },
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "card",
              title: "添加事项",
              children: [
                {
                  type: "text",
                  text: "2026-12-05",
                },
                {
                  type: "control",
                  control: {
                    key: "new-title",
                    binding: "state",
                    label: "事项名称",
                    value: "喝水",
                    spec: {
                      type: "text",
                      max_chars: 40,
                      allow_empty: true,
                    },
                  },
                },
                {
                  type: "button",
                  label: "添加到清单",
                  action: "task-add",
                  payload: {
                    row: {
                      id: "2026-12-05:喝水",
                      values: {
                        key: "2026-12-05:喝水",
                        day: "2026-12-05",
                        title: "喝水",
                        done: false,
                      },
                    },
                  },
                },
                {
                  type: "text",
                  text: "同一天的事项名称不重复，可返回清单查看。",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-create-task-add",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "create-task",
          params: {
            day: "2026-12-05",
          },
        },
        storage: {},
        state: {
          "new-title": "喝水",
        },
      },
      event: {
        type: "action",
        id: "task-add",
        payload: {
          row: {
            id: "2026-12-05:喝水",
            values: {
              key: "2026-12-05:喝水",
              day: "2026-12-05",
              title: "喝水",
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
                type: "insert",
                table: "tasks",
                row: {
                  id: "2026-12-05:喝水",
                  values: {
                    key: "2026-12-05:喝水",
                    day: "2026-12-05",
                    title: "喝水",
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
]);
