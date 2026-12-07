import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-account-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "account",
          params: {
            id: "资产:银行",
          },
        },
        storage: {},
        state: {
          "account-id": "资产:银行",
          "transaction-offset": 0,
          "check-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "account-detail",
        query: "account-detail",
        value: {
          day: "2026-12-05",
          account: {
            id: "资产:银行",
            name: "银行",
            currency: "CNY",
            balance_minor: "12345",
            kind: "asset",
            archived: false,
            checked_day: "2026-12-04",
            fx_day: "2026-12-05",
            fx_source: "base",
          },
          purpose: "bank",
          opening: {
            day: "2026-12-01",
            minor: "10000",
          },
          change_30d_minor: null,
          trend: [
            {
              day: "2026-11-05",
              minor: null,
            },
            {
              day: "2026-11-06",
              minor: null,
            },
            {
              day: "2026-11-07",
              minor: null,
            },
            {
              day: "2026-11-08",
              minor: null,
            },
            {
              day: "2026-11-09",
              minor: null,
            },
            {
              day: "2026-11-10",
              minor: null,
            },
            {
              day: "2026-11-11",
              minor: null,
            },
            {
              day: "2026-11-12",
              minor: null,
            },
            {
              day: "2026-11-13",
              minor: null,
            },
            {
              day: "2026-11-14",
              minor: null,
            },
            {
              day: "2026-11-15",
              minor: null,
            },
            {
              day: "2026-11-16",
              minor: null,
            },
            {
              day: "2026-11-17",
              minor: null,
            },
            {
              day: "2026-11-18",
              minor: null,
            },
            {
              day: "2026-11-19",
              minor: null,
            },
            {
              day: "2026-11-20",
              minor: null,
            },
            {
              day: "2026-11-21",
              minor: null,
            },
            {
              day: "2026-11-22",
              minor: null,
            },
            {
              day: "2026-11-23",
              minor: null,
            },
            {
              day: "2026-11-24",
              minor: null,
            },
            {
              day: "2026-11-25",
              minor: null,
            },
            {
              day: "2026-11-26",
              minor: null,
            },
            {
              day: "2026-11-27",
              minor: null,
            },
            {
              day: "2026-11-28",
              minor: null,
            },
            {
              day: "2026-11-29",
              minor: null,
            },
            {
              day: "2026-11-30",
              minor: null,
            },
            {
              day: "2026-12-01",
              minor: "10000",
            },
            {
              day: "2026-12-02",
              minor: "12000",
            },
            {
              day: "2026-12-03",
              minor: "11000",
            },
            {
              day: "2026-12-04",
              minor: "13000",
            },
            {
              day: "2026-12-05",
              minor: "12345",
            },
          ],
          can_backfill: false,
          transactions: {
            offset: 0,
            limit: 8,
            total: 5,
            items: [
              {
                id: "expense-five",
                day: "2026-12-05",
                time: "14:30:00",
                title: "当日\n支出",
                note: "实际确认的交易备注。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。原始结尾。",
                minor: "-655",
              },
              {
                id: "check-four",
                day: "2026-12-04",
                time: "09:30:00",
                title: "余额调整",
                note: "原始核对凭证",
                minor: "2000",
              },
              {
                id: "expense-three",
                day: "2026-12-03",
                time: "13:00:00",
                title: "餐饮",
                note: "",
                minor: "-1000",
              },
              {
                id: "income-two",
                day: "2026-12-02",
                time: "10:00:00",
                title: "收入",
                note: "",
                minor: "2000",
              },
              {
                id: "opening-one",
                day: "2026-12-01",
                time: "08:00:00",
                title: "起始余额",
                note: "",
                minor: "10000",
              },
            ],
          },
          checks: {
            offset: 0,
            limit: 8,
            total: 3,
            items: [
              {
                id: "check-four",
                day: "2026-12-04",
                checked_at: "2026-12-05T09:30:00",
                actual_minor: "13000",
                status: "adjusted",
                correction: {
                  id: "check-four",
                  day: "2026-12-04",
                  minor: "2000",
                },
              },
              {
                id: "check-two",
                day: "2026-12-02",
                checked_at: "2026-12-02T11:00:00",
                actual_minor: "12000",
                status: "matched",
                correction: null,
              },
              {
                id: "check-one",
                day: "2026-12-01",
                checked_at: "2026-12-01T10:00:00",
                actual_minor: "10000",
                status: "unavailable",
                correction: null,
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
                  title: "银行",
                  type: "section",
                  children: [
                    {
                      text: "银行账户 · CNY",
                      type: "text",
                    },
                    {
                      type: "figure",
                      label: "账户余额",
                      value: "CNY 123.45",
                      scale: "display",
                    },
                    {
                      text: "账本余额 · 2026-12-05",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "较 30 天前",
                          value: "—",
                        },
                        {
                          title: "起始余额",
                          sub: "2026-12-01",
                          value: "CNY 100.00",
                        },
                        {
                          title: "最近核对",
                          value: "2026-12-04",
                        },
                      ],
                      type: "list",
                    },
                    {
                      text: "暂无 30 天前对比。",
                      type: "text",
                    },
                    {
                      label: "核对余额",
                      action: "account-check-balance",
                      type: "action-button",
                      variant: "primary",
                    },
                    {
                      label: "记一笔",
                      action: "account-record",
                      type: "action-button",
                      variant: "tonal",
                    },
                    {
                      label: "编辑账户",
                      action: "account-edit-account",
                      type: "action-button",
                      variant: "ghost",
                    },
                  ],
                },
                {
                  title: "近 30 天余额",
                  type: "section",
                  children: [
                    {
                      label: "近 30 天余额",
                      unit: "CNY",
                      points: [
                        {
                          day: "2026-11-05",
                          value: null,
                        },
                        {
                          day: "2026-11-06",
                          value: null,
                        },
                        {
                          day: "2026-11-07",
                          value: null,
                        },
                        {
                          day: "2026-11-08",
                          value: null,
                        },
                        {
                          day: "2026-11-09",
                          value: null,
                        },
                        {
                          day: "2026-11-10",
                          value: null,
                        },
                        {
                          day: "2026-11-11",
                          value: null,
                        },
                        {
                          day: "2026-11-12",
                          value: null,
                        },
                        {
                          day: "2026-11-13",
                          value: null,
                        },
                        {
                          day: "2026-11-14",
                          value: null,
                        },
                        {
                          day: "2026-11-15",
                          value: null,
                        },
                        {
                          day: "2026-11-16",
                          value: null,
                        },
                        {
                          day: "2026-11-17",
                          value: null,
                        },
                        {
                          day: "2026-11-18",
                          value: null,
                        },
                        {
                          day: "2026-11-19",
                          value: null,
                        },
                        {
                          day: "2026-11-20",
                          value: null,
                        },
                        {
                          day: "2026-11-21",
                          value: null,
                        },
                        {
                          day: "2026-11-22",
                          value: null,
                        },
                        {
                          day: "2026-11-23",
                          value: null,
                        },
                        {
                          day: "2026-11-24",
                          value: null,
                        },
                        {
                          day: "2026-11-25",
                          value: null,
                        },
                        {
                          day: "2026-11-26",
                          value: null,
                        },
                        {
                          day: "2026-11-27",
                          value: null,
                        },
                        {
                          day: "2026-11-28",
                          value: null,
                        },
                        {
                          day: "2026-11-29",
                          value: null,
                        },
                        {
                          day: "2026-11-30",
                          value: null,
                        },
                        {
                          day: "2026-12-01",
                          value: 100,
                        },
                        {
                          day: "2026-12-02",
                          value: 120,
                        },
                        {
                          day: "2026-12-03",
                          value: 110,
                        },
                        {
                          day: "2026-12-04",
                          value: 130,
                        },
                        {
                          day: "2026-12-05",
                          value: 123.45,
                        },
                      ],
                      inspect: true,
                      type: "sparkline",
                    },
                    {
                      text: "首个账本或核对记录之前的日期留空，不填零。",
                      type: "text",
                    },
                    {
                      text: "按账本记录与已确认余额计算，保留原币金额。",
                      type: "text",
                    },
                  ],
                },
                {
                  type: "account-contributions",
                },
                {
                  title: "余额核对历史",
                  type: "section",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-04",
                          type: "text",
                        },
                        {
                          text: "核对时间 2026-12-05 09:30:00",
                          type: "text",
                        },
                        {
                          text: "实测余额 CNY 130.00",
                          type: "text",
                        },
                        {
                          text: "已生成核对凭证",
                          type: "text",
                        },
                        {
                          text: "凭证金额 CNY +20.00",
                          type: "text",
                        },
                        {
                          label: "查看核对凭证",
                          action: "account-check-correction-0",
                          payload: {
                            id: "check-four",
                            day: "2026-12-04",
                          },
                          type: "action-row",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-02",
                          type: "text",
                        },
                        {
                          text: "核对时间 2026-12-02 11:00:00",
                          type: "text",
                        },
                        {
                          text: "实测余额 CNY 120.00",
                          type: "text",
                        },
                        {
                          text: "核对时相符",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-01",
                          type: "text",
                        },
                        {
                          text: "核对时间 2026-12-01 10:00:00",
                          type: "text",
                        },
                        {
                          text: "实测余额 CNY 100.00",
                          type: "text",
                        },
                        {
                          text: "原核对凭证不可用",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–3 / 共 3 次核对",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "账户交易记录",
                  type: "section",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          label: "当日 支出",
                          action: "account-transaction-0",
                          payload: {
                            id: "expense-five",
                            day: "2026-12-05",
                          },
                          type: "action-row",
                        },
                        {
                          text: "当日\n支出",
                          type: "text",
                        },
                        {
                          text: "2026-12-05 14:30:00",
                          type: "text",
                        },
                        {
                          text: "CNY −6.55",
                          type: "text",
                        },
                        {
                          text: "实际确认的交易备注。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。完整原文。",
                          type: "text",
                        },
                        {
                          text: "完整原文。完整原文。完整原文。完整原文。完整原文。原始结尾。",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "余额调整",
                          action: "account-transaction-1",
                          payload: {
                            id: "check-four",
                            day: "2026-12-04",
                          },
                          type: "action-row",
                        },
                        {
                          text: "2026-12-04 09:30:00",
                          type: "text",
                        },
                        {
                          text: "CNY +20.00",
                          type: "text",
                        },
                        {
                          text: "原始核对凭证",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "餐饮",
                          action: "account-transaction-2",
                          payload: {
                            id: "expense-three",
                            day: "2026-12-03",
                          },
                          type: "action-row",
                        },
                        {
                          text: "2026-12-03 13:00:00",
                          type: "text",
                        },
                        {
                          text: "CNY −10.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "收入",
                          action: "account-transaction-3",
                          payload: {
                            id: "income-two",
                            day: "2026-12-02",
                          },
                          type: "action-row",
                        },
                        {
                          text: "2026-12-02 10:00:00",
                          type: "text",
                        },
                        {
                          text: "CNY +20.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "起始余额",
                          action: "account-transaction-4",
                          payload: {
                            id: "opening-one",
                            day: "2026-12-01",
                          },
                          type: "action-row",
                        },
                        {
                          text: "2026-12-01 08:00:00",
                          type: "text",
                        },
                        {
                          text: "CNY +100.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–5 / 共 5 笔交易",
                          type: "text",
                        },
                      ],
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
]);
