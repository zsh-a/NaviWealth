import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-record-detail-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "record-detail",
          params: {
            kind: "transaction",
            id: "t-coffee",
            day: "2026-12-05",
          },
        },
        storage: {},
      },
      event: {
        type: "query-result",
        id: "record",
        query: "record",
        value: {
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
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "stack",
              children: [
                {
                  type: "section",
                  title: "Coffee",
                  children: [
                    {
                      type: "text",
                      text: "交易 · 2026-12-05 · 12:34:56",
                    },
                  ],
                },
                {
                  type: "stack",
                  children: [
                    {
                      type: "section",
                      title: "本人账户分录",
                      children: [
                        {
                          type: "text",
                          text: "共 1 条账户分录 · 保留账本符号及原币金额",
                        },
                        {
                          type: "list",
                          items: [
                            {
                              title: "资产:银行",
                              value: "CNY −12.34",
                            },
                          ],
                        },
                      ],
                    },
                    {
                      type: "section",
                      title: "来源",
                      children: [
                        {
                          type: "list",
                          items: [
                            {
                              title: "类型",
                              value: "账单导入",
                            },
                            {
                              title: "详情",
                              value: "支付宝",
                            },
                          ],
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "section",
                  title: "记录操作",
                  children: [
                    {
                      type: "action-button",
                      label: "打开原生记录",
                      action: "record-open",
                      variant: "primary",
                      payload: {
                        record: {
                          kind: "transaction",
                          id: "t-coffee",
                          day: "2026-12-05",
                        },
                        action: "open",
                      },
                    },
                    {
                      type: "action-button",
                      label: "编辑记录",
                      action: "record-edit",
                      variant: "ghost",
                      payload: {
                        record: {
                          kind: "transaction",
                          id: "t-coffee",
                          day: "2026-12-05",
                        },
                        action: "edit",
                      },
                    },
                    {
                      type: "action-button",
                      label: "删除记录",
                      action: "record-delete",
                      variant: "ghost",
                      payload: {
                        record: {
                          kind: "transaction",
                          id: "t-coffee",
                          day: "2026-12-05",
                        },
                        action: "delete",
                      },
                    },
                    {
                      type: "text",
                      text: "编辑、删除和草稿审核由原生确认流程处理。",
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
