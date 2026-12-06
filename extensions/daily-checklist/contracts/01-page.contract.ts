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
          id: "tasks",
          query: {
            type: "private-rows",
            table: "tasks",
            index: "by-day",
            equals: {
              day: "2026-12-05",
            },
            page: {
              offset: 0,
              limit: 8,
            },
            descending: false,
          },
        },
        state: {
          day: "2026-12-05",
          status: "all",
          "query-key": "2026-12-05/all",
          offset: 0,
        },
      },
    },
  },
  {
    id: "view-page-list",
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
          status: "all",
          "query-key": "2026-12-05/all",
          offset: 0,
        },
      },
      event: {
        type: "query-result",
        id: "tasks",
        query: "private-rows",
        value: {
          table: "tasks",
          index: "by-day",
          equals: {
            day: "2026-12-05",
          },
          descending: false,
          page: {
            offset: 0,
            limit: 8,
            total: 9,
            items: [
              {
                id: "2026-12-05:写日记",
                values: {
                  key: "2026-12-05:写日记",
                  day: "2026-12-05",
                  title: "写日记",
                  done: false,
                },
              },
              {
                id: "2026-12-05:准备午餐",
                values: {
                  key: "2026-12-05:准备午餐",
                  day: "2026-12-05",
                  title: "准备午餐",
                  done: false,
                },
              },
              {
                id: "2026-12-05:喝水",
                values: {
                  key: "2026-12-05:喝水",
                  day: "2026-12-05",
                  title: "喝水",
                  done: false,
                },
              },
              {
                id: "2026-12-05:散步",
                values: {
                  key: "2026-12-05:散步",
                  day: "2026-12-05",
                  title: "散步",
                  done: false,
                },
              },
              {
                id: "2026-12-05:整理桌面",
                values: {
                  key: "2026-12-05:整理桌面",
                  day: "2026-12-05",
                  title: "整理桌面",
                  done: false,
                },
              },
              {
                id: "2026-12-05:读书",
                values: {
                  key: "2026-12-05:读书",
                  day: "2026-12-05",
                  title: "读书",
                  done: false,
                },
              },
              {
                id: "2026-12-05:拉伸",
                values: {
                  key: "2026-12-05:拉伸",
                  day: "2026-12-05",
                  title: "拉伸",
                  done: true,
                },
              },
              {
                id: "2026-12-05:洗衣",
                values: {
                  key: "2026-12-05:洗衣",
                  day: "2026-12-05",
                  title: "洗衣",
                  done: true,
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
                  title: "每日清单",
                  children: [
                    {
                      type: "metric",
                      value: "2026-12-05",
                      caption: "今天",
                    },
                    {
                      type: "control",
                      control: {
                        key: "day",
                        binding: "state",
                        label: "清单日期",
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
                      type: "control",
                      control: {
                        key: "status",
                        binding: "state",
                        label: "状态筛选",
                        value: "all",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "all",
                              label: "全部",
                            },
                            {
                              value: "pending",
                              label: "待完成",
                            },
                            {
                              value: "done",
                              label: "已完成",
                            },
                          ],
                        },
                      },
                    },
                    {
                      type: "button",
                      label: "添加事项",
                      action: "open-create",
                      payload: {
                        day: "2026-12-05",
                      },
                    },
                  ],
                },
                {
                  type: "card",
                  title: "事项",
                  children: [
                    {
                      type: "text",
                      text: "共 9 项",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "写日记",
                          action: "task-detail-0",
                          payload: {
                            id: "2026-12-05:写日记",
                          },
                        },
                        {
                          type: "text",
                          text: "待完成",
                        },
                        {
                          type: "button",
                          label: "标记完成",
                          action: "task-toggle-0",
                          payload: {
                            row: {
                              id: "2026-12-05:写日记",
                              values: {
                                key: "2026-12-05:写日记",
                                day: "2026-12-05",
                                title: "写日记",
                                done: true,
                              },
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "准备午餐",
                          action: "task-detail-1",
                          payload: {
                            id: "2026-12-05:准备午餐",
                          },
                        },
                        {
                          type: "text",
                          text: "待完成",
                        },
                        {
                          type: "button",
                          label: "标记完成",
                          action: "task-toggle-1",
                          payload: {
                            row: {
                              id: "2026-12-05:准备午餐",
                              values: {
                                key: "2026-12-05:准备午餐",
                                day: "2026-12-05",
                                title: "准备午餐",
                                done: true,
                              },
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "喝水",
                          action: "task-detail-2",
                          payload: {
                            id: "2026-12-05:喝水",
                          },
                        },
                        {
                          type: "text",
                          text: "待完成",
                        },
                        {
                          type: "button",
                          label: "标记完成",
                          action: "task-toggle-2",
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
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "散步",
                          action: "task-detail-3",
                          payload: {
                            id: "2026-12-05:散步",
                          },
                        },
                        {
                          type: "text",
                          text: "待完成",
                        },
                        {
                          type: "button",
                          label: "标记完成",
                          action: "task-toggle-3",
                          payload: {
                            row: {
                              id: "2026-12-05:散步",
                              values: {
                                key: "2026-12-05:散步",
                                day: "2026-12-05",
                                title: "散步",
                                done: true,
                              },
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "整理桌面",
                          action: "task-detail-4",
                          payload: {
                            id: "2026-12-05:整理桌面",
                          },
                        },
                        {
                          type: "text",
                          text: "待完成",
                        },
                        {
                          type: "button",
                          label: "标记完成",
                          action: "task-toggle-4",
                          payload: {
                            row: {
                              id: "2026-12-05:整理桌面",
                              values: {
                                key: "2026-12-05:整理桌面",
                                day: "2026-12-05",
                                title: "整理桌面",
                                done: true,
                              },
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "读书",
                          action: "task-detail-5",
                          payload: {
                            id: "2026-12-05:读书",
                          },
                        },
                        {
                          type: "text",
                          text: "待完成",
                        },
                        {
                          type: "button",
                          label: "标记完成",
                          action: "task-toggle-5",
                          payload: {
                            row: {
                              id: "2026-12-05:读书",
                              values: {
                                key: "2026-12-05:读书",
                                day: "2026-12-05",
                                title: "读书",
                                done: true,
                              },
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "拉伸",
                          action: "task-detail-6",
                          payload: {
                            id: "2026-12-05:拉伸",
                          },
                        },
                        {
                          type: "text",
                          text: "已完成",
                        },
                        {
                          type: "button",
                          label: "重新打开",
                          action: "task-toggle-6",
                          payload: {
                            row: {
                              id: "2026-12-05:拉伸",
                              values: {
                                key: "2026-12-05:拉伸",
                                day: "2026-12-05",
                                title: "拉伸",
                                done: false,
                              },
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          type: "button",
                          label: "洗衣",
                          action: "task-detail-7",
                          payload: {
                            id: "2026-12-05:洗衣",
                          },
                        },
                        {
                          type: "text",
                          text: "已完成",
                        },
                        {
                          type: "button",
                          label: "重新打开",
                          action: "task-toggle-7",
                          payload: {
                            row: {
                              id: "2026-12-05:洗衣",
                              values: {
                                key: "2026-12-05:洗衣",
                                day: "2026-12-05",
                                title: "洗衣",
                                done: false,
                              },
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "text",
                      text: "第 1–8 项 / 共 9 项",
                    },
                    {
                      type: "button",
                      label: "下一页事项",
                      action: "tasks-next",
                      payload: {
                        offset: 8,
                      },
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
    id: "view-page-next",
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
          status: "done",
          "query-key": "2026-12-05/done",
          offset: 0,
        },
      },
      event: {
        type: "action",
        id: "tasks-next",
        payload: {
          offset: 8,
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "tasks",
          query: {
            type: "private-rows",
            table: "tasks",
            index: "by-day",
            equals: {
              day: "2026-12-05",
              done: true,
            },
            page: {
              offset: 8,
              limit: 8,
            },
            descending: false,
          },
        },
        state: {
          day: "2026-12-05",
          status: "done",
          "query-key": "2026-12-05/done",
          offset: 8,
        },
      },
    },
  },
]);
