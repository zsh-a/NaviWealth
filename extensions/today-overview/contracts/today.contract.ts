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
              type: "page",
              children: [
                {
                  type: "surface",
                  children: [
                    {
                      type: "section",
                      title: "从第一条记录开始",
                      children: [
                        {
                          text: "说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。",
                          type: "text",
                        },
                        {
                          label: "开始记录",
                          action: "new-entry",
                          type: "action-button",
                          variant: "primary",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "today-contributions",
                },
                {
                  type: "section",
                  children: [
                    {
                      type: "figure",
                      label: "今日摄入",
                      value: "—",
                      scale: "display",
                      caption: "尚未记录饮食",
                    },
                    {
                      type: "row",
                      children: [
                        {
                          label: "设置每日热量目标",
                          action: "calorie-goal",
                          type: "action-button",
                          variant: "ghost",
                          icon: "edit",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "section",
                  children: [
                    {
                      text: "尚未记录体重。",
                      type: "text",
                    },
                    {
                      type: "row",
                      children: [
                        {
                          label: "记录体重",
                          action: "log-weight",
                          type: "action-button",
                          variant: "ghost",
                          icon: "weight",
                        },
                        {
                          label: "打开体脂秤",
                          action: "scale",
                          type: "action-button",
                          variant: "ghost",
                        },
                      ],
                    },
                  ],
                  title: "身体",
                },
                {
                  type: "section",
                  children: [
                    {
                      text: "尚未连接 Garmin。",
                      type: "text",
                    },
                    {
                      label: "连接 Garmin",
                      action: "garmin-settings",
                      type: "action-button",
                      variant: "ghost",
                      icon: "settings",
                    },
                  ],
                  title: "Garmin",
                },
                {
                  type: "action-row",
                  label: "配置模型账户",
                  subtitle: "配置后可使用 AI 识别与解读。",
                  action: "setup-model",
                  icon: "settings",
                },
              ],
              title: "今日",
              subtitle: "2026-12-05",
              toolbar: [
                {
                  label: "Settings",
                  action: "settings",
                  icon: "settings",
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
              type: "page",
              children: [
                {
                  type: "surface",
                  children: [
                    {
                      label: "2 条待确认",
                      action: "records",
                      type: "action-row",
                      subtitle: "确认后才写入",
                      icon: "receipt",
                    },
                    {
                      text: "午餐照片、咖啡",
                      type: "text",
                    },
                  ],
                },
                {
                  type: "surface",
                  children: [
                    {
                      label: "上周回顾已就绪",
                      action: "review",
                      type: "action-row",
                      subtitle: "查看上周记录的变化与解读。",
                      icon: "sparkle",
                    },
                  ],
                },
                {
                  type: "section",
                  children: [
                    {
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "今日摄入",
                          value: "1500 kcal",
                          scale: "display",
                          caption: "2 餐饮食记录",
                        },
                        {
                          type: "stack",
                          children: [
                            {
                              type: "figure",
                              label: "今日支出",
                              value: "CNY 90,071,992,547,409.93",
                              scale: "lead",
                            },
                            {
                              type: "figure",
                              label: "HKD",
                              value: "HKD −12.34",
                              scale: "tile",
                            },
                            {
                              label: "查看今日支出记录",
                              action: "spending",
                              type: "action-button",
                              variant: "ghost",
                            },
                          ],
                        },
                      ],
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
                      type: "row",
                      children: [
                        {
                          label: "每日目标 1400 kcal · 修改",
                          action: "calorie-goal",
                          type: "action-button",
                          variant: "ghost",
                          icon: "edit",
                        },
                        {
                          text: "超出目标 100 kcal",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "蛋白质",
                          value: "90.0 g",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "碳水",
                          value: "120.0 g",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "脂肪",
                          value: "45.0 g",
                          scale: "tile",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "section",
                  children: [
                    {
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "体重",
                          value: "70.5 kg",
                          scale: "tile",
                          caption: "−0.4 kg",
                        },
                        {
                          type: "figure",
                          label: "体脂率",
                          value: "25.0%",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "BMI",
                          value: "23.1",
                          scale: "tile",
                        },
                      ],
                    },
                    {
                      label: "查看身体指标",
                      action: "body",
                      type: "action-row",
                      subtitle: "最近体重 · 2026-12-04",
                    },
                    {
                      type: "row",
                      children: [
                        {
                          label: "记录体重",
                          action: "log-weight",
                          type: "action-button",
                          variant: "ghost",
                          icon: "weight",
                        },
                        {
                          label: "打开体脂秤",
                          action: "scale",
                          type: "action-button",
                          variant: "ghost",
                        },
                      ],
                    },
                  ],
                  title: "身体",
                },
                {
                  type: "section",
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
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "睡眠",
                          value: "7 小时 0 分",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "睡眠评分",
                          value: "80",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "身体能量峰值",
                          value: "85",
                          scale: "tile",
                        },
                      ],
                    },
                    {
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "静息心率",
                          value: "49 bpm",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "心率变异性",
                          value: "65.0 ms",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "步数",
                          value: "1234 步",
                          scale: "tile",
                        },
                      ],
                    },
                    {
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "平均压力",
                          value: "33",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "总消耗",
                          value: "1750 kcal",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "摄入与消耗净差",
                          value: "−250 kcal",
                          scale: "tile",
                        },
                      ],
                    },
                    {
                      label: "查看 Garmin 详情",
                      action: "garmin",
                      type: "action-row",
                      icon: "garmin",
                    },
                    {
                      label: "重试同步 Garmin",
                      action: "sync-garmin",
                      type: "action-button",
                      variant: "ghost",
                    },
                    {
                      label: "Garmin 设置",
                      action: "garmin-settings",
                      type: "action-button",
                      variant: "ghost",
                      icon: "settings",
                    },
                  ],
                  title: "Garmin",
                },
                {
                  type: "today-contributions",
                },
                {
                  type: "action-button",
                  label: "新增记录",
                  action: "new-entry",
                  variant: "ghost",
                  icon: "add",
                },
                {
                  type: "section",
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
                          type: "action-row",
                          subtitle: "资产:银行",
                          time: "19:00:00",
                          value: "CNY −12.34",
                          icon: "transaction",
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
                          type: "action-row",
                          subtitle: "资产:银行",
                          time: "18:00:00",
                          value: "CNY −12.34",
                          icon: "transaction",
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
                          type: "action-row",
                          subtitle: "事件",
                          time: "17:20:00",
                          value: "1 杯",
                          icon: "event",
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
                          type: "action-row",
                          subtitle: "资产:银行",
                          time: "17:00:00",
                          value: "CNY −12.34",
                          icon: "transaction",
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
                          type: "action-row",
                          subtitle: "资产:银行",
                          time: "16:00:00",
                          value: "CNY −12.34",
                          icon: "transaction",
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
                          type: "action-row",
                          subtitle: "2 项食物",
                          time: "09:00:00",
                          value: "320.5 kcal",
                          icon: "food",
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
                      type: "action-button",
                      variant: "ghost",
                    },
                  ],
                  title: "今日记录",
                },
              ],
              title: "今日",
              subtitle: "2026-12-05",
              toolbar: [
                {
                  label: "Settings",
                  action: "settings",
                  icon: "settings",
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
              type: "page",
              children: [
                {
                  type: "surface",
                  children: [
                    {
                      label: "2 条待确认",
                      action: "records",
                      type: "action-row",
                      subtitle: "确认后才写入",
                      icon: "receipt",
                    },
                    {
                      text: "午餐照片、咖啡",
                      type: "text",
                    },
                  ],
                },
                {
                  type: "surface",
                  children: [
                    {
                      label: "上周回顾已就绪",
                      action: "review",
                      type: "action-row",
                      subtitle: "查看上周记录的变化与解读。",
                      icon: "sparkle",
                    },
                  ],
                },
                {
                  type: "section",
                  children: [
                    {
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "今日摄入",
                          value: "1500 kcal",
                          scale: "display",
                          caption: "2 餐饮食记录",
                        },
                        {
                          type: "stack",
                          children: [
                            {
                              type: "figure",
                              label: "今日支出",
                              value: "CNY 90,071,992,547,409.93",
                              scale: "lead",
                            },
                            {
                              type: "figure",
                              label: "HKD",
                              value: "HKD −12.34",
                              scale: "tile",
                            },
                            {
                              label: "查看今日支出记录",
                              action: "spending",
                              type: "action-button",
                              variant: "ghost",
                            },
                          ],
                        },
                      ],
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
                      type: "row",
                      children: [
                        {
                          label: "每日目标 1400 kcal · 修改",
                          action: "calorie-goal",
                          type: "action-button",
                          variant: "ghost",
                          icon: "edit",
                        },
                        {
                          text: "超出目标 100 kcal",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "蛋白质",
                          value: "90.0 g",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "碳水",
                          value: "120.0 g",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "脂肪",
                          value: "45.0 g",
                          scale: "tile",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "section",
                  children: [
                    {
                      type: "row",
                      children: [
                        {
                          type: "figure",
                          label: "体重",
                          value: "70.5 kg",
                          scale: "tile",
                          caption: "−0.4 kg",
                        },
                        {
                          type: "figure",
                          label: "体脂率",
                          value: "25.0%",
                          scale: "tile",
                        },
                        {
                          type: "figure",
                          label: "BMI",
                          value: "23.1",
                          scale: "tile",
                        },
                      ],
                    },
                    {
                      label: "查看身体指标",
                      action: "body",
                      type: "action-row",
                      subtitle: "最近体重 · 2026-12-04",
                    },
                    {
                      type: "row",
                      children: [
                        {
                          label: "记录体重",
                          action: "log-weight",
                          type: "action-button",
                          variant: "ghost",
                          icon: "weight",
                        },
                        {
                          label: "打开体脂秤",
                          action: "scale",
                          type: "action-button",
                          variant: "ghost",
                        },
                      ],
                    },
                  ],
                  title: "身体",
                },
                {
                  type: "section",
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
                      type: "action-row",
                      icon: "garmin",
                    },
                    {
                      label: "Garmin 设置",
                      action: "garmin-settings",
                      type: "action-button",
                      variant: "ghost",
                      icon: "settings",
                    },
                  ],
                  title: "Garmin",
                },
                {
                  type: "today-contributions",
                },
                {
                  type: "action-button",
                  label: "新增记录",
                  action: "new-entry",
                  variant: "ghost",
                  icon: "add",
                },
                {
                  type: "section",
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
                          type: "action-row",
                          subtitle: "资产:银行",
                          time: "19:00:00",
                          value: "CNY −12.34",
                          icon: "transaction",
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
                          type: "action-row",
                          subtitle: "资产:银行",
                          time: "18:00:00",
                          value: "CNY −12.34",
                          icon: "transaction",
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
                          type: "action-row",
                          subtitle: "事件",
                          time: "17:20:00",
                          value: "1 杯",
                          icon: "event",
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
                          type: "action-row",
                          subtitle: "资产:银行",
                          time: "17:00:00",
                          value: "CNY −12.34",
                          icon: "transaction",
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
                          type: "action-row",
                          subtitle: "资产:银行",
                          time: "16:00:00",
                          value: "CNY −12.34",
                          icon: "transaction",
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
                          type: "action-row",
                          subtitle: "2 项食物",
                          time: "09:00:00",
                          value: "320.5 kcal",
                          icon: "food",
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
                      type: "action-button",
                      variant: "ghost",
                    },
                  ],
                  title: "今日记录",
                },
              ],
              title: "今日",
              subtitle: "2026-12-05",
              toolbar: [
                {
                  label: "Settings",
                  action: "settings",
                  icon: "settings",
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
