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
              type: "stack",
              children: [
                {
                  type: "stack",
                  children: [
                    {
                      label: "新增记录",
                      action: "new-entry",
                      type: "button",
                    },
                    {
                      label: "导入账单",
                      action: "statement-import",
                      type: "button",
                    },
                    {
                      label: "记录日历",
                      action: "open-calendar",
                      payload: {
                        day: "2026-12-05",
                      },
                      type: "button",
                    },
                  ],
                },
                {
                  title: "记录筛选",
                  type: "card",
                  children: [
                    {
                      text: "2026-11-06 — 2026-12-05",
                      type: "text",
                    },
                    {
                      label: "近 7 天",
                      action: "period-7",
                      type: "button",
                    },
                    {
                      label: "近 30 天",
                      action: "period-30",
                      type: "button",
                    },
                    {
                      label: "近 90 天",
                      action: "period-90",
                      type: "button",
                    },
                    {
                      label: "近 365 天",
                      action: "period-365",
                      type: "button",
                    },
                    {
                      control: {
                        key: "range-end",
                        binding: "state",
                        label: "截至日期",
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
                      label: "上一时段",
                      action: "range-older",
                      payload: {
                        end: "2026-11-05",
                      },
                      type: "button",
                    },
                    {
                      control: {
                        key: "kind",
                        binding: "state",
                        label: "记录类型",
                        value: "all",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "all",
                              label: "全部",
                            },
                            {
                              value: "body",
                              label: "身体",
                            },
                            {
                              value: "transaction",
                              label: "交易",
                            },
                            {
                              value: "meal",
                              label: "饮食",
                            },
                            {
                              value: "weight",
                              label: "体重",
                            },
                            {
                              value: "garmin",
                              label: "Garmin",
                            },
                            {
                              value: "event",
                              label: "事件",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                    {
                      control: {
                        key: "search",
                        binding: "state",
                        label: "搜索记录",
                        value: "",
                        spec: {
                          type: "text",
                          max_chars: 120,
                          allow_empty: true,
                        },
                      },
                      type: "control",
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
                  text: "记录时间线",
                  type: "text",
                },
                {
                  text: "共 7 条记录",
                  type: "text",
                },
                {
                  title: "2026-12-05",
                  type: "card",
                  children: [
                    {
                      text: "当日符合筛选 2 条 · 全日汇总",
                      type: "text",
                    },
                    {
                      text: "净支出 CNY 12.34",
                      type: "text",
                    },
                    {
                      text: "饮食 320.5 kcal",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "Coffee",
                          action: "record-0",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "t-coffee",
                              day: "2026-12-05",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 12:34:56",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录 · 账单导入",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "资产:银行",
                              value: "CNY −12.34",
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
                          label: "早餐",
                          action: "record-1",
                          payload: {
                            record: {
                              kind: "meal",
                              id: "meal-1",
                              day: "2026-12-05",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "饮食 · 09:00:00",
                          type: "text",
                        },
                        {
                          text: "早餐 · 320.5 kcal · 2 项食物",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "2026-12-04",
                  type: "card",
                  children: [
                    {
                      text: "当日符合筛选 2 条 · 全日汇总",
                      type: "text",
                    },
                    {
                      text: "体重 71.6 kg · 有 Garmin 记录",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "体重",
                          action: "record-2",
                          payload: {
                            record: {
                              kind: "weight",
                              id: "2026-12-04",
                              day: "2026-12-04",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "体重 · 08:10:00",
                          type: "text",
                        },
                        {
                          text: "71.6 kg",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "Garmin",
                          action: "record-3",
                          payload: {
                            record: {
                              kind: "garmin",
                              id: "2026-12-04",
                              day: "2026-12-04",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "Garmin · 时间未记录",
                          type: "text",
                        },
                        {
                          text: "6250 步",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "2026-12-03",
                  type: "card",
                  children: [
                    {
                      text: "当日符合筛选 1 条 · 全日汇总",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "咖啡",
                          action: "record-4",
                          payload: {
                            record: {
                              kind: "event",
                              id: "00000000000000000000000000000001",
                              day: "2026-12-03",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "事件 · 17:20:00",
                          type: "text",
                        },
                        {
                          text: "1 杯",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "2026-12-02",
                  type: "card",
                  children: [
                    {
                      text: "当日符合筛选 1 条 · 全日汇总",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "外币转账",
                          action: "record-5",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "t-fx",
                              day: "2026-12-02",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 10:00:00",
                          type: "text",
                        },
                        {
                          text: "2 条账户分录 · 手动",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "资产/USD:银行",
                              value: "USD 90,071,992,547,409.93",
                            },
                            {
                              title: "资产:银行",
                              value: "CNY −100.00",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "2026-12-01",
                  type: "card",
                  children: [
                    {
                      text: "当日符合筛选 1 条 · 全日汇总",
                      type: "text",
                    },
                    {
                      text: "饮食 450.0 kcal",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "午餐",
                          action: "record-6",
                          payload: {
                            record: {
                              kind: "meal",
                              id: "meal-2",
                              day: "2026-12-01",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "饮食 · 12:00:00",
                          type: "text",
                        },
                        {
                          text: "午餐 · 450.0 kcal · 3 项食物",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "stack",
                  children: [
                    {
                      text: "第 1–7 / 共 7 条记录",
                      type: "text",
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
                        from: "2026-11-06",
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
