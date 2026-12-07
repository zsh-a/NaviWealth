import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-records-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "records",
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "pending",
          query: {
            type: "pending-drafts",
            page: {
              offset: 0,
              limit: 4,
            },
          },
        },
        state: {
          period: 30,
          "range-end": "2026-12-05",
          kind: "all",
          search: "",
          "weights-only": false,
          "query-key": '["2026-11-06","2026-12-05","all","",false]',
          offset: 0,
          "draft-offset": 0,
        },
      },
    },
  },
  {
    id: "view-records-pending",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "records",
        },
        storage: {},
        state: {
          period: 30,
          "range-end": "2026-12-05",
          kind: "all",
          search: "",
          "weights-only": false,
          "query-key": '["2026-11-06","2026-12-05","all","",false]',
          offset: 0,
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
          id: "records",
          query: {
            type: "records",
            from: "2026-11-06",
            to: "2026-12-05",
            kinds: ["transaction", "meal", "weight", "garmin", "event"],
            search: null,
            weights_only: false,
            page: {
              offset: 0,
              limit: 8,
            },
          },
        },
        state: {
          period: 30,
          "range-end": "2026-12-05",
          kind: "all",
          search: "",
          "weights-only": false,
          "query-key": '["2026-11-06","2026-12-05","all","",false]',
          offset: 0,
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
  {
    id: "view-records-list",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "records",
        },
        storage: {},
        state: {
          period: 30,
          "range-end": "2026-12-05",
          kind: "all",
          search: "",
          "weights-only": false,
          "query-key": '["2026-11-06","2026-12-05","all","",false]',
          offset: 0,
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
        id: "records",
        query: "records",
        value: {
          from: "2026-11-06",
          to: "2026-12-05",
          kinds: ["transaction", "meal", "weight", "garmin", "event"],
          page: {
            offset: 0,
            limit: 8,
            total: 7,
            items: [
              {
                record: {
                  kind: "transaction",
                  id: "t-coffee",
                  day: "2026-12-05",
                },
                time: "12:34:56",
                title: "Coffee",
                summary: {
                  type: "transaction",
                  postings: [
                    {
                      account: "资产:银行",
                      currency: "CNY",
                      minor: "-1234",
                    },
                  ],
                  posting_count: 1,
                  source: {
                    kind: "statement",
                    detail: "支付宝",
                    version: null,
                  },
                },
                actions: ["open", "edit", "delete"],
              },
              {
                record: {
                  kind: "meal",
                  id: "meal-1",
                  day: "2026-12-05",
                },
                time: "09:00:00",
                title: "早餐",
                summary: {
                  type: "meal",
                  slot: "breakfast",
                  kcal: 320.5,
                  food_count: 2,
                  source: {
                    kind: "extension",
                    detail: "health-overview",
                    version: "1.1.1",
                  },
                },
                actions: ["open", "edit", "delete"],
              },
              {
                record: {
                  kind: "weight",
                  id: "2026-12-04",
                  day: "2026-12-04",
                },
                time: "08:10:00",
                title: "体重",
                summary: {
                  type: "weight",
                  kg: 71.6,
                },
                actions: ["open", "edit", "delete"],
              },
              {
                record: {
                  kind: "garmin",
                  id: "2026-12-04",
                  day: "2026-12-04",
                },
                time: null,
                title: "Garmin",
                summary: {
                  type: "garmin",
                  summary: {
                    day: "2026-12-04",
                    steps: 6250,
                    sleep_seconds: 25200,
                  },
                },
                actions: ["open"],
              },
              {
                record: {
                  kind: "event",
                  id: "00000000000000000000000000000001",
                  day: "2026-12-03",
                },
                time: "17:20:00",
                title: "咖啡",
                summary: {
                  type: "event",
                  owner: "events",
                  kind: {
                    id: "coffee",
                    name: "咖啡",
                    value: {
                      type: "quantity",
                      unit: "杯",
                      step: 1,
                    },
                    pinned: true,
                  },
                  value: {
                    type: "quantity",
                    value: 1,
                  },
                },
                actions: ["open", "delete"],
              },
              {
                record: {
                  kind: "transaction",
                  id: "t-fx",
                  day: "2026-12-02",
                },
                time: "10:00:00",
                title: "外币转账",
                summary: {
                  type: "transaction",
                  postings: [
                    {
                      account: "资产/USD:银行",
                      currency: "USD",
                      minor: "9007199254740993",
                    },
                    {
                      account: "资产:银行",
                      currency: "CNY",
                      minor: "-10000",
                    },
                  ],
                  posting_count: 2,
                  source: {
                    kind: "manual",
                    detail: null,
                    version: null,
                  },
                },
                actions: ["open", "delete"],
              },
              {
                record: {
                  kind: "meal",
                  id: "meal-2",
                  day: "2026-12-01",
                },
                time: "12:00:00",
                title: "午餐",
                summary: {
                  type: "meal",
                  slot: "lunch",
                  kcal: 450,
                  food_count: 3,
                  source: {
                    kind: "recognition",
                    detail: "model",
                    version: null,
                  },
                },
                actions: ["open", "edit", "delete"],
              },
            ],
          },
          index: {
            days: [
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
              {
                day: "2026-12-04",
                records: 2,
                spending: [],
                kcal: null,
                weight_kg: 71.6,
                garmin: true,
              },
              {
                day: "2026-12-03",
                records: 1,
                spending: [],
                kcal: null,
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
                day: "2026-12-01",
                records: 1,
                spending: [],
                kcal: 450,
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
              type: "page",
              title: "记录",
              toolbar: [
                {
                  label: "记录筛选",
                  action: "toggle-filters",
                  icon: "search",
                },
                {
                  label: "记录日历",
                  action: "open-calendar",
                  icon: "calendar",
                  payload: {
                    day: "2026-12-05",
                  },
                },
                {
                  label: "导入账单",
                  action: "statement-import",
                  icon: "receipt",
                },
                {
                  label: "新增记录",
                  action: "new-entry",
                  icon: "add",
                },
              ],
              children: [
                {
                  type: "stack",
                  children: [
                    {
                      type: "segments",
                      label: "记录类型",
                      options: [
                        {
                          label: "全部",
                          action: "kind-all",
                          selected: true,
                        },
                        {
                          label: "交易",
                          action: "kind-transaction",
                          selected: false,
                        },
                        {
                          label: "饮食",
                          action: "kind-meal",
                          selected: false,
                        },
                        {
                          label: "身体",
                          action: "kind-body",
                          selected: false,
                        },
                        {
                          label: "事件",
                          action: "kind-event",
                          selected: false,
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "surface",
                  children: [
                    {
                      type: "section",
                      title: "共 1 条待审核草稿",
                      children: [
                        {
                          type: "action-row",
                          key: "draft:draft-1",
                          label: "待审核草稿",
                          subtitle: "2026-12-05 · 待确认 · 2 条拟议记录",
                          value: "继续审核草稿",
                          icon: "receipt",
                          action: "record-review-0",
                          payload: {
                            record: {
                              kind: "draft",
                              id: "draft-1",
                              day: "2026-12-05",
                            },
                            action: "review",
                          },
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "text",
                  text: "共 7 条记录",
                },
                {
                  type: "timeline",
                  children: [
                    {
                      type: "timeline-day",
                      title: "2026-12-05",
                      subtitle: "当日符合筛选 2 条 · 全日汇总\n净支出 CNY 12.34\n饮食 320.5 kcal",
                      children: [
                        {
                          type: "action-row",
                          key: "transaction:t-coffee",
                          label: "Coffee",
                          subtitle: "资产:银行 · 账单导入",
                          value: "CNY −12.34",
                          time: "12:34",
                          icon: "transaction",
                          action: "record-0",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "t-coffee",
                              day: "2026-12-05",
                            },
                          },
                        },
                        {
                          type: "action-row",
                          key: "meal:meal-1",
                          label: "早餐",
                          subtitle: "早餐 · 2 项食物",
                          value: "320.5 kcal",
                          time: "09:00",
                          icon: "food",
                          action: "record-1",
                          payload: {
                            record: {
                              kind: "meal",
                              id: "meal-1",
                              day: "2026-12-05",
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "timeline-day",
                      title: "2026-12-04",
                      subtitle: "当日符合筛选 2 条 · 全日汇总\n体重 71.6 kg · 有 Garmin 记录",
                      children: [
                        {
                          type: "action-row",
                          key: "weight:2026-12-04",
                          label: "体重",
                          subtitle: "身体测量",
                          value: "71.6 kg",
                          time: "08:10",
                          icon: "weight",
                          action: "record-2",
                          payload: {
                            record: {
                              kind: "weight",
                              id: "2026-12-04",
                              day: "2026-12-04",
                            },
                          },
                        },
                        {
                          type: "action-row",
                          key: "garmin:2026-12-04",
                          label: "Garmin",
                          subtitle: "Garmin 健康测量",
                          value: "6250 步",
                          time: "—",
                          icon: "garmin",
                          action: "record-3",
                          payload: {
                            record: {
                              kind: "garmin",
                              id: "2026-12-04",
                              day: "2026-12-04",
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "timeline-day",
                      title: "2026-12-03",
                      subtitle: "当日符合筛选 1 条 · 全日汇总",
                      children: [
                        {
                          type: "action-row",
                          key: "event:00000000000000000000000000000001",
                          label: "咖啡",
                          subtitle: "通用事件",
                          value: "1 杯",
                          time: "17:20",
                          icon: "event",
                          action: "record-4",
                          payload: {
                            record: {
                              kind: "event",
                              id: "00000000000000000000000000000001",
                              day: "2026-12-03",
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "timeline-day",
                      title: "2026-12-02",
                      subtitle: "当日符合筛选 1 条 · 全日汇总",
                      children: [
                        {
                          type: "action-row",
                          key: "transaction:t-fx",
                          label: "外币转账",
                          subtitle: "资产/USD:银行 → 资产:银行 · 手动",
                          value: "USD 90,071,992,547,409.93\nCNY −100.00",
                          time: "10:00",
                          icon: "transaction",
                          action: "record-5",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "t-fx",
                              day: "2026-12-02",
                            },
                          },
                        },
                      ],
                    },
                    {
                      type: "timeline-day",
                      title: "2026-12-01",
                      subtitle: "当日符合筛选 1 条 · 全日汇总\n饮食 450.0 kcal",
                      children: [
                        {
                          type: "action-row",
                          key: "meal:meal-2",
                          label: "午餐",
                          subtitle: "午餐 · 3 项食物",
                          value: "450.0 kcal",
                          time: "12:00",
                          icon: "food",
                          action: "record-6",
                          payload: {
                            record: {
                              kind: "meal",
                              id: "meal-2",
                              day: "2026-12-01",
                            },
                          },
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "text",
                  text: "第 1–7 / 共 7 条记录",
                },
                {
                  type: "section",
                  title: "Garmin",
                  children: [
                    {
                      type: "text",
                      text: "所选日期尚未完整同步 Garmin 数据。",
                    },
                    {
                      type: "action-button",
                      label: "同步所选日期",
                      action: "sync-garmin",
                      variant: "tonal",
                      payload: {
                        from: "2026-11-06",
                        to: "2026-12-05",
                      },
                    },
                    {
                      type: "action-button",
                      label: "加载更早 Garmin 数据 · 2026-08-08 — 2026-11-05",
                      action: "sync-garmin-earlier",
                      variant: "tonal",
                      payload: {
                        from: "2026-08-08",
                        to: "2026-11-05",
                      },
                    },
                    {
                      type: "action-button",
                      label: "Garmin 设置",
                      action: "garmin-settings",
                      variant: "ghost",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          period: 30,
          "range-end": "2026-12-05",
          kind: "all",
          search: "",
          "weights-only": false,
          "query-key": '["2026-11-06","2026-12-05","all","",false]',
          offset: 0,
          "draft-offset": 0,
        },
      },
    },
  },
]);
