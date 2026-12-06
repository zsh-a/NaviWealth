import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-history-default-range",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "history",
          params: {
            from: "",
            to: "",
          },
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "history",
          query: {
            type: "asset-history",
            period: "month",
            page: {
              offset: 0,
              limit: 8,
            },
            gaps: {
              offset: 0,
              limit: 8,
            },
          },
        },
        state: {
          "history-period": "month",
          "history-query-period": "month",
          "history-points-offset": 0,
          "history-gaps-offset": 0,
          "history-end": null,
          "breakdown-offset": 0,
        },
      },
    },
  },
  {
    id: "view-history-comparison",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "history",
          params: {
            from: "2026-12-01",
            to: "2026-12-03",
          },
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "history",
          query: {
            type: "asset-history",
            period: "comparison",
            page: {
              offset: 0,
              limit: 8,
            },
            gaps: {
              offset: 0,
              limit: 8,
            },
          },
        },
        state: {
          "history-period": "comparison",
          "history-query-period": "comparison",
          "history-points-offset": 0,
          "history-gaps-offset": 0,
          "history-end": null,
          "breakdown-offset": 0,
        },
      },
    },
  },
  {
    id: "view-history-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "history",
          params: {
            from: "2026-12-01",
            to: "2026-12-03",
          },
        },
        storage: {},
        state: {
          "history-period": "comparison",
          "history-query-period": "comparison",
          "history-points-offset": 0,
          "history-gaps-offset": 0,
          "history-end": null,
          "breakdown-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "history",
        query: "asset-history",
        value: {
          day: "2026-12-06",
          period: "comparison",
          from: "2026-12-01",
          to: "2026-12-03",
          first_record: "2026-12-01",
          points: {
            offset: 0,
            limit: 8,
            total: 3,
            items: [
              {
                day: "2026-12-03",
                net_minor: "11000",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-12-02",
                net_minor: "10000",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-12-01",
                net_minor: null,
                missing_currencies: ["USD"],
                status: "missing-fx",
              },
            ],
          },
          trend: [
            {
              day: "2026-12-02",
              net_minor: "10000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-12-03",
              net_minor: "11000",
              missing_currencies: [],
              status: "complete",
            },
          ],
          baseline: {
            day: "2026-12-01",
            net_minor: null,
            missing_currencies: ["USD"],
            status: "missing-fx",
          },
          latest: {
            day: "2026-12-03",
            net_minor: "11000",
            missing_currencies: [],
            status: "complete",
          },
          change_minor: null,
          complete_days: 2,
          gaps: {
            offset: 0,
            limit: 8,
            total: 1,
            items: [
              {
                kind: "missing-fx",
                currency: "USD",
                from: "2026-12-01",
                to: "2026-12-01",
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
                  title: "资产估算历史",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "history-period",
                        binding: "state",
                        label: "期间",
                        value: "comparison",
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
                            {
                              value: "comparison",
                              label: "本次对比",
                            },
                          ],
                        },
                      },
                      type: "control",
                    },
                    {
                      text: "2026-12-01 — 2026-12-03",
                      type: "text",
                    },
                    {
                      value: "CNY 110.00",
                      caption: "2026-12-03 · 期末估算净资产",
                      type: "metric",
                    },
                    {
                      text: "期初或期末估值不完整，无法计算变化。",
                      type: "text",
                    },
                    {
                      label: "资产估算趋势",
                      unit: "CNY",
                      points: [
                        {
                          day: "2026-12-02",
                          value: 100,
                        },
                        {
                          day: "2026-12-03",
                          value: 110,
                        },
                      ],
                      sparse: true,
                      connect_observed: true,
                      inspect: true,
                      type: "sparkline",
                    },
                    {
                      text: "2 / 3 日完整估值",
                      type: "text",
                    },
                    {
                      text: "趋势仅连接完整估值日期，缺失日期不参与；完整的缺失区间与每日估值见下方。",
                      type: "text",
                    },
                    {
                      label: "查看区间变化来源",
                      action: "history-breakdown",
                      payload: {
                        end: "2026-12-03",
                      },
                      type: "button",
                    },
                    {
                      label: "请求此区间历史行情",
                      action: "history-refresh",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "估值缺失区间",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "缺少 USD 汇率 · 2026-12-01",
                          type: "text",
                        },
                        {
                          label: "查看该区间汇率",
                          action: "history-gap-0",
                          payload: {
                            currency: "USD",
                            from: "2026-12-01",
                            to: "2026-12-01",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–1 / 共 1 缺失区间",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "每日估值",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-03 · CNY 110.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-03 变化来源",
                          action: "history-day-0",
                          payload: {
                            end: "2026-12-03",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-02 · CNY 100.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-02 变化来源",
                          action: "history-day-1",
                          payload: {
                            end: "2026-12-02",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-01 · 缺少汇率：USD",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-01 变化来源",
                          action: "history-day-2",
                          payload: {
                            end: "2026-12-01",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–3 / 共 3 日估值",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  title: "估值依据",
                  type: "card",
                  children: [
                    {
                      text: "根据所选日期前的账本、持仓、价格及汇率重新计算。没有行情的持仓按成本估值。该结果不是历史留存快照。",
                      type: "text",
                    },
                    {
                      label: "查看净值快照",
                      action: "history-snapshots",
                      type: "button",
                    },
                    {
                      label: "打开原生资产变化",
                      action: "history-native",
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
  {
    id: "view-history-gaps",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "history",
          params: {
            from: "",
            to: "",
          },
        },
        storage: {},
        state: {
          "history-period": "all",
          "history-query-period": "all",
          "history-points-offset": 0,
          "history-gaps-offset": 0,
          "history-end": null,
          "breakdown-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "history",
        query: "asset-history",
        value: {
          day: "2026-12-06",
          period: "all",
          from: "2026-08-29",
          to: "2026-12-06",
          first_record: "2026-08-29",
          points: {
            offset: 0,
            limit: 8,
            total: 100,
            items: [
              {
                day: "2026-12-06",
                net_minor: "19900",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-12-05",
                net_minor: "19800",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-12-04",
                net_minor: "19700",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-12-03",
                net_minor: "19600",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-12-02",
                net_minor: "19500",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-12-01",
                net_minor: "19400",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-11-30",
                net_minor: "19300",
                missing_currencies: [],
                status: "complete",
              },
              {
                day: "2026-11-29",
                net_minor: "19200",
                missing_currencies: [],
                status: "complete",
              },
            ],
          },
          trend: [
            {
              day: "2026-08-29",
              net_minor: "10000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-08-30",
              net_minor: "10100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-08-31",
              net_minor: "10200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-01",
              net_minor: "10300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-02",
              net_minor: "10400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-03",
              net_minor: "10500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-04",
              net_minor: "10600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-05",
              net_minor: "10700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-06",
              net_minor: "10800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-08",
              net_minor: "11000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-09",
              net_minor: "11100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-10",
              net_minor: "11200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-11",
              net_minor: "11300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-12",
              net_minor: "11400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-13",
              net_minor: "11500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-14",
              net_minor: "11600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-15",
              net_minor: "11700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-16",
              net_minor: "11800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-18",
              net_minor: "12000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-19",
              net_minor: "12100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-20",
              net_minor: "12200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-21",
              net_minor: "12300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-22",
              net_minor: "12400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-23",
              net_minor: "12500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-24",
              net_minor: "12600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-25",
              net_minor: "12700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-26",
              net_minor: "12800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-28",
              net_minor: "13000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-29",
              net_minor: "13100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-09-30",
              net_minor: "13200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-01",
              net_minor: "13300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-02",
              net_minor: "13400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-03",
              net_minor: "13500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-04",
              net_minor: "13600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-05",
              net_minor: "13700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-06",
              net_minor: "13800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-08",
              net_minor: "14000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-09",
              net_minor: "14100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-10",
              net_minor: "14200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-11",
              net_minor: "14300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-12",
              net_minor: "14400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-13",
              net_minor: "14500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-14",
              net_minor: "14600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-15",
              net_minor: "14700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-16",
              net_minor: "14800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-18",
              net_minor: "15000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-19",
              net_minor: "15100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-20",
              net_minor: "15200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-21",
              net_minor: "15300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-22",
              net_minor: "15400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-23",
              net_minor: "15500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-24",
              net_minor: "15600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-25",
              net_minor: "15700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-26",
              net_minor: "15800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-28",
              net_minor: "16000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-29",
              net_minor: "16100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-30",
              net_minor: "16200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-10-31",
              net_minor: "16300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-01",
              net_minor: "16400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-02",
              net_minor: "16500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-03",
              net_minor: "16600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-04",
              net_minor: "16700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-05",
              net_minor: "16800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-07",
              net_minor: "17000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-08",
              net_minor: "17100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-09",
              net_minor: "17200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-10",
              net_minor: "17300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-11",
              net_minor: "17400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-12",
              net_minor: "17500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-13",
              net_minor: "17600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-14",
              net_minor: "17700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-15",
              net_minor: "17800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-17",
              net_minor: "18000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-18",
              net_minor: "18100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-19",
              net_minor: "18200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-20",
              net_minor: "18300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-21",
              net_minor: "18400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-22",
              net_minor: "18500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-23",
              net_minor: "18600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-24",
              net_minor: "18700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-25",
              net_minor: "18800",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-27",
              net_minor: "19000",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-28",
              net_minor: "19100",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-29",
              net_minor: "19200",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-11-30",
              net_minor: "19300",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-12-01",
              net_minor: "19400",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-12-02",
              net_minor: "19500",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-12-03",
              net_minor: "19600",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-12-04",
              net_minor: "19700",
              missing_currencies: [],
              status: "complete",
            },
            {
              day: "2026-12-06",
              net_minor: "19900",
              missing_currencies: [],
              status: "complete",
            },
          ],
          baseline: {
            day: "2026-08-29",
            net_minor: "10000",
            missing_currencies: [],
            status: "complete",
          },
          latest: {
            day: "2026-12-06",
            net_minor: "19900",
            missing_currencies: [],
            status: "complete",
          },
          change_minor: "9900",
          complete_days: 100,
          gaps: {
            offset: 0,
            limit: 8,
            total: 0,
            items: [],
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
                  title: "资产估算历史",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "history-period",
                        binding: "state",
                        label: "期间",
                        value: "all",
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
                      text: "2026-08-29 — 2026-12-06",
                      type: "text",
                    },
                    {
                      value: "CNY 199.00",
                      caption: "2026-12-06 · 期末估算净资产",
                      type: "metric",
                    },
                    {
                      text: "较 2026-08-29：CNY +99.00",
                      type: "text",
                    },
                    {
                      label: "资产估算趋势",
                      unit: "CNY",
                      points: [
                        {
                          day: "2026-08-29",
                          value: 100,
                        },
                        {
                          day: "2026-08-30",
                          value: 101,
                        },
                        {
                          day: "2026-08-31",
                          value: 102,
                        },
                        {
                          day: "2026-09-01",
                          value: 103,
                        },
                        {
                          day: "2026-09-02",
                          value: 104,
                        },
                        {
                          day: "2026-09-03",
                          value: 105,
                        },
                        {
                          day: "2026-09-04",
                          value: 106,
                        },
                        {
                          day: "2026-09-05",
                          value: 107,
                        },
                        {
                          day: "2026-09-06",
                          value: 108,
                        },
                        {
                          day: "2026-09-08",
                          value: 110,
                        },
                        {
                          day: "2026-09-09",
                          value: 111,
                        },
                        {
                          day: "2026-09-10",
                          value: 112,
                        },
                        {
                          day: "2026-09-11",
                          value: 113,
                        },
                        {
                          day: "2026-09-12",
                          value: 114,
                        },
                        {
                          day: "2026-09-13",
                          value: 115,
                        },
                        {
                          day: "2026-09-14",
                          value: 116,
                        },
                        {
                          day: "2026-09-15",
                          value: 117,
                        },
                        {
                          day: "2026-09-16",
                          value: 118,
                        },
                        {
                          day: "2026-09-18",
                          value: 120,
                        },
                        {
                          day: "2026-09-19",
                          value: 121,
                        },
                        {
                          day: "2026-09-20",
                          value: 122,
                        },
                        {
                          day: "2026-09-21",
                          value: 123,
                        },
                        {
                          day: "2026-09-22",
                          value: 124,
                        },
                        {
                          day: "2026-09-23",
                          value: 125,
                        },
                        {
                          day: "2026-09-24",
                          value: 126,
                        },
                        {
                          day: "2026-09-25",
                          value: 127,
                        },
                        {
                          day: "2026-09-26",
                          value: 128,
                        },
                        {
                          day: "2026-09-28",
                          value: 130,
                        },
                        {
                          day: "2026-09-29",
                          value: 131,
                        },
                        {
                          day: "2026-09-30",
                          value: 132,
                        },
                        {
                          day: "2026-10-01",
                          value: 133,
                        },
                        {
                          day: "2026-10-02",
                          value: 134,
                        },
                        {
                          day: "2026-10-03",
                          value: 135,
                        },
                        {
                          day: "2026-10-04",
                          value: 136,
                        },
                        {
                          day: "2026-10-05",
                          value: 137,
                        },
                        {
                          day: "2026-10-06",
                          value: 138,
                        },
                        {
                          day: "2026-10-08",
                          value: 140,
                        },
                        {
                          day: "2026-10-09",
                          value: 141,
                        },
                        {
                          day: "2026-10-10",
                          value: 142,
                        },
                        {
                          day: "2026-10-11",
                          value: 143,
                        },
                        {
                          day: "2026-10-12",
                          value: 144,
                        },
                        {
                          day: "2026-10-13",
                          value: 145,
                        },
                        {
                          day: "2026-10-14",
                          value: 146,
                        },
                        {
                          day: "2026-10-15",
                          value: 147,
                        },
                        {
                          day: "2026-10-16",
                          value: 148,
                        },
                        {
                          day: "2026-10-18",
                          value: 150,
                        },
                        {
                          day: "2026-10-19",
                          value: 151,
                        },
                        {
                          day: "2026-10-20",
                          value: 152,
                        },
                        {
                          day: "2026-10-21",
                          value: 153,
                        },
                        {
                          day: "2026-10-22",
                          value: 154,
                        },
                        {
                          day: "2026-10-23",
                          value: 155,
                        },
                        {
                          day: "2026-10-24",
                          value: 156,
                        },
                        {
                          day: "2026-10-25",
                          value: 157,
                        },
                        {
                          day: "2026-10-26",
                          value: 158,
                        },
                        {
                          day: "2026-10-28",
                          value: 160,
                        },
                        {
                          day: "2026-10-29",
                          value: 161,
                        },
                        {
                          day: "2026-10-30",
                          value: 162,
                        },
                        {
                          day: "2026-10-31",
                          value: 163,
                        },
                        {
                          day: "2026-11-01",
                          value: 164,
                        },
                        {
                          day: "2026-11-02",
                          value: 165,
                        },
                        {
                          day: "2026-11-03",
                          value: 166,
                        },
                        {
                          day: "2026-11-04",
                          value: 167,
                        },
                        {
                          day: "2026-11-05",
                          value: 168,
                        },
                        {
                          day: "2026-11-07",
                          value: 170,
                        },
                        {
                          day: "2026-11-08",
                          value: 171,
                        },
                        {
                          day: "2026-11-09",
                          value: 172,
                        },
                        {
                          day: "2026-11-10",
                          value: 173,
                        },
                        {
                          day: "2026-11-11",
                          value: 174,
                        },
                        {
                          day: "2026-11-12",
                          value: 175,
                        },
                        {
                          day: "2026-11-13",
                          value: 176,
                        },
                        {
                          day: "2026-11-14",
                          value: 177,
                        },
                        {
                          day: "2026-11-15",
                          value: 178,
                        },
                        {
                          day: "2026-11-17",
                          value: 180,
                        },
                        {
                          day: "2026-11-18",
                          value: 181,
                        },
                        {
                          day: "2026-11-19",
                          value: 182,
                        },
                        {
                          day: "2026-11-20",
                          value: 183,
                        },
                        {
                          day: "2026-11-21",
                          value: 184,
                        },
                        {
                          day: "2026-11-22",
                          value: 185,
                        },
                        {
                          day: "2026-11-23",
                          value: 186,
                        },
                        {
                          day: "2026-11-24",
                          value: 187,
                        },
                        {
                          day: "2026-11-25",
                          value: 188,
                        },
                        {
                          day: "2026-11-27",
                          value: 190,
                        },
                        {
                          day: "2026-11-28",
                          value: 191,
                        },
                        {
                          day: "2026-11-29",
                          value: 192,
                        },
                        {
                          day: "2026-11-30",
                          value: 193,
                        },
                        {
                          day: "2026-12-01",
                          value: 194,
                        },
                        {
                          day: "2026-12-02",
                          value: 195,
                        },
                        {
                          day: "2026-12-03",
                          value: 196,
                        },
                        {
                          day: "2026-12-04",
                          value: 197,
                        },
                        {
                          day: "2026-12-06",
                          value: 199,
                        },
                      ],
                      sparse: true,
                      connect_observed: true,
                      inspect: true,
                      type: "sparkline",
                    },
                    {
                      text: "100 / 100 日完整估值",
                      type: "text",
                    },
                    {
                      text: "趋势抽取 90 个代表日期（含首末）；下方每日估值完整分页。",
                      type: "text",
                    },
                    {
                      label: "查看区间变化来源",
                      action: "history-breakdown",
                      payload: {
                        end: "2026-12-06",
                      },
                      type: "button",
                    },
                    {
                      label: "请求此区间历史行情",
                      action: "history-refresh",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "每日估值",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-06 · CNY 199.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-06 变化来源",
                          action: "history-day-0",
                          payload: {
                            end: "2026-12-06",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-05 · CNY 198.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-05 变化来源",
                          action: "history-day-1",
                          payload: {
                            end: "2026-12-05",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-04 · CNY 197.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-04 变化来源",
                          action: "history-day-2",
                          payload: {
                            end: "2026-12-04",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-03 · CNY 196.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-03 变化来源",
                          action: "history-day-3",
                          payload: {
                            end: "2026-12-03",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-02 · CNY 195.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-02 变化来源",
                          action: "history-day-4",
                          payload: {
                            end: "2026-12-02",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-12-01 · CNY 194.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-12-01 变化来源",
                          action: "history-day-5",
                          payload: {
                            end: "2026-12-01",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-30 · CNY 193.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-11-30 变化来源",
                          action: "history-day-6",
                          payload: {
                            end: "2026-11-30",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "2026-11-29 · CNY 192.00",
                          type: "text",
                        },
                        {
                          label: "查看 2026-11-29 变化来源",
                          action: "history-day-7",
                          payload: {
                            end: "2026-11-29",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 / 共 100 日估值",
                          type: "text",
                        },
                        {
                          label: "下一页日估值",
                          action: "history-points-next",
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
                  title: "估值依据",
                  type: "card",
                  children: [
                    {
                      text: "根据所选日期前的账本、持仓、价格及汇率重新计算。没有行情的持仓按成本估值。该结果不是历史留存快照。",
                      type: "text",
                    },
                    {
                      label: "查看净值快照",
                      action: "history-snapshots",
                      type: "button",
                    },
                    {
                      label: "打开原生资产变化",
                      action: "history-native",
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
  {
    id: "view-history-open-gap",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "history",
          params: {
            from: "2026-12-01",
            to: "2026-12-03",
          },
        },
        storage: {},
        state: {
          "history-period": "comparison",
          "history-query-period": "comparison",
          "history-points-offset": 0,
          "history-gaps-offset": 0,
          "history-end": null,
          "breakdown-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "history-gap-0",
        payload: {
          currency: "USD",
          from: "2026-12-01",
          to: "2026-12-01",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "asset-history-action",
            target: {
              type: "historical-rate",
              period: "comparison",
              currency: "USD",
              from: "2026-12-01",
              to: "2026-12-01",
            },
          },
        },
      },
    },
  },
  {
    id: "view-history-breakdown",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "history",
          params: {
            from: "",
            to: "",
          },
        },
        storage: {},
        state: {
          "history-period": "month",
          "history-query-period": "month",
          "history-points-offset": 0,
          "history-gaps-offset": 0,
          "history-end": "2026-12-06",
          "breakdown-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "breakdown",
        query: "asset-history-breakdown",
        value: {
          from: "2026-12-02",
          to: "2026-12-06",
          status: "complete",
          missing_currencies: [],
          start_minor: "10000",
          end_minor: "12000",
          change_minor: "2000",
          contributions: {
            income_minor: "1000",
            spending_minor: "-100",
            investment_minor: "300",
            openings_minor: "1000",
            adjustments_minor: "-200",
            exchange_minor: "0",
          },
          details: {
            offset: 0,
            limit: 8,
            total: 3,
            items: [
              {
                kind: "holding",
                id: "fund-a",
                name: "Fund",
                day: null,
                minor: "300",
              },
              {
                kind: "opening",
                id: "open-1",
                name: "New account",
                day: "2026-12-03",
                minor: "1000",
              },
              {
                kind: "adjustment",
                id: "adjust-1",
                name: "Check",
                day: "2026-12-05",
                minor: "-200",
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
                  title: "资产变化来源",
                  type: "card",
                  children: [
                    {
                      text: "2026-12-02 — 2026-12-06",
                      type: "text",
                    },
                    {
                      text: "CNY 100.00 → CNY 120.00",
                      type: "text",
                    },
                    {
                      value: "CNY +20.00",
                      caption: "净资产变化",
                      type: "metric",
                    },
                    {
                      items: [
                        {
                          title: "收入",
                          value: "CNY +10.00",
                        },
                        {
                          title: "支出",
                          value: "CNY −1.00",
                        },
                        {
                          title: "投资收益",
                          value: "CNY +3.00",
                        },
                        {
                          title: "期初录入",
                          value: "CNY +10.00",
                        },
                        {
                          title: "余额调整",
                          value: "CNY −2.00",
                        },
                        {
                          title: "汇率",
                          value: "CNY 0.00",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  title: "变化明细",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "Fund · CNY +3.00",
                          type: "text",
                        },
                        {
                          label: "查看 Fund",
                          action: "breakdown-row-0",
                          payload: {
                            kind: "holding",
                            id: "fund-a",
                            day: null,
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "New account · 2026-12-03 · CNY +10.00",
                          type: "text",
                        },
                        {
                          label: "查看 New account",
                          action: "breakdown-row-1",
                          payload: {
                            kind: "opening",
                            id: "open-1",
                            day: "2026-12-03",
                          },
                          type: "button",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "Check · 2026-12-05 · CNY −2.00",
                          type: "text",
                        },
                        {
                          label: "查看 Check",
                          action: "breakdown-row-2",
                          payload: {
                            kind: "adjustment",
                            id: "adjust-1",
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
                          text: "第 1–3 / 共 3 项明细",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  label: "返回资产估算历史",
                  action: "breakdown-back",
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
    id: "view-history-open-breakdown-row",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "history",
          params: {
            from: "",
            to: "",
          },
        },
        storage: {},
        state: {
          "history-period": "month",
          "history-query-period": "month",
          "history-points-offset": 0,
          "history-gaps-offset": 0,
          "history-end": "2026-12-06",
          "breakdown-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "breakdown-row-1",
        payload: {
          kind: "opening",
          id: "open-1",
          day: "2026-12-03",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "asset-history-action",
            target: {
              type: "open-transaction",
              period: "month",
              end: "2026-12-06",
              id: "open-1",
              day: "2026-12-03",
            },
          },
        },
      },
    },
  },
]);
