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
          id: "pending",
          query: {
            type: "service-call",
            provider: "daily-checklist",
            service: "daily-status",
            version: "1.0.0",
            input: {
              day: "2026-12-05",
              done: false,
            },
          },
        },
        state: {
          day: "2026-12-05",
        },
      },
    },
  },
  {
    id: "view-page-pending-query",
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
          day: "2026-12-05",
        },
      },
      event: {
        type: "query-result",
        id: "pending",
        query: "service-call",
        value: {
          provider: "daily-checklist",
          service: "daily-status",
          version: "1.0.0",
          input: {
            day: "2026-12-05",
            done: false,
          },
          value: {
            count: 3,
          },
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "done",
          query: {
            type: "service-call",
            provider: "daily-checklist",
            service: "daily-status",
            version: "1.0.0",
            input: {
              day: "2026-12-05",
              done: true,
            },
          },
        },
        state: {
          day: "2026-12-05",
          "pending-count": 3,
          "pending-day": "2026-12-05",
        },
      },
    },
  },
  {
    id: "view-page-completed-summary",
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
          day: "2026-12-05",
          "pending-count": 3,
          "pending-day": "2026-12-05",
        },
      },
      event: {
        type: "query-result",
        id: "done",
        query: "service-call",
        value: {
          provider: "daily-checklist",
          service: "daily-status",
          version: "1.0.0",
          input: {
            day: "2026-12-05",
            done: true,
          },
          value: {
            count: 2,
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
                  title: "清单进度",
                  children: [
                    {
                      type: "text",
                      text: "2026-12-05",
                    },
                    {
                      type: "control",
                      control: {
                        key: "day",
                        binding: "state",
                        label: "查看日期",
                        value: "2026-12-05",
                        spec: {
                          type: "date",
                          min: "1900-01-01",
                          max: "2100-12-31",
                        },
                      },
                    },
                    {
                      type: "button",
                      label: "前一天",
                      action: "day-prev",
                      payload: {
                        day: "2026-12-04",
                      },
                    },
                    {
                      type: "button",
                      label: "后一天",
                      action: "day-next",
                      payload: {
                        day: "2026-12-06",
                      },
                    },
                    {
                      type: "metric",
                      value: "2 / 5",
                      caption: "已完成 / 全部事项",
                    },
                    {
                      type: "progress",
                      label: "完成进度",
                      value: 2,
                      max: 5,
                    },
                    {
                      type: "list",
                      items: [
                        {
                          title: "待完成",
                          value: "3 项",
                        },
                        {
                          title: "已完成",
                          value: "2 项",
                        },
                        {
                          title: "全部事项",
                          value: "5 项",
                        },
                      ],
                    },
                    {
                      type: "text",
                      text: "数量来自每日清单的只读服务，不读取事项名称或其他私有字段。",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          day: "2026-12-05",
        },
      },
    },
  },
  {
    id: "view-page-previous-day",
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
          day: "2026-12-05",
          "pending-count": 3,
          "pending-day": "2026-12-05",
        },
      },
      event: {
        type: "action",
        id: "day-prev",
        payload: {
          day: "2026-12-04",
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "pending",
          query: {
            type: "service-call",
            provider: "daily-checklist",
            service: "daily-status",
            version: "1.0.0",
            input: {
              day: "2026-12-04",
              done: false,
            },
          },
        },
        state: {
          day: "2026-12-04",
        },
      },
    },
  },
  {
    id: "view-page-empty-completed-summary",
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
          day: "2026-12-05",
          "pending-count": 0,
          "pending-day": "2026-12-05",
        },
      },
      event: {
        type: "query-result",
        id: "done",
        query: "service-call",
        value: {
          provider: "daily-checklist",
          service: "daily-status",
          version: "1.0.0",
          input: {
            day: "2026-12-05",
            done: true,
          },
          value: {
            count: 0,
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
                  title: "清单进度",
                  children: [
                    {
                      type: "text",
                      text: "2026-12-05",
                    },
                    {
                      type: "control",
                      control: {
                        key: "day",
                        binding: "state",
                        label: "查看日期",
                        value: "2026-12-05",
                        spec: {
                          type: "date",
                          min: "1900-01-01",
                          max: "2100-12-31",
                        },
                      },
                    },
                    {
                      type: "button",
                      label: "前一天",
                      action: "day-prev",
                      payload: {
                        day: "2026-12-04",
                      },
                    },
                    {
                      type: "button",
                      label: "后一天",
                      action: "day-next",
                      payload: {
                        day: "2026-12-06",
                      },
                    },
                    {
                      type: "metric",
                      value: "0 / 0",
                      caption: "已完成 / 全部事项",
                    },
                    {
                      type: "text",
                      text: "当日没有事项。",
                    },
                    {
                      type: "list",
                      items: [
                        {
                          title: "待完成",
                          value: "0 项",
                        },
                        {
                          title: "已完成",
                          value: "0 项",
                        },
                        {
                          title: "全部事项",
                          value: "0 项",
                        },
                      ],
                    },
                    {
                      type: "text",
                      text: "数量来自每日清单的只读服务，不读取事项名称或其他私有字段。",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          day: "2026-12-05",
        },
      },
    },
  },
]);
