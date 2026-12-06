import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-reading-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "reading",
          params: {
            period: "week",
            back: 1,
            currency: "CNY",
          },
        },
        storage: {},
        state: {
          "period-selection": "week-1",
          currency: "CNY",
          "reading-selection": "week-1:CNY",
          offset: 0,
        },
      },
      event: {
        type: "query-result",
        id: "reading",
        query: "review-reading",
        value: {
          selection: {
            period: "week",
            back: 1,
            currency: "CNY",
          },
          current: {
            from: "2026-11-23",
            to: "2026-11-29",
          },
          previous: {
            from: "2026-11-16",
            to: "2026-11-22",
          },
          previous_full: {
            from: "2026-11-16",
            to: "2026-11-22",
          },
          status: {
            status: "done",
            by: "fixture-model",
            page: {
              offset: 0,
              limit: 12,
              total: 5,
              items: [
                {
                  type: "text",
                  role: "body",
                  text: "本期主要支出集中在餐饮。",
                },
                {
                  type: "fact",
                  id: "spending",
                  label: "支出",
                  value: "CNY 1,234.56",
                },
                {
                  type: "text",
                  role: "highlight",
                  text: "和上期比较",
                },
                {
                  type: "text",
                  role: "note",
                  text: "继续留意日常记录。",
                },
                {
                  type: "follow-up",
                  kind: "question",
                  index: 0,
                  question: "哪些分类变化最多？",
                },
              ],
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
                  title: "回顾期间",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "period-selection",
                        binding: "state",
                        label: "期间",
                        value: "week-1",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "week-0",
                              label: "本周",
                            },
                            {
                              value: "week-1",
                              label: "上周",
                            },
                            {
                              value: "month-1",
                              label: "上月",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                    {
                      text: "上周 · 2026-11-23 — 2026-11-29",
                      type: "text",
                    },
                    {
                      label: "较早一期",
                      action: "older",
                      type: "button",
                    },
                    {
                      label: "较近一期",
                      action: "newer",
                      type: "button",
                    },
                    {
                      control: {
                        key: "currency",
                        binding: "state",
                        label: "金额币种",
                        value: "CNY",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "CNY",
                              label: "CNY",
                            },
                            {
                              value: "HKD",
                              label: "HKD",
                            },
                            {
                              value: "USD",
                              label: "USD",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                  ],
                },
                {
                  title: "本期解读",
                  type: "card",
                  children: [
                    {
                      text: "本期主要支出集中在餐饮。",
                      type: "text",
                    },
                    {
                      label: "支出 CNY 1,234.56",
                      action: "reading-fact-1",
                      payload: {
                        id: "spending",
                      },
                      type: "button",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "要点",
                          type: "text",
                        },
                        {
                          text: "和上期比较",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "补充说明",
                          type: "text",
                        },
                        {
                          text: "继续留意日常记录。",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "哪些分类变化最多？",
                          action: "reading-follow-up-4",
                          payload: {
                            kind: "question",
                            index: 0,
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      text: "第 1–5 / 共 5 个内容项",
                      type: "text",
                    },
                    {
                      text: "模型 · fixture-model",
                      type: "text",
                    },
                    {
                      text: "数字来自你的记录，查看来源可核对应用计算依据。",
                      type: "text",
                    },
                    {
                      label: "重新生成",
                      action: "generate-reading",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "问问这一期",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "reading-question",
                        binding: "state",
                        label: "问问这一期",
                        value: "",
                        spec: {
                          type: "text",
                          max_chars: 400,
                          allow_empty: true,
                        },
                      },
                      type: "control",
                    },
                    {
                      text: "提问会打开尚未发送的对话；输入「记一下：…」可为本期末日添加笔记，须先确认。",
                      type: "text",
                    },
                    {
                      label: "钱都花在哪了？",
                      action: "reading-suggestion-0",
                      payload: {
                        question: "钱都花在哪了？",
                      },
                      type: "button",
                    },
                    {
                      label: "和上一期比呢？",
                      action: "reading-suggestion-1",
                      payload: {
                        question: "和上一期比呢？",
                      },
                      type: "button",
                    },
                    {
                      label: "体重有什么变化？",
                      action: "reading-suggestion-2",
                      payload: {
                        question: "体重有什么变化？",
                      },
                      type: "button",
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
