import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-record-calendar-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "record-calendar",
          params: {
            day: "2026-12-05",
          },
        },
        storage: {},
        state: {
          "calendar-day": "2026-12-05",
          "draft-offset": 0,
          "draft-stage": {
            offset: 0,
            limit: 4,
            total: 1,
            items: [
              {
                record: {
                  kind: "draft",
                  id: "draft-1",
                  day: "2026-12-05",
                },
                title: "待审核草稿",
                status: "ready",
                count: 2,
                review: true,
              },
            ],
          },
        },
      },
      event: {
        type: "query-result",
        id: "calendar",
        query: "record-days",
        value: {
          from: "2026-12-01",
          to: "2026-12-05",
          kinds: ["transaction", "meal", "weight", "garmin", "event"],
          index: {
            days: [
              {
                day: "2026-12-01",
                records: 1,
                spending: [],
                kcal: 450,
                weight_kg: null,
                garmin: false,
              },
              {
                day: "2026-12-02",
                records: 1,
                spending: [],
                kcal: null,
                weight_kg: null,
                garmin: false,
              },
              {
                day: "2026-12-03",
                records: 0,
                spending: [],
                kcal: null,
                weight_kg: null,
                garmin: false,
              },
              {
                day: "2026-12-04",
                records: 2,
                spending: [],
                kcal: null,
                weight_kg: 71.6,
                garmin: true,
              },
              {
                day: "2026-12-05",
                records: 2,
                spending: [
                  {
                    currency: "CNY",
                    minor: "1234",
                  },
                ],
                kcal: 320.5,
                weight_kg: null,
                garmin: false,
              },
            ],
            previous: null,
            next: null,
            garmin: {
              connected: true,
              covered: false,
              sync_supported: true,
              state: {
                status: "idle",
              },
              earlier: {
                from: "2026-08-08",
                to: "2026-11-05",
              },
            },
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
                  title: "日期记录数",
                  type: "card",
                  children: [
                    {
                      text: "2026-12-01 — 2026-12-05",
                      type: "text",
                    },
                    {
                      label: "记录日历",
                      unit: "条记录",
                      start: "2026-12-01",
                      values: [1, 1, 0, 2, 2],
                      max: 2,
                      day_actions: [
                        {
                          day: "2026-12-01",
                          action: "day-2026-12-01",
                          payload: {
                            day: "2026-12-01",
                          },
                        },
                        {
                          day: "2026-12-02",
                          action: "day-2026-12-02",
                          payload: {
                            day: "2026-12-02",
                          },
                        },
                        {
                          day: "2026-12-03",
                          action: "day-2026-12-03",
                          payload: {
                            day: "2026-12-03",
                          },
                        },
                        {
                          day: "2026-12-04",
                          action: "day-2026-12-04",
                          payload: {
                            day: "2026-12-04",
                          },
                        },
                        {
                          day: "2026-12-05",
                          action: "day-2026-12-05",
                          payload: {
                            day: "2026-12-05",
                          },
                        },
                      ],
                      type: "calendar-heatmap",
                    },
                    {
                      text: "显示所有正式记录；也可以查看没有记录的日期。",
                      type: "text",
                    },
                    {
                      label: "上个月",
                      action: "calendar-prev",
                      payload: {
                        day: "2026-11-30",
                      },
                      type: "button",
                    },
                    {
                      control: {
                        key: "calendar-day",
                        binding: "state",
                        label: "跳转日期",
                        value: "2026-12-05",
                        spec: {
                          type: "date",
                          min: "2016-11-28",
                          max: "2026-12-05",
                        },
                      },
                      type: "control",
                    },
                    {
                      label: "查看所选日期",
                      action: "calendar-focus",
                      payload: {
                        day: "2026-12-05",
                      },
                      type: "button",
                    },
                  ],
                },
                {
                  title: "待审核草稿",
                  type: "card",
                  children: [
                    {
                      text: "共 1 条待审核草稿",
                      type: "text",
                    },
                    {
                      text: "草稿尚未写入正式记录，独立于日期与筛选条件。",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "待审核草稿",
                          type: "text",
                        },
                        {
                          text: "2026-12-05 · 待确认 · 2 条拟议记录",
                          type: "text",
                        },
                        {
                          label: "继续审核草稿",
                          action: "record-review-0",
                          payload: {
                            record: {
                              kind: "draft",
                              id: "draft-1",
                              day: "2026-12-05",
                            },
                            action: "review",
                          },
                          type: "button",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "Garmin",
                  type: "card",
                  children: [
                    {
                      text: "所选日期尚未完整同步 Garmin 数据。",
                      type: "text",
                    },
                    {
                      label: "同步所选日期",
                      action: "sync-garmin",
                      payload: {
                        from: "2026-12-01",
                        to: "2026-12-05",
                      },
                      type: "button",
                    },
                    {
                      label: "加载更早 Garmin 数据 · 2026-08-08 — 2026-11-05",
                      action: "sync-garmin-earlier",
                      payload: {
                        from: "2026-08-08",
                        to: "2026-11-05",
                      },
                      type: "button",
                    },
                    {
                      label: "Garmin 设置",
                      action: "garmin-settings",
                      type: "button",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "calendar-day": "2026-12-05",
          "draft-offset": 0,
        },
      },
    },
  },
  {
    id: "view-record-calendar-pending",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "record-calendar",
          params: {
            day: "2026-12-05",
          },
        },
        storage: {},
        state: {
          "calendar-day": "2026-12-05",
          "draft-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "pending",
        query: "pending-drafts",
        value: {
          page: {
            offset: 0,
            limit: 4,
            total: 1,
            items: [
              {
                record: {
                  kind: "draft",
                  id: "draft-1",
                  day: "2026-12-05",
                },
                time: "10:00:00",
                title: "待审核草稿",
                summary: {
                  type: "draft",
                  status: "ready",
                  record_count: 2,
                },
                actions: ["review"],
              },
            ],
          },
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "calendar",
          query: {
            type: "record-days",
            from: "2026-12-01",
            to: "2026-12-05",
            kinds: ["transaction", "meal", "weight", "garmin", "event"],
            search: null,
            weights_only: false,
          },
        },
        state: {
          "calendar-day": "2026-12-05",
          "draft-offset": 0,
          "draft-stage": {
            offset: 0,
            limit: 4,
            total: 1,
            items: [
              {
                record: {
                  kind: "draft",
                  id: "draft-1",
                  day: "2026-12-05",
                },
                title: "待审核草稿",
                status: "ready",
                count: 2,
                review: true,
              },
            ],
          },
        },
      },
    },
  },
]);
