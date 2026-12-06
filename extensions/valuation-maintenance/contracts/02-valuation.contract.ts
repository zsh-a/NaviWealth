import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-valuation-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "valuation",
          params: {
            security: "",
            currency: "",
            section: "rates",
          },
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "rates",
          query: {
            type: "valuation-rates",
            currency: "USD",
            period: "month",
            rates: {
              offset: 0,
              limit: 8,
            },
            affected: {
              offset: 0,
              limit: 8,
            },
          },
        },
        state: {
          "scope-key": '["","","rates"]',
          section: "rates",
          currency: "USD",
          "rate-period": "month",
          "rate-query-period": "month",
          "rate-query-currency": "USD",
          "rate-offset": 0,
          "affected-offset": 0,
        },
      },
    },
  },
  {
    id: "view-valuation-usd-year",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "valuation",
          params: {
            security: "",
            currency: "",
            section: "rates",
          },
        },
        storage: {},
        state: {
          "scope-key": '["","","rates"]',
          section: "rates",
          currency: "USD",
          "rate-period": "year",
          "rate-query-period": "year",
          "rate-query-currency": "USD",
          "rate-offset": 0,
          "affected-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "rates",
        query: "valuation-rates",
        value: {
          day: "2026-12-05",
          currency: "USD",
          period: "year",
          from: "2025-12-06",
          to: "2026-12-05",
          current: [
            {
              currency: "USD",
              rate: {
                day: "2026-12-05",
                rate_scaled: "7212345",
                source: "manual",
              },
              status: {
                state: "ready",
                failed_at: null,
              },
            },
            {
              currency: "HKD",
              rate: null,
              status: {
                state: "failed",
                failed_at: "2026-12-05T09:30:00Z",
              },
            },
          ],
          history_status: {
            state: "ready",
            failed_at: null,
          },
          rates: {
            offset: 0,
            limit: 8,
            total: 100,
            items: [
              {
                day: "2026-12-05",
                rate_scaled: "7212345",
                source: "manual",
              },
              {
                day: "2026-12-02",
                rate_scaled: "7196000",
                source: "fixture:close",
              },
              {
                day: "2026-11-29",
                rate_scaled: "7194000",
                source: "fixture:close",
              },
              {
                day: "2026-11-26",
                rate_scaled: "7192000",
                source: "fixture:close",
              },
              {
                day: "2026-11-23",
                rate_scaled: "7190000",
                source: "fixture:close",
              },
              {
                day: "2026-11-20",
                rate_scaled: "7188000",
                source: "fixture:close",
              },
              {
                day: "2026-11-17",
                rate_scaled: "7186000",
                source: "fixture:close",
              },
              {
                day: "2026-11-14",
                rate_scaled: "7184000",
                source: "fixture:close",
              },
            ],
          },
          trend: [
            {
              day: "2026-02-11",
              rate_scaled: "7000000",
              source: "fixture:close",
            },
            {
              day: "2026-02-14",
              rate_scaled: "7002000",
              source: "fixture:close",
            },
            {
              day: "2026-02-17",
              rate_scaled: "7004000",
              source: "fixture:close",
            },
            {
              day: "2026-02-20",
              rate_scaled: "7006000",
              source: "fixture:close",
            },
            {
              day: "2026-02-23",
              rate_scaled: "7008000",
              source: "fixture:close",
            },
            {
              day: "2026-02-26",
              rate_scaled: "7010000",
              source: "fixture:close",
            },
            {
              day: "2026-03-01",
              rate_scaled: "7012000",
              source: "fixture:close",
            },
            {
              day: "2026-03-04",
              rate_scaled: "7014000",
              source: "fixture:close",
            },
            {
              day: "2026-03-07",
              rate_scaled: "7016000",
              source: "fixture:close",
            },
            {
              day: "2026-03-13",
              rate_scaled: "7020000",
              source: "fixture:close",
            },
            {
              day: "2026-03-16",
              rate_scaled: "7022000",
              source: "fixture:close",
            },
            {
              day: "2026-03-19",
              rate_scaled: "7024000",
              source: "fixture:close",
            },
            {
              day: "2026-03-22",
              rate_scaled: "7026000",
              source: "fixture:close",
            },
            {
              day: "2026-03-25",
              rate_scaled: "7028000",
              source: "fixture:close",
            },
            {
              day: "2026-03-28",
              rate_scaled: "7030000",
              source: "fixture:close",
            },
            {
              day: "2026-03-31",
              rate_scaled: "7032000",
              source: "fixture:close",
            },
            {
              day: "2026-04-03",
              rate_scaled: "7034000",
              source: "fixture:close",
            },
            {
              day: "2026-04-06",
              rate_scaled: "7036000",
              source: "fixture:close",
            },
            {
              day: "2026-04-12",
              rate_scaled: "7040000",
              source: "fixture:close",
            },
            {
              day: "2026-04-15",
              rate_scaled: "7042000",
              source: "fixture:close",
            },
            {
              day: "2026-04-18",
              rate_scaled: "7044000",
              source: "fixture:close",
            },
            {
              day: "2026-04-21",
              rate_scaled: "7046000",
              source: "fixture:close",
            },
            {
              day: "2026-04-24",
              rate_scaled: "7048000",
              source: "fixture:close",
            },
            {
              day: "2026-04-27",
              rate_scaled: "7050000",
              source: "fixture:close",
            },
            {
              day: "2026-04-30",
              rate_scaled: "7052000",
              source: "fixture:close",
            },
            {
              day: "2026-05-03",
              rate_scaled: "7054000",
              source: "fixture:close",
            },
            {
              day: "2026-05-06",
              rate_scaled: "7056000",
              source: "fixture:close",
            },
            {
              day: "2026-05-12",
              rate_scaled: "7060000",
              source: "fixture:close",
            },
            {
              day: "2026-05-15",
              rate_scaled: "7062000",
              source: "fixture:close",
            },
            {
              day: "2026-05-18",
              rate_scaled: "7064000",
              source: "fixture:close",
            },
            {
              day: "2026-05-21",
              rate_scaled: "7066000",
              source: "fixture:close",
            },
            {
              day: "2026-05-24",
              rate_scaled: "7068000",
              source: "fixture:close",
            },
            {
              day: "2026-05-27",
              rate_scaled: "7070000",
              source: "fixture:close",
            },
            {
              day: "2026-05-30",
              rate_scaled: "7072000",
              source: "fixture:close",
            },
            {
              day: "2026-06-02",
              rate_scaled: "7074000",
              source: "fixture:close",
            },
            {
              day: "2026-06-05",
              rate_scaled: "7076000",
              source: "fixture:close",
            },
            {
              day: "2026-06-11",
              rate_scaled: "7080000",
              source: "fixture:close",
            },
            {
              day: "2026-06-14",
              rate_scaled: "7082000",
              source: "fixture:close",
            },
            {
              day: "2026-06-17",
              rate_scaled: "7084000",
              source: "fixture:close",
            },
            {
              day: "2026-06-20",
              rate_scaled: "7086000",
              source: "fixture:close",
            },
            {
              day: "2026-06-23",
              rate_scaled: "7088000",
              source: "fixture:close",
            },
            {
              day: "2026-06-26",
              rate_scaled: "7090000",
              source: "fixture:close",
            },
            {
              day: "2026-06-29",
              rate_scaled: "7092000",
              source: "fixture:close",
            },
            {
              day: "2026-07-02",
              rate_scaled: "7094000",
              source: "fixture:close",
            },
            {
              day: "2026-07-05",
              rate_scaled: "7096000",
              source: "fixture:close",
            },
            {
              day: "2026-07-11",
              rate_scaled: "7100000",
              source: "fixture:close",
            },
            {
              day: "2026-07-14",
              rate_scaled: "7102000",
              source: "fixture:close",
            },
            {
              day: "2026-07-17",
              rate_scaled: "7104000",
              source: "fixture:close",
            },
            {
              day: "2026-07-20",
              rate_scaled: "7106000",
              source: "fixture:close",
            },
            {
              day: "2026-07-23",
              rate_scaled: "7108000",
              source: "fixture:close",
            },
            {
              day: "2026-07-26",
              rate_scaled: "7110000",
              source: "fixture:close",
            },
            {
              day: "2026-07-29",
              rate_scaled: "7112000",
              source: "fixture:close",
            },
            {
              day: "2026-08-01",
              rate_scaled: "7114000",
              source: "fixture:close",
            },
            {
              day: "2026-08-04",
              rate_scaled: "7116000",
              source: "fixture:close",
            },
            {
              day: "2026-08-10",
              rate_scaled: "7120000",
              source: "fixture:close",
            },
            {
              day: "2026-08-13",
              rate_scaled: "7122000",
              source: "fixture:close",
            },
            {
              day: "2026-08-16",
              rate_scaled: "7124000",
              source: "fixture:close",
            },
            {
              day: "2026-08-19",
              rate_scaled: "7126000",
              source: "fixture:close",
            },
            {
              day: "2026-08-22",
              rate_scaled: "7128000",
              source: "fixture:close",
            },
            {
              day: "2026-08-25",
              rate_scaled: "7130000",
              source: "fixture:close",
            },
            {
              day: "2026-08-28",
              rate_scaled: "7132000",
              source: "fixture:close",
            },
            {
              day: "2026-08-31",
              rate_scaled: "7134000",
              source: "fixture:close",
            },
            {
              day: "2026-09-03",
              rate_scaled: "7136000",
              source: "fixture:close",
            },
            {
              day: "2026-09-09",
              rate_scaled: "7140000",
              source: "fixture:close",
            },
            {
              day: "2026-09-12",
              rate_scaled: "7142000",
              source: "fixture:close",
            },
            {
              day: "2026-09-15",
              rate_scaled: "7144000",
              source: "fixture:close",
            },
            {
              day: "2026-09-18",
              rate_scaled: "7146000",
              source: "fixture:close",
            },
            {
              day: "2026-09-21",
              rate_scaled: "7148000",
              source: "fixture:close",
            },
            {
              day: "2026-09-24",
              rate_scaled: "7150000",
              source: "fixture:close",
            },
            {
              day: "2026-09-27",
              rate_scaled: "7152000",
              source: "fixture:close",
            },
            {
              day: "2026-09-30",
              rate_scaled: "7154000",
              source: "fixture:close",
            },
            {
              day: "2026-10-03",
              rate_scaled: "7156000",
              source: "fixture:close",
            },
            {
              day: "2026-10-09",
              rate_scaled: "7160000",
              source: "fixture:close",
            },
            {
              day: "2026-10-12",
              rate_scaled: "7162000",
              source: "fixture:close",
            },
            {
              day: "2026-10-15",
              rate_scaled: "7164000",
              source: "fixture:close",
            },
            {
              day: "2026-10-18",
              rate_scaled: "7166000",
              source: "fixture:close",
            },
            {
              day: "2026-10-21",
              rate_scaled: "7168000",
              source: "fixture:close",
            },
            {
              day: "2026-10-24",
              rate_scaled: "7170000",
              source: "fixture:close",
            },
            {
              day: "2026-10-27",
              rate_scaled: "7172000",
              source: "fixture:close",
            },
            {
              day: "2026-10-30",
              rate_scaled: "7174000",
              source: "fixture:close",
            },
            {
              day: "2026-11-02",
              rate_scaled: "7176000",
              source: "fixture:close",
            },
            {
              day: "2026-11-08",
              rate_scaled: "7180000",
              source: "fixture:close",
            },
            {
              day: "2026-11-11",
              rate_scaled: "7182000",
              source: "fixture:close",
            },
            {
              day: "2026-11-14",
              rate_scaled: "7184000",
              source: "fixture:close",
            },
            {
              day: "2026-11-17",
              rate_scaled: "7186000",
              source: "fixture:close",
            },
            {
              day: "2026-11-20",
              rate_scaled: "7188000",
              source: "fixture:close",
            },
            {
              day: "2026-11-23",
              rate_scaled: "7190000",
              source: "fixture:close",
            },
            {
              day: "2026-11-26",
              rate_scaled: "7192000",
              source: "fixture:close",
            },
            {
              day: "2026-11-29",
              rate_scaled: "7194000",
              source: "fixture:close",
            },
            {
              day: "2026-12-05",
              rate_scaled: "7212345",
              source: "manual",
            },
          ],
          affected: null,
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
                  title: "维护范围",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "section",
                        label: "维护内容",
                        binding: "state",
                        value: "rates",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "rates",
                              label: "汇率",
                            },
                            {
                              value: "closes",
                              label: "收盘价版本",
                            },
                            {
                              value: "changes",
                              label: "估值变动",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                  ],
                },
                {
                  title: "USD → CNY",
                  type: "card",
                  children: [
                    {
                      value: "7.212345",
                      caption: "1 USD 兑人民币",
                      type: "metric",
                    },
                    {
                      text: "2026-12-05",
                      type: "text",
                    },
                    {
                      text: "手动录入",
                      type: "text",
                    },
                    {
                      text: "记录已就绪。",
                      type: "text",
                    },
                    {
                      label: "已选 USD 汇率",
                      action: "pair-usd",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "HKD → CNY",
                  type: "card",
                  children: [
                    {
                      value: "—",
                      caption: "暂无可用汇率",
                      type: "metric",
                    },
                    {
                      text: "加载失败 · 2026-12-05T09:30:00Z",
                      type: "text",
                    },
                    {
                      label: "查看 HKD 汇率",
                      action: "pair-hkd",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "1 USD 兑人民币",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "rate-period",
                        label: "期间",
                        binding: "state",
                        value: "year",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "week",
                              label: "近 7 天",
                            },
                            {
                              value: "month",
                              label: "近 30 天",
                            },
                            {
                              value: "quarter",
                              label: "近 90 天",
                            },
                            {
                              value: "year-to-date",
                              label: "今年以来",
                            },
                            {
                              value: "year",
                              label: "近 1 年",
                            },
                            {
                              value: "all",
                              label: "全部",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                    {
                      text: "2025-12-06 — 2026-12-05",
                      type: "text",
                    },
                    {
                      label: "USD → CNY",
                      unit: "CNY",
                      points: [
                        {
                          day: "2026-02-11",
                          value: 7,
                        },
                        {
                          day: "2026-02-14",
                          value: 7.002,
                        },
                        {
                          day: "2026-02-17",
                          value: 7.004,
                        },
                        {
                          day: "2026-02-20",
                          value: 7.006,
                        },
                        {
                          day: "2026-02-23",
                          value: 7.008,
                        },
                        {
                          day: "2026-02-26",
                          value: 7.01,
                        },
                        {
                          day: "2026-03-01",
                          value: 7.012,
                        },
                        {
                          day: "2026-03-04",
                          value: 7.014,
                        },
                        {
                          day: "2026-03-07",
                          value: 7.016,
                        },
                        {
                          day: "2026-03-13",
                          value: 7.02,
                        },
                        {
                          day: "2026-03-16",
                          value: 7.022,
                        },
                        {
                          day: "2026-03-19",
                          value: 7.024,
                        },
                        {
                          day: "2026-03-22",
                          value: 7.026,
                        },
                        {
                          day: "2026-03-25",
                          value: 7.028,
                        },
                        {
                          day: "2026-03-28",
                          value: 7.03,
                        },
                        {
                          day: "2026-03-31",
                          value: 7.032,
                        },
                        {
                          day: "2026-04-03",
                          value: 7.034,
                        },
                        {
                          day: "2026-04-06",
                          value: 7.036,
                        },
                        {
                          day: "2026-04-12",
                          value: 7.04,
                        },
                        {
                          day: "2026-04-15",
                          value: 7.042,
                        },
                        {
                          day: "2026-04-18",
                          value: 7.044,
                        },
                        {
                          day: "2026-04-21",
                          value: 7.046,
                        },
                        {
                          day: "2026-04-24",
                          value: 7.048,
                        },
                        {
                          day: "2026-04-27",
                          value: 7.05,
                        },
                        {
                          day: "2026-04-30",
                          value: 7.052,
                        },
                        {
                          day: "2026-05-03",
                          value: 7.054,
                        },
                        {
                          day: "2026-05-06",
                          value: 7.056,
                        },
                        {
                          day: "2026-05-12",
                          value: 7.06,
                        },
                        {
                          day: "2026-05-15",
                          value: 7.062,
                        },
                        {
                          day: "2026-05-18",
                          value: 7.064,
                        },
                        {
                          day: "2026-05-21",
                          value: 7.066,
                        },
                        {
                          day: "2026-05-24",
                          value: 7.068,
                        },
                        {
                          day: "2026-05-27",
                          value: 7.07,
                        },
                        {
                          day: "2026-05-30",
                          value: 7.072,
                        },
                        {
                          day: "2026-06-02",
                          value: 7.074,
                        },
                        {
                          day: "2026-06-05",
                          value: 7.076,
                        },
                        {
                          day: "2026-06-11",
                          value: 7.08,
                        },
                        {
                          day: "2026-06-14",
                          value: 7.082,
                        },
                        {
                          day: "2026-06-17",
                          value: 7.084,
                        },
                        {
                          day: "2026-06-20",
                          value: 7.086,
                        },
                        {
                          day: "2026-06-23",
                          value: 7.088,
                        },
                        {
                          day: "2026-06-26",
                          value: 7.09,
                        },
                        {
                          day: "2026-06-29",
                          value: 7.092,
                        },
                        {
                          day: "2026-07-02",
                          value: 7.094,
                        },
                        {
                          day: "2026-07-05",
                          value: 7.096,
                        },
                        {
                          day: "2026-07-11",
                          value: 7.1,
                        },
                        {
                          day: "2026-07-14",
                          value: 7.102,
                        },
                        {
                          day: "2026-07-17",
                          value: 7.104,
                        },
                        {
                          day: "2026-07-20",
                          value: 7.106,
                        },
                        {
                          day: "2026-07-23",
                          value: 7.108,
                        },
                        {
                          day: "2026-07-26",
                          value: 7.11,
                        },
                        {
                          day: "2026-07-29",
                          value: 7.112,
                        },
                        {
                          day: "2026-08-01",
                          value: 7.114,
                        },
                        {
                          day: "2026-08-04",
                          value: 7.116,
                        },
                        {
                          day: "2026-08-10",
                          value: 7.12,
                        },
                        {
                          day: "2026-08-13",
                          value: 7.122,
                        },
                        {
                          day: "2026-08-16",
                          value: 7.124,
                        },
                        {
                          day: "2026-08-19",
                          value: 7.126,
                        },
                        {
                          day: "2026-08-22",
                          value: 7.128,
                        },
                        {
                          day: "2026-08-25",
                          value: 7.13,
                        },
                        {
                          day: "2026-08-28",
                          value: 7.132,
                        },
                        {
                          day: "2026-08-31",
                          value: 7.134,
                        },
                        {
                          day: "2026-09-03",
                          value: 7.136,
                        },
                        {
                          day: "2026-09-09",
                          value: 7.14,
                        },
                        {
                          day: "2026-09-12",
                          value: 7.142,
                        },
                        {
                          day: "2026-09-15",
                          value: 7.144,
                        },
                        {
                          day: "2026-09-18",
                          value: 7.146,
                        },
                        {
                          day: "2026-09-21",
                          value: 7.148,
                        },
                        {
                          day: "2026-09-24",
                          value: 7.15,
                        },
                        {
                          day: "2026-09-27",
                          value: 7.152,
                        },
                        {
                          day: "2026-09-30",
                          value: 7.154,
                        },
                        {
                          day: "2026-10-03",
                          value: 7.156,
                        },
                        {
                          day: "2026-10-09",
                          value: 7.16,
                        },
                        {
                          day: "2026-10-12",
                          value: 7.162,
                        },
                        {
                          day: "2026-10-15",
                          value: 7.164,
                        },
                        {
                          day: "2026-10-18",
                          value: 7.166,
                        },
                        {
                          day: "2026-10-21",
                          value: 7.168,
                        },
                        {
                          day: "2026-10-24",
                          value: 7.17,
                        },
                        {
                          day: "2026-10-27",
                          value: 7.172,
                        },
                        {
                          day: "2026-10-30",
                          value: 7.174,
                        },
                        {
                          day: "2026-11-02",
                          value: 7.176,
                        },
                        {
                          day: "2026-11-08",
                          value: 7.18,
                        },
                        {
                          day: "2026-11-11",
                          value: 7.182,
                        },
                        {
                          day: "2026-11-14",
                          value: 7.184,
                        },
                        {
                          day: "2026-11-17",
                          value: 7.186,
                        },
                        {
                          day: "2026-11-20",
                          value: 7.188,
                        },
                        {
                          day: "2026-11-23",
                          value: 7.19,
                        },
                        {
                          day: "2026-11-26",
                          value: 7.192,
                        },
                        {
                          day: "2026-11-29",
                          value: 7.194,
                        },
                        {
                          day: "2026-12-05",
                          value: 7.212345,
                        },
                      ],
                      sparse: true,
                      connect_observed: true,
                      inspect: true,
                      type: "sparkline",
                    },
                    {
                      text: "本期共 100 个实际汇率，趋势数据保留 90 个代表日期（含首末）；下方记录完整分页。",
                      type: "text",
                    },
                    {
                      text: "沿实际报价日期绘制，不填补缺失日期。",
                      type: "text",
                    },
                    {
                      text: "历史刷新：记录已就绪。",
                      type: "text",
                    },
                    {
                      label: "手动录入今日汇率",
                      action: "edit-today-rate",
                      type: "button",
                    },
                    {
                      label: "刷新本期汇率",
                      action: "refresh-rates",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "本期汇率记录",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-05 · USD → CNY",
                          type: "text",
                        },
                        {
                          text: "7.212345",
                          type: "text",
                        },
                        {
                          text: "手动录入",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-12-05 汇率",
                          action: "edit-rate-0",
                          payload: {
                            day: "2026-12-05",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-02 · USD → CNY",
                          type: "text",
                        },
                        {
                          text: "7.196",
                          type: "text",
                        },
                        {
                          text: "fixture:close",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-12-02 汇率",
                          action: "edit-rate-1",
                          payload: {
                            day: "2026-12-02",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-29 · USD → CNY",
                          type: "text",
                        },
                        {
                          text: "7.194",
                          type: "text",
                        },
                        {
                          text: "fixture:close",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-29 汇率",
                          action: "edit-rate-2",
                          payload: {
                            day: "2026-11-29",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-26 · USD → CNY",
                          type: "text",
                        },
                        {
                          text: "7.192",
                          type: "text",
                        },
                        {
                          text: "fixture:close",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-26 汇率",
                          action: "edit-rate-3",
                          payload: {
                            day: "2026-11-26",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-23 · USD → CNY",
                          type: "text",
                        },
                        {
                          text: "7.19",
                          type: "text",
                        },
                        {
                          text: "fixture:close",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-23 汇率",
                          action: "edit-rate-4",
                          payload: {
                            day: "2026-11-23",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-20 · USD → CNY",
                          type: "text",
                        },
                        {
                          text: "7.188",
                          type: "text",
                        },
                        {
                          text: "fixture:close",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-20 汇率",
                          action: "edit-rate-5",
                          payload: {
                            day: "2026-11-20",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-17 · USD → CNY",
                          type: "text",
                        },
                        {
                          text: "7.186",
                          type: "text",
                        },
                        {
                          text: "fixture:close",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-17 汇率",
                          action: "edit-rate-6",
                          payload: {
                            day: "2026-11-17",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-14 · USD → CNY",
                          type: "text",
                        },
                        {
                          text: "7.184",
                          type: "text",
                        },
                        {
                          text: "fixture:close",
                          type: "text",
                        },
                        {
                          label: "编辑 2026-11-14 汇率",
                          action: "edit-rate-7",
                          payload: {
                            day: "2026-11-14",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 / 共 100 个汇率",
                          type: "text",
                        },
                        {
                          label: "下一页汇率",
                          action: "rates-next",
                          payload: {
                            offset: 8,
                          },
                          type: "button",
                        },
                      ],
                    },
                  ],
                },
                {
                  label: "打开原生价格与汇率",
                  action: "native-detail",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-valuation-hkd-month",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "valuation",
          params: {
            security: "",
            currency: "HKD",
            section: "rates",
          },
        },
        storage: {},
        state: {
          "scope-key": '["","HKD","rates"]',
          section: "rates",
          currency: "HKD",
          "rate-period": "month",
          "rate-query-period": "month",
          "rate-query-currency": "HKD",
          "rate-offset": 0,
          "affected-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "rates",
        query: "valuation-rates",
        value: {
          day: "2026-12-05",
          currency: "HKD",
          period: "month",
          from: "2026-11-06",
          to: "2026-12-05",
          current: [
            {
              currency: "USD",
              rate: {
                day: "2026-12-05",
                rate_scaled: "7212345",
                source: "manual",
              },
              status: {
                state: "ready",
                failed_at: null,
              },
            },
            {
              currency: "HKD",
              rate: null,
              status: {
                state: "failed",
                failed_at: "2026-12-05T09:30:00Z",
              },
            },
          ],
          history_status: null,
          rates: {
            offset: 0,
            limit: 8,
            total: 0,
            items: [],
          },
          trend: [],
          affected: {
            offset: 0,
            limit: 8,
            total: 10,
            items: [
              {
                kind: "cash",
                name: "港币项目 1",
              },
              {
                kind: "debt",
                name: "港币项目 2",
              },
              {
                kind: "holding",
                name: "港币项目 3",
              },
              {
                kind: "cash",
                name: "港币项目 4",
              },
              {
                kind: "debt",
                name: "港币项目 5",
              },
              {
                kind: "holding",
                name: "港币项目 6",
              },
              {
                kind: "cash",
                name: "港币项目 7",
              },
              {
                kind: "debt",
                name: "港币项目 8",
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
                  title: "维护范围",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "section",
                        label: "维护内容",
                        binding: "state",
                        value: "rates",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "rates",
                              label: "汇率",
                            },
                            {
                              value: "closes",
                              label: "收盘价版本",
                            },
                            {
                              value: "changes",
                              label: "估值变动",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                  ],
                },
                {
                  title: "USD → CNY",
                  type: "card",
                  children: [
                    {
                      value: "7.212345",
                      caption: "1 USD 兑人民币",
                      type: "metric",
                    },
                    {
                      text: "2026-12-05",
                      type: "text",
                    },
                    {
                      text: "手动录入",
                      type: "text",
                    },
                    {
                      text: "记录已就绪。",
                      type: "text",
                    },
                    {
                      label: "查看 USD 汇率",
                      action: "pair-usd",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "HKD → CNY",
                  type: "card",
                  children: [
                    {
                      value: "—",
                      caption: "暂无可用汇率",
                      type: "metric",
                    },
                    {
                      text: "加载失败 · 2026-12-05T09:30:00Z",
                      type: "text",
                    },
                    {
                      label: "已选 HKD 汇率",
                      action: "pair-hkd",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "1 HKD 兑人民币",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "rate-period",
                        label: "期间",
                        binding: "state",
                        value: "month",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "week",
                              label: "近 7 天",
                            },
                            {
                              value: "month",
                              label: "近 30 天",
                            },
                            {
                              value: "quarter",
                              label: "近 90 天",
                            },
                            {
                              value: "year-to-date",
                              label: "今年以来",
                            },
                            {
                              value: "year",
                              label: "近 1 年",
                            },
                            {
                              value: "all",
                              label: "全部",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                    {
                      text: "2026-11-06 — 2026-12-05",
                      type: "text",
                    },
                    {
                      text: "本期间没有已保存的汇率。",
                      type: "text",
                    },
                    {
                      text: "历史刷新：暂无刷新状态。",
                      type: "text",
                    },
                    {
                      label: "手动录入今日汇率",
                      action: "edit-today-rate",
                      type: "button",
                    },
                    {
                      label: "重试获取",
                      action: "retry-rate",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "本期汇率记录",
                  type: "card",
                  children: [
                    {
                      text: "本期尚无汇率记录。",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "共 0 个汇率",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "未计入净资产",
                  type: "card",
                  children: [
                    {
                      text: "缺少汇率，以下实际资产或负债尚未折算。",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "资金账户",
                          value: "港币项目 1",
                        },
                        {
                          title: "负债",
                          value: "港币项目 2",
                        },
                        {
                          title: "持仓",
                          value: "港币项目 3",
                        },
                        {
                          title: "资金账户",
                          value: "港币项目 4",
                        },
                        {
                          title: "负债",
                          value: "港币项目 5",
                        },
                        {
                          title: "持仓",
                          value: "港币项目 6",
                        },
                        {
                          title: "资金账户",
                          value: "港币项目 7",
                        },
                        {
                          title: "负债",
                          value: "港币项目 8",
                        },
                      ],
                      type: "list",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 / 共 10 个项目",
                          type: "text",
                        },
                        {
                          label: "下一页项目",
                          action: "affected-next",
                          payload: {
                            offset: 8,
                          },
                          type: "button",
                        },
                      ],
                    },
                  ],
                },
                {
                  label: "打开原生价格与汇率",
                  action: "native-detail",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-valuation-closes",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "valuation",
          params: {
            security: "fund-1",
            currency: "",
            section: "closes",
          },
        },
        storage: {},
        state: {
          "scope-key": '["fund-1","","closes"]',
          section: "closes",
          currency: "USD",
          "groups-offset": 0,
          "close-group": null,
          "versions-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "closes",
        query: "valuation-closes",
        value: {
          security: "fund-1",
          page: {
            offset: 0,
            limit: 8,
            total: 2,
            items: [
              {
                key: {
                  market: "cn_a",
                  symbol: "510300.SH",
                  currency: "CNY",
                  day: "2026-12-04",
                },
                latest: {
                  provider: "fixture",
                  open_scaled: "4100000",
                  high_scaled: "4300000",
                  low_scaled: "4000000",
                  close_scaled: "4123456",
                  volume: "9007199254740993",
                  fetched_at: "2026-12-05T10:00:00Z",
                },
                version_count: 7,
              },
              {
                key: {
                  market: "cn_a",
                  symbol: "510300.SH",
                  currency: "CNY",
                  day: "2026-12-03",
                },
                latest: {
                  provider: "fixture",
                  open_scaled: "4100000",
                  high_scaled: "4300000",
                  low_scaled: "4000000",
                  close_scaled: "4123456",
                  volume: "9007199254740993",
                  fetched_at: "2026-12-04T10:00:00Z",
                },
                version_count: 1,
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
                  title: "维护范围",
                  type: "card",
                  children: [
                    {
                      text: "仅呈现当前持仓标的的记录。",
                      type: "text",
                    },
                    {
                      control: {
                        key: "section",
                        label: "维护内容",
                        binding: "state",
                        value: "closes",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "closes",
                              label: "收盘价版本",
                            },
                            {
                              value: "changes",
                              label: "估值变动",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                  ],
                },
                {
                  title: "收盘价分组",
                  type: "card",
                  children: [
                    {
                      text: "按市场、标的和日期保存原始收盘价，点开分组可查看全部历史版本。",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "510300.SH · 2026-12-04",
                          action: "close-group-0",
                          payload: {
                            group: {
                              market: "cn_a",
                              symbol: "510300.SH",
                              currency: "CNY",
                              day: "2026-12-04",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "A 股 · CNY",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "最新收盘价",
                              value: "CNY 4.123456",
                            },
                            {
                              title: "历史版本",
                              value: "7 个版本",
                            },
                            {
                              title: "来源",
                              value: "fixture",
                            },
                            {
                              title: "获取时间",
                              value: "2026-12-05T10:00:00Z",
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
                          label: "510300.SH · 2026-12-03",
                          action: "close-group-1",
                          payload: {
                            group: {
                              market: "cn_a",
                              symbol: "510300.SH",
                              currency: "CNY",
                              day: "2026-12-03",
                            },
                          },
                          type: "button",
                        },
                        {
                          text: "A 股 · CNY",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "最新收盘价",
                              value: "CNY 4.123456",
                            },
                            {
                              title: "历史版本",
                              value: "1 个版本",
                            },
                            {
                              title: "来源",
                              value: "fixture",
                            },
                            {
                              title: "获取时间",
                              value: "2026-12-04T10:00:00Z",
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
                          text: "第 1–2 / 共 2 个分组",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  label: "打开原生价格与汇率",
                  action: "native-detail",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-valuation-versions",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "valuation",
          params: {
            security: "fund-1",
            currency: "",
            section: "closes",
          },
        },
        storage: {},
        state: {
          "scope-key": '["fund-1","","closes"]',
          section: "closes",
          currency: "USD",
          "groups-offset": 0,
          "close-group": {
            market: "cn_a",
            symbol: "510300.SH",
            day: "2026-12-04",
            currency: "CNY",
          },
          "versions-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "versions",
        query: "valuation-close-versions",
        value: {
          security: "fund-1",
          group: {
            market: "cn_a",
            symbol: "510300.SH",
            currency: "CNY",
            day: "2026-12-04",
          },
          page: {
            offset: 0,
            limit: 6,
            total: 7,
            items: [
              {
                provider: "fixture",
                open_scaled: "4100000",
                high_scaled: "4300000",
                low_scaled: "4000000",
                close_scaled: "4123456",
                volume: "9007199254740993",
                fetched_at: "2026-12-05T10:00:00Z",
              },
              {
                provider: "fixture",
                open_scaled: "4100000",
                high_scaled: "4300000",
                low_scaled: "4000000",
                close_scaled: "4123455",
                volume: null,
                fetched_at: "2026-12-05T09:00:00Z",
              },
              {
                provider: "fixture",
                open_scaled: "4100000",
                high_scaled: "4300000",
                low_scaled: "4000000",
                close_scaled: "4123454",
                volume: "0",
                fetched_at: "2026-12-05T08:00:00Z",
              },
              {
                provider: "fixture",
                open_scaled: "4100000",
                high_scaled: "4300000",
                low_scaled: "4000000",
                close_scaled: "4123453",
                volume: "9007199254740993",
                fetched_at: "2026-12-05T07:00:00Z",
              },
              {
                provider: "fixture",
                open_scaled: "4100000",
                high_scaled: "4300000",
                low_scaled: "4000000",
                close_scaled: "4123452",
                volume: "9007199254740993",
                fetched_at: "2026-12-05T06:00:00Z",
              },
              {
                provider: "fixture",
                open_scaled: "4100000",
                high_scaled: "4300000",
                low_scaled: "4000000",
                close_scaled: "4123451",
                volume: "9007199254740993",
                fetched_at: "2026-12-05T05:00:00Z",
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
                  title: "维护范围",
                  type: "card",
                  children: [
                    {
                      text: "仅呈现当前持仓标的的记录。",
                      type: "text",
                    },
                    {
                      control: {
                        key: "section",
                        label: "维护内容",
                        binding: "state",
                        value: "closes",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "closes",
                              label: "收盘价版本",
                            },
                            {
                              value: "changes",
                              label: "估值变动",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                  ],
                },
                {
                  title: "收盘价历史版本",
                  type: "card",
                  children: [
                    {
                      text: "A 股 · 510300.SH · CNY",
                      type: "text",
                    },
                    {
                      text: "2026-12-04",
                      type: "text",
                    },
                    {
                      label: "返回收盘价分组",
                      action: "close-back",
                      type: "button",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "获取于 2026-12-05T10:00:00Z",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "开盘",
                              value: "CNY 4.1",
                            },
                            {
                              title: "最高",
                              value: "CNY 4.3",
                            },
                            {
                              title: "最低",
                              value: "CNY 4",
                            },
                            {
                              title: "收盘",
                              value: "CNY 4.123456",
                            },
                            {
                              title: "成交量（源单位）",
                              value: "9007199254740993",
                            },
                            {
                              title: "来源",
                              value: "fixture",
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
                          text: "获取于 2026-12-05T09:00:00Z",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "开盘",
                              value: "CNY 4.1",
                            },
                            {
                              title: "最高",
                              value: "CNY 4.3",
                            },
                            {
                              title: "最低",
                              value: "CNY 4",
                            },
                            {
                              title: "收盘",
                              value: "CNY 4.123455",
                            },
                            {
                              title: "成交量（源单位）",
                              value: "未记录",
                            },
                            {
                              title: "来源",
                              value: "fixture",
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
                          text: "获取于 2026-12-05T08:00:00Z",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "开盘",
                              value: "CNY 4.1",
                            },
                            {
                              title: "最高",
                              value: "CNY 4.3",
                            },
                            {
                              title: "最低",
                              value: "CNY 4",
                            },
                            {
                              title: "收盘",
                              value: "CNY 4.123454",
                            },
                            {
                              title: "成交量（源单位）",
                              value: "0",
                            },
                            {
                              title: "来源",
                              value: "fixture",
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
                          text: "获取于 2026-12-05T07:00:00Z",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "开盘",
                              value: "CNY 4.1",
                            },
                            {
                              title: "最高",
                              value: "CNY 4.3",
                            },
                            {
                              title: "最低",
                              value: "CNY 4",
                            },
                            {
                              title: "收盘",
                              value: "CNY 4.123453",
                            },
                            {
                              title: "成交量（源单位）",
                              value: "9007199254740993",
                            },
                            {
                              title: "来源",
                              value: "fixture",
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
                          text: "获取于 2026-12-05T06:00:00Z",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "开盘",
                              value: "CNY 4.1",
                            },
                            {
                              title: "最高",
                              value: "CNY 4.3",
                            },
                            {
                              title: "最低",
                              value: "CNY 4",
                            },
                            {
                              title: "收盘",
                              value: "CNY 4.123452",
                            },
                            {
                              title: "成交量（源单位）",
                              value: "9007199254740993",
                            },
                            {
                              title: "来源",
                              value: "fixture",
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
                          text: "获取于 2026-12-05T05:00:00Z",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "开盘",
                              value: "CNY 4.1",
                            },
                            {
                              title: "最高",
                              value: "CNY 4.3",
                            },
                            {
                              title: "最低",
                              value: "CNY 4",
                            },
                            {
                              title: "收盘",
                              value: "CNY 4.123451",
                            },
                            {
                              title: "成交量（源单位）",
                              value: "9007199254740993",
                            },
                            {
                              title: "来源",
                              value: "fixture",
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
                          text: "第 1–6 / 共 7 个版本",
                          type: "text",
                        },
                        {
                          label: "下一页版本",
                          action: "close-versions-next",
                          payload: {
                            offset: 6,
                          },
                          type: "button",
                        },
                      ],
                    },
                  ],
                },
                {
                  label: "打开原生价格与汇率",
                  action: "native-detail",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
  {
    id: "view-valuation-changes",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "valuation",
          params: {
            security: "",
            currency: "",
            section: "changes",
          },
        },
        storage: {},
        state: {
          "scope-key": '["","","changes"]',
          section: "changes",
          currency: "USD",
          "changes-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "changes",
        query: "valuation-changes",
        value: {
          security: null,
          page: {
            offset: 0,
            limit: 8,
            total: 4,
            items: [
              {
                id: "103",
                kind: "security",
                security: "fund-1",
                name: "基金 A",
                currency: "CNY",
                day: "2026-12-04",
                received_at: "2026-12-05T10:00:00Z",
                value_scaled: "4123456",
                source: "fixture:close",
                symbol: "510300.SH",
                previous_binding: true,
                baseline: false,
              },
              {
                id: "102",
                kind: "rate",
                security: null,
                name: "USD → CNY",
                currency: "USD",
                day: "2026-12-05",
                received_at: "2026-12-05T09:00:00Z",
                value_scaled: "7212345",
                source: "manual",
                symbol: null,
                previous_binding: false,
                baseline: true,
              },
              {
                id: "101",
                kind: "security",
                security: "fund-1",
                name: "基金 A",
                currency: "CNY",
                day: "2026-12-03",
                received_at: "2026-12-05T08:00:00Z",
                value_scaled: "0",
                source: "manual_retracted",
                symbol: null,
                previous_binding: false,
                baseline: false,
              },
              {
                id: "100",
                kind: "security",
                security: "old-fund",
                name: "历史持仓",
                currency: null,
                day: "2026-12-01",
                received_at: "2026-12-04T08:00:00Z",
                value_scaled: "1234567",
                source: null,
                symbol: null,
                previous_binding: false,
                baseline: true,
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
                  title: "维护范围",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "section",
                        label: "维护内容",
                        binding: "state",
                        value: "changes",
                        spec: {
                          type: "chips",
                          options: [
                            {
                              value: "rates",
                              label: "汇率",
                            },
                            {
                              value: "closes",
                              label: "收盘价版本",
                            },
                            {
                              value: "changes",
                              label: "估值变动",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                  ],
                },
                {
                  title: "估值变动记录",
                  type: "card",
                  children: [
                    {
                      text: "保留实际收到的汇率与价格观察、来源及记录时间；这不是净值变化或收益计算。",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "基金 A",
                          type: "text",
                        },
                        {
                          text: "标的价格变动 · 2026-12-04",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "记录值",
                              value: "CNY 4.123456",
                            },
                            {
                              title: "来源",
                              value: "fixture:close",
                            },
                            {
                              title: "记录时间",
                              value: "2026-12-05T10:00:00Z",
                            },
                            {
                              title: "标的代码",
                              value: "510300.SH",
                            },
                            {
                              title: "原绑定",
                              value: "是",
                            },
                            {
                              title: "基线留存",
                              value: "否",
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
                          text: "USD → CNY",
                          type: "text",
                        },
                        {
                          text: "汇率变动 · 2026-12-05",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "记录值",
                              value: "CNY 7.212345 / USD",
                            },
                            {
                              title: "来源",
                              value: "手动录入",
                            },
                            {
                              title: "原有记录留存于",
                              value: "2026-12-05T09:00:00Z",
                            },
                            {
                              title: "原绑定",
                              value: "否",
                            },
                            {
                              title: "基线留存",
                              value: "是",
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
                          text: "基金 A",
                          type: "text",
                        },
                        {
                          text: "标的价格变动 · 2026-12-03",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "撤回记录值",
                              value: "CNY 0",
                            },
                            {
                              title: "来源",
                              value: "手动记录已撤回",
                            },
                            {
                              title: "记录时间",
                              value: "2026-12-05T08:00:00Z",
                            },
                            {
                              title: "标的代码",
                              value: "未记录",
                            },
                            {
                              title: "原绑定",
                              value: "否",
                            },
                            {
                              title: "基线留存",
                              value: "否",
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
                          text: "历史持仓",
                          type: "text",
                        },
                        {
                          text: "标的价格变动 · 2026-12-01",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "记录值",
                              value: "1.234567（币种未记录）",
                            },
                            {
                              title: "来源",
                              value: "来源未记录",
                            },
                            {
                              title: "原有记录留存于",
                              value: "2026-12-04T08:00:00Z",
                            },
                            {
                              title: "标的代码",
                              value: "未记录",
                            },
                            {
                              title: "原绑定",
                              value: "否",
                            },
                            {
                              title: "基线留存",
                              value: "是",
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
                          text: "第 1–4 / 共 4 条变动",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  label: "打开原生价格与汇率",
                  action: "native-detail",
                  type: "button",
                },
              ],
            },
          },
        ],
      },
    },
  },
]);
