import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-today-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "today",
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "today",
          query: {
            type: "today-summary",
          },
        },
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
    },
  },
  {
    id: "view-today-first-use",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "today",
        },
        storage: {},
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
      event: {
        type: "query-result",
        id: "today",
        query: "today-summary",
        value: {
          day: "2026-12-05",
          first_use: true,
          pending_count: 0,
          pending_names: [],
          review_ready: false,
          account_ready: false,
          scale_available: true,
          ledger_present: false,
          spending: [],
          nutrition: null,
          goal_kcal: null,
          body: null,
          garmin: {
            connected: false,
            state: {
              status: "idle",
            },
            summary: null,
            last_sync_day: null,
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
                  text: "2026-12-05",
                  type: "text",
                },
                {
                  title: "从第一条记录开始",
                  type: "card",
                  children: [
                    {
                      text: "说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。",
                      type: "text",
                    },
                    {
                      label: "开始记录",
                      action: "new-entry",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "今日摄入",
                  type: "card",
                  children: [
                    {
                      value: "—",
                      caption: "尚未记录饮食",
                      type: "metric",
                    },
                    {
                      label: "设置每日热量目标",
                      action: "calorie-goal",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "身体",
                  type: "card",
                  children: [
                    {
                      text: "尚未记录体重。",
                      type: "text",
                    },
                    {
                      label: "记录体重",
                      action: "log-weight",
                      type: "button",
                    },
                    {
                      label: "打开体脂秤",
                      action: "scale",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "Garmin",
                  type: "card",
                  children: [
                    {
                      text: "尚未连接 Garmin。",
                      type: "text",
                    },
                    {
                      label: "连接 Garmin",
                      action: "garmin-settings",
                      type: "button",
                    },
                  ],
                },
                {
                  type: "today-contributions",
                },
                {
                  text: "配置模型账户后，可使用 AI 识别与解读。",
                  type: "text",
                },
                {
                  label: "配置模型账户",
                  action: "settings",
                  type: "button",
                },
              ],
            },
          },
        ],
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
    },
  },
  {
    id: "view-today-records-query",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "today",
        },
        storage: {},
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
      event: {
        type: "query-result",
        id: "today",
        query: "today-summary",
        value: {
          day: "2026-12-05",
          first_use: false,
          pending_count: 2,
          pending_names: ["午餐照片", "咖啡"],
          review_ready: true,
          account_ready: true,
          scale_available: true,
          ledger_present: true,
          spending: [
            {
              currency: "CNY",
              minor: "9007199254740993",
            },
            {
              currency: "HKD",
              minor: "-1234",
            },
          ],
          nutrition: {
            meals: 2,
            kcal: 1500,
            protein_g: 90,
            carbs_g: 120,
            fat_g: 45,
          },
          goal_kcal: 1400,
          body: {
            day: "2026-12-04",
            kg: 70.5,
            weekly_change_kg: -0.4,
            bmi: 23.1,
            body_fat_percent: 25,
          },
          garmin: {
            connected: true,
            state: {
              status: "failed",
              reason: "rate-limited",
            },
            summary: {
              day: "2026-12-05",
              sleep_seconds: 25200,
              sleep_score: 80,
              resting_hr: 49,
              hrv_ms: 65,
              body_battery_high: 85,
              steps: 1234,
              stress_avg: 33,
              burned_kcal: 1750,
            },
            last_sync_day: "2026-12-04",
          },
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "today-records",
          query: {
            type: "records",
            from: "2026-12-05",
            to: "2026-12-05",
            kinds: ["transaction", "meal", "event"],
            search: null,
            weights_only: false,
            page: {
              offset: 0,
              limit: 6,
            },
          },
        },
        state: {
          day: "2026-12-05",
          offset: 0,
          "today-stage": {
            day: "2026-12-05",
            first_use: false,
            pending_count: 2,
            pending_names: ["午餐照片", "咖啡"],
            review_ready: true,
            account_ready: true,
            scale_available: true,
            ledger_present: true,
            spending: [
              {
                currency: "CNY",
                minor: "9007199254740993",
              },
              {
                currency: "HKD",
                minor: "-1234",
              },
            ],
            nutrition: {
              meals: 2,
              kcal: 1500,
              protein_g: 90,
              carbs_g: 120,
              fat_g: 45,
            },
            goal_kcal: 1400,
            body: {
              day: "2026-12-04",
              kg: 70.5,
              weekly_change_kg: -0.4,
              bmi: 23.1,
              body_fat_percent: 25,
            },
            garmin: {
              connected: true,
              state: {
                status: "failed",
                reason: "rate-limited",
              },
              summary: {
                day: "2026-12-05",
                sleep_seconds: 25200,
                sleep_score: 80,
                resting_hr: 49,
                hrv_ms: 65,
                body_battery_high: 85,
                steps: 1234,
                stress_avg: 33,
                burned_kcal: 1750,
              },
              last_sync_day: "2026-12-04",
            },
          },
        },
      },
    },
  },
  {
    id: "view-today-records",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "today",
        },
        storage: {},
        state: {
          day: "2026-12-05",
          offset: 0,
          "today-stage": {
            day: "2026-12-05",
            first_use: false,
            pending_count: 2,
            pending_names: ["午餐照片", "咖啡"],
            review_ready: true,
            account_ready: true,
            scale_available: true,
            ledger_present: true,
            spending: [
              {
                currency: "CNY",
                minor: "9007199254740993",
              },
              {
                currency: "HKD",
                minor: "-1234",
              },
            ],
            nutrition: {
              meals: 2,
              kcal: 1500,
              protein_g: 90,
              carbs_g: 120,
              fat_g: 45,
            },
            goal_kcal: 1400,
            body: {
              day: "2026-12-04",
              kg: 70.5,
              weekly_change_kg: -0.4,
              bmi: 23.1,
              body_fat_percent: 25,
            },
            garmin: {
              connected: true,
              state: {
                status: "failed",
                reason: "rate-limited",
              },
              summary: {
                day: "2026-12-05",
                sleep_seconds: 25200,
                sleep_score: 80,
                resting_hr: 49,
                hrv_ms: 65,
                body_battery_high: 85,
                steps: 1234,
                stress_avg: 33,
                burned_kcal: 1750,
              },
              last_sync_day: "2026-12-04",
            },
          },
        },
      },
      event: {
        type: "query-result",
        id: "today-records",
        query: "records",
        value: {
          from: "2026-12-05",
          to: "2026-12-05",
          kinds: ["transaction", "meal", "event"],
          page: {
            offset: 0,
            limit: 6,
            total: 7,
            items: [
              {
                record: {
                  kind: "transaction",
                  id: "today-txn-0",
                  day: "2026-12-05",
                },
                time: "19:00:00",
                title: "记录 1",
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
                  kind: "transaction",
                  id: "today-txn-1",
                  day: "2026-12-05",
                },
                time: "18:00:00",
                title: "记录 2",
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
                  kind: "event",
                  id: "00000000000000000000000000000001",
                  day: "2026-12-05",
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
                  id: "today-txn-2",
                  day: "2026-12-05",
                },
                time: "17:00:00",
                title: "记录 3",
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
                  kind: "transaction",
                  id: "today-txn-3",
                  day: "2026-12-05",
                },
                time: "16:00:00",
                title: "记录 4",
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
                  text: "2026-12-05",
                  type: "text",
                },
                {
                  title: "待确认记录",
                  type: "card",
                  children: [
                    {
                      text: "共 2 条草稿尚未保存。",
                      type: "text",
                    },
                    {
                      text: "午餐照片、咖啡",
                      type: "text",
                    },
                    {
                      label: "2 条待确认",
                      action: "records",
                      type: "button",
                    },
                  ],
                },
                {
                  label: "新增记录",
                  action: "new-entry",
                  type: "button",
                },
                {
                  title: "上周回顾",
                  type: "card",
                  children: [
                    {
                      label: "上周回顾已就绪",
                      action: "review",
                      type: "button",
                    },
                    {
                      text: "查看上周记录的变化与解读。",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "今日摄入",
                  type: "card",
                  children: [
                    {
                      value: "1500 kcal",
                      caption: "2 餐饮食记录",
                      type: "metric",
                    },
                    {
                      label: "热量目标进度",
                      value: 10001,
                      max: 10000,
                      over: true,
                      display: "已超目标",
                      type: "progress",
                    },
                    {
                      text: "超出目标 100 kcal",
                      type: "text",
                    },
                    {
                      label: "每日目标 1400 kcal · 修改",
                      action: "calorie-goal",
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "蛋白质",
                          value: "90.0 g",
                        },
                        {
                          title: "碳水",
                          value: "120.0 g",
                        },
                        {
                          title: "脂肪",
                          value: "45.0 g",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  title: "今日支出",
                  type: "card",
                  children: [
                    {
                      items: [
                        {
                          title: "CNY",
                          value: "CNY 90,071,992,547,409.93",
                        },
                        {
                          title: "HKD",
                          value: "HKD −12.34",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "查看今日支出记录",
                      action: "spending",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "身体",
                  type: "card",
                  children: [
                    {
                      value: "70.5 kg",
                      caption: "最近体重 · 2026-12-04",
                      type: "metric",
                    },
                    {
                      items: [
                        {
                          title: "近一周变化",
                          value: "−0.4 kg",
                        },
                        {
                          title: "BMI",
                          value: "23.1",
                        },
                        {
                          title: "体脂率",
                          value: "25.0%",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "查看身体指标",
                      action: "body",
                      type: "button",
                    },
                    {
                      label: "记录体重",
                      action: "log-weight",
                      type: "button",
                    },
                    {
                      label: "打开体脂秤",
                      action: "scale",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "Garmin",
                  type: "card",
                  children: [
                    {
                      text: "Garmin 请求过于频繁，请稍后重试。",
                      type: "text",
                    },
                    {
                      text: "最近同步 · 2026-12-04",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "睡眠",
                          value: "7 小时 0 分",
                        },
                        {
                          title: "睡眠评分",
                          value: "80",
                        },
                        {
                          title: "身体能量峰值",
                          value: "85",
                        },
                        {
                          title: "静息心率",
                          value: "49 bpm",
                        },
                        {
                          title: "心率变异性",
                          value: "65.0 ms",
                        },
                        {
                          title: "步数",
                          value: "1234 步",
                        },
                        {
                          title: "平均压力",
                          value: "33",
                        },
                        {
                          title: "总消耗",
                          value: "1750 kcal",
                        },
                        {
                          title: "摄入与消耗净差",
                          value: "−250 kcal",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "查看 Garmin 详情",
                      action: "garmin",
                      type: "button",
                    },
                    {
                      label: "重试同步 Garmin",
                      action: "sync-garmin",
                      type: "button",
                    },
                    {
                      label: "Garmin 设置",
                      action: "garmin-settings",
                      type: "button",
                    },
                  ],
                },
                {
                  type: "today-contributions",
                },
                {
                  title: "今日记录",
                  type: "card",
                  children: [
                    {
                      text: "共 7 条记录",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "记录 1",
                          action: "record-0",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "today-txn-0",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 19:00:00",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录",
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
                          label: "记录 2",
                          action: "record-1",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "today-txn-1",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 18:00:00",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录",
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
                          label: "咖啡",
                          action: "record-2",
                          payload: {
                            record: {
                              kind: "event",
                              id: "00000000000000000000000000000001",
                              day: "2026-12-05",
                            },
                            action: "open",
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
                    {
                      type: "stack",
                      children: [
                        {
                          label: "记录 3",
                          action: "record-3",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "today-txn-2",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 17:00:00",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录",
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
                          label: "记录 4",
                          action: "record-4",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "today-txn-3",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 16:00:00",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录",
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
                          action: "record-5",
                          payload: {
                            record: {
                              kind: "meal",
                              id: "meal-1",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "饮食 · 09:00:00",
                          type: "text",
                        },
                        {
                          text: "320.5 kcal · 2 项食物",
                          type: "text",
                        },
                      ],
                    },
                    {
                      text: "第 1–6 / 共 7 条记录",
                      type: "text",
                    },
                    {
                      label: "下一页记录",
                      action: "records-next",
                      payload: {
                        offset: 6,
                      },
                      type: "button",
                    },
                  ],
                },
                {
                  label: "设置",
                  action: "settings",
                  type: "button",
                },
              ],
            },
          },
        ],
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
    },
  },
  {
    id: "view-today-records-next",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "today",
        },
        storage: {},
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
      event: {
        type: "action",
        id: "records-next",
        payload: {
          offset: 6,
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "today",
          query: {
            type: "today-summary",
          },
        },
        state: {
          day: "2026-12-05",
          offset: 6,
        },
      },
    },
  },
  {
    id: "view-today-records-empty",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "today",
        },
        storage: {},
        state: {
          day: "2026-12-05",
          offset: 0,
          "today-stage": {
            day: "2026-12-05",
            first_use: false,
            pending_count: 2,
            pending_names: ["午餐照片", "咖啡"],
            review_ready: true,
            account_ready: true,
            scale_available: true,
            ledger_present: true,
            spending: [
              {
                currency: "CNY",
                minor: "9007199254740993",
              },
              {
                currency: "HKD",
                minor: "-1234",
              },
            ],
            nutrition: {
              meals: 2,
              kcal: 1500,
              protein_g: 90,
              carbs_g: 120,
              fat_g: 45,
            },
            goal_kcal: 1400,
            body: {
              day: "2026-12-04",
              kg: 70.5,
              weekly_change_kg: -0.4,
              bmi: 23.1,
              body_fat_percent: 25,
            },
            garmin: {
              connected: true,
              state: {
                status: "failed",
                reason: "key-rejected",
              },
              summary: null,
              last_sync_day: "2026-12-04",
            },
          },
        },
      },
      event: {
        type: "query-result",
        id: "today-records",
        query: "records",
        value: {
          from: "2026-12-05",
          to: "2026-12-05",
          kinds: ["transaction", "meal", "event"],
          page: {
            offset: 0,
            limit: 6,
            total: 7,
            items: [
              {
                record: {
                  kind: "transaction",
                  id: "today-txn-0",
                  day: "2026-12-05",
                },
                time: "19:00:00",
                title: "记录 1",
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
                  kind: "transaction",
                  id: "today-txn-1",
                  day: "2026-12-05",
                },
                time: "18:00:00",
                title: "记录 2",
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
                  kind: "event",
                  id: "00000000000000000000000000000001",
                  day: "2026-12-05",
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
                  id: "today-txn-2",
                  day: "2026-12-05",
                },
                time: "17:00:00",
                title: "记录 3",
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
                  kind: "transaction",
                  id: "today-txn-3",
                  day: "2026-12-05",
                },
                time: "16:00:00",
                title: "记录 4",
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
                  text: "2026-12-05",
                  type: "text",
                },
                {
                  title: "待确认记录",
                  type: "card",
                  children: [
                    {
                      text: "共 2 条草稿尚未保存。",
                      type: "text",
                    },
                    {
                      text: "午餐照片、咖啡",
                      type: "text",
                    },
                    {
                      label: "2 条待确认",
                      action: "records",
                      type: "button",
                    },
                  ],
                },
                {
                  label: "新增记录",
                  action: "new-entry",
                  type: "button",
                },
                {
                  title: "上周回顾",
                  type: "card",
                  children: [
                    {
                      label: "上周回顾已就绪",
                      action: "review",
                      type: "button",
                    },
                    {
                      text: "查看上周记录的变化与解读。",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "今日摄入",
                  type: "card",
                  children: [
                    {
                      value: "1500 kcal",
                      caption: "2 餐饮食记录",
                      type: "metric",
                    },
                    {
                      label: "热量目标进度",
                      value: 10001,
                      max: 10000,
                      over: true,
                      display: "已超目标",
                      type: "progress",
                    },
                    {
                      text: "超出目标 100 kcal",
                      type: "text",
                    },
                    {
                      label: "每日目标 1400 kcal · 修改",
                      action: "calorie-goal",
                      type: "button",
                    },
                    {
                      items: [
                        {
                          title: "蛋白质",
                          value: "90.0 g",
                        },
                        {
                          title: "碳水",
                          value: "120.0 g",
                        },
                        {
                          title: "脂肪",
                          value: "45.0 g",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  title: "今日支出",
                  type: "card",
                  children: [
                    {
                      items: [
                        {
                          title: "CNY",
                          value: "CNY 90,071,992,547,409.93",
                        },
                        {
                          title: "HKD",
                          value: "HKD −12.34",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "查看今日支出记录",
                      action: "spending",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "身体",
                  type: "card",
                  children: [
                    {
                      value: "70.5 kg",
                      caption: "最近体重 · 2026-12-04",
                      type: "metric",
                    },
                    {
                      items: [
                        {
                          title: "近一周变化",
                          value: "−0.4 kg",
                        },
                        {
                          title: "BMI",
                          value: "23.1",
                        },
                        {
                          title: "体脂率",
                          value: "25.0%",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "查看身体指标",
                      action: "body",
                      type: "button",
                    },
                    {
                      label: "记录体重",
                      action: "log-weight",
                      type: "button",
                    },
                    {
                      label: "打开体脂秤",
                      action: "scale",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "Garmin",
                  type: "card",
                  children: [
                    {
                      text: "Garmin 密钥无效，请检查连接设置。",
                      type: "text",
                    },
                    {
                      text: "最近同步 · 2026-12-04",
                      type: "text",
                    },
                    {
                      text: "今日尚无 Garmin 测量。",
                      type: "text",
                    },
                    {
                      label: "查看 Garmin 详情",
                      action: "garmin",
                      type: "button",
                    },
                    {
                      label: "Garmin 设置",
                      action: "garmin-settings",
                      type: "button",
                    },
                  ],
                },
                {
                  type: "today-contributions",
                },
                {
                  title: "今日记录",
                  type: "card",
                  children: [
                    {
                      text: "共 7 条记录",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "记录 1",
                          action: "record-0",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "today-txn-0",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 19:00:00",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录",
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
                          label: "记录 2",
                          action: "record-1",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "today-txn-1",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 18:00:00",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录",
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
                          label: "咖啡",
                          action: "record-2",
                          payload: {
                            record: {
                              kind: "event",
                              id: "00000000000000000000000000000001",
                              day: "2026-12-05",
                            },
                            action: "open",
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
                    {
                      type: "stack",
                      children: [
                        {
                          label: "记录 3",
                          action: "record-3",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "today-txn-2",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 17:00:00",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录",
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
                          label: "记录 4",
                          action: "record-4",
                          payload: {
                            record: {
                              kind: "transaction",
                              id: "today-txn-3",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "交易 · 16:00:00",
                          type: "text",
                        },
                        {
                          text: "1 条账户分录",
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
                          action: "record-5",
                          payload: {
                            record: {
                              kind: "meal",
                              id: "meal-1",
                              day: "2026-12-05",
                            },
                            action: "open",
                          },
                          type: "button",
                        },
                        {
                          text: "饮食 · 09:00:00",
                          type: "text",
                        },
                        {
                          text: "320.5 kcal · 2 项食物",
                          type: "text",
                        },
                      ],
                    },
                    {
                      text: "第 1–6 / 共 7 条记录",
                      type: "text",
                    },
                    {
                      label: "下一页记录",
                      action: "records-next",
                      payload: {
                        offset: 6,
                      },
                      type: "button",
                    },
                  ],
                },
                {
                  label: "设置",
                  action: "settings",
                  type: "button",
                },
              ],
            },
          },
        ],
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
    },
  },
  {
    id: "view-today-sync-garmin",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "today",
        },
        storage: {},
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
      event: {
        type: "action",
        id: "sync-garmin",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "today-action",
            target: "sync-garmin",
          },
        },
      },
    },
  },
  {
    id: "view-today-record-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "today",
        },
        storage: {},
        state: {
          day: "2026-12-05",
          offset: 0,
        },
      },
      event: {
        type: "action",
        id: "record-0",
        payload: {
          record: {
            kind: "transaction",
            id: "today-txn-0",
            day: "2026-12-05",
          },
          action: "open",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "record-action",
            record: {
              day: "2026-12-05",
              kind: "transaction",
              id: "today-txn-0",
            },
            action: "open",
          },
        },
      },
    },
  },
]);
