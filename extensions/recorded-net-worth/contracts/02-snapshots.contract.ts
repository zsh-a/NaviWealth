import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-snapshots-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "snapshots",
          params: {},
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "history",
          query: {
            type: "snapshot-history",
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
          "snapshot-period": "month",
          "query-period": "month",
          "snapshot-offset": 0,
          "gap-offset": 0,
          "selected-snapshot": null,
          "balance-offset": 0,
          "holding-offset": 0,
        },
      },
    },
  },
  {
    id: "view-snapshots-history",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "snapshots",
          params: {},
        },
        storage: {},
        state: {
          "snapshot-period": "year",
          "query-period": "year",
          "snapshot-offset": 0,
          "gap-offset": 0,
          "selected-snapshot": null,
          "balance-offset": 0,
          "holding-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "history",
        query: "snapshot-history",
        value: {
          day: "2026-12-06",
          period: "year",
          from: "2025-12-07",
          to: "2026-12-06",
          days: 110,
          trend: [
            {
              day: "2026-01-01",
              net_minor: "7000000",
            },
            {
              day: "2026-01-04",
              net_minor: "7050000",
            },
            {
              day: "2026-01-07",
              net_minor: "7100000",
            },
            {
              day: "2026-01-10",
              net_minor: "7150000",
            },
            {
              day: "2026-01-13",
              net_minor: "7200000",
            },
            {
              day: "2026-01-16",
              net_minor: "7250000",
            },
            {
              day: "2026-01-19",
              net_minor: "7300000",
            },
            {
              day: "2026-01-22",
              net_minor: "7350000",
            },
            {
              day: "2026-01-25",
              net_minor: "7400000",
            },
            {
              day: "2026-02-03",
              net_minor: "7550000",
            },
            {
              day: "2026-02-06",
              net_minor: "7600000",
            },
            {
              day: "2026-02-09",
              net_minor: "7650000",
            },
            {
              day: "2026-02-12",
              net_minor: "7700000",
            },
            {
              day: "2026-02-15",
              net_minor: "7750000",
            },
            {
              day: "2026-02-18",
              net_minor: "7800000",
            },
            {
              day: "2026-02-21",
              net_minor: "7850000",
            },
            {
              day: "2026-02-24",
              net_minor: "7900000",
            },
            {
              day: "2026-02-27",
              net_minor: "7950000",
            },
            {
              day: "2026-03-08",
              net_minor: "8100000",
            },
            {
              day: "2026-03-11",
              net_minor: "8150000",
            },
            {
              day: "2026-03-14",
              net_minor: "8200000",
            },
            {
              day: "2026-03-17",
              net_minor: "8250000",
            },
            {
              day: "2026-03-20",
              net_minor: "8300000",
            },
            {
              day: "2026-03-23",
              net_minor: "8350000",
            },
            {
              day: "2026-03-26",
              net_minor: "8400000",
            },
            {
              day: "2026-03-29",
              net_minor: "8450000",
            },
            {
              day: "2026-04-01",
              net_minor: "8500000",
            },
            {
              day: "2026-04-10",
              net_minor: "8650000",
            },
            {
              day: "2026-04-13",
              net_minor: "8700000",
            },
            {
              day: "2026-04-16",
              net_minor: "8750000",
            },
            {
              day: "2026-04-19",
              net_minor: "8800000",
            },
            {
              day: "2026-04-22",
              net_minor: "8850000",
            },
            {
              day: "2026-04-25",
              net_minor: "8900000",
            },
            {
              day: "2026-04-28",
              net_minor: "8950000",
            },
            {
              day: "2026-05-01",
              net_minor: "9000000",
            },
            {
              day: "2026-05-04",
              net_minor: "9050000",
            },
            {
              day: "2026-05-13",
              net_minor: "9200000",
            },
            {
              day: "2026-05-16",
              net_minor: "9250000",
            },
            {
              day: "2026-05-19",
              net_minor: "9300000",
            },
            {
              day: "2026-05-22",
              net_minor: "9350000",
            },
            {
              day: "2026-05-25",
              net_minor: "9400000",
            },
            {
              day: "2026-05-28",
              net_minor: "9450000",
            },
            {
              day: "2026-05-31",
              net_minor: "9500000",
            },
            {
              day: "2026-06-03",
              net_minor: "9550000",
            },
            {
              day: "2026-06-06",
              net_minor: "9600000",
            },
            {
              day: "2026-06-15",
              net_minor: "9750000",
            },
            {
              day: "2026-06-18",
              net_minor: "9800000",
            },
            {
              day: "2026-06-21",
              net_minor: "9850000",
            },
            {
              day: "2026-06-24",
              net_minor: "9900000",
            },
            {
              day: "2026-06-27",
              net_minor: "9950000",
            },
            {
              day: "2026-06-30",
              net_minor: "10000000",
            },
            {
              day: "2026-07-03",
              net_minor: "10050000",
            },
            {
              day: "2026-07-06",
              net_minor: "10100000",
            },
            {
              day: "2026-07-09",
              net_minor: "10150000",
            },
            {
              day: "2026-07-18",
              net_minor: "10300000",
            },
            {
              day: "2026-07-21",
              net_minor: "10350000",
            },
            {
              day: "2026-07-24",
              net_minor: "10400000",
            },
            {
              day: "2026-07-27",
              net_minor: "10450000",
            },
            {
              day: "2026-07-30",
              net_minor: "10500000",
            },
            {
              day: "2026-08-02",
              net_minor: "10550000",
            },
            {
              day: "2026-08-05",
              net_minor: "10600000",
            },
            {
              day: "2026-08-08",
              net_minor: "10650000",
            },
            {
              day: "2026-08-11",
              net_minor: "10700000",
            },
            {
              day: "2026-08-20",
              net_minor: "10850000",
            },
            {
              day: "2026-08-23",
              net_minor: "10900000",
            },
            {
              day: "2026-08-26",
              net_minor: "10950000",
            },
            {
              day: "2026-08-29",
              net_minor: "11000000",
            },
            {
              day: "2026-09-01",
              net_minor: "11050000",
            },
            {
              day: "2026-09-04",
              net_minor: "11100000",
            },
            {
              day: "2026-09-07",
              net_minor: "11150000",
            },
            {
              day: "2026-09-10",
              net_minor: "11200000",
            },
            {
              day: "2026-09-13",
              net_minor: "11250000",
            },
            {
              day: "2026-09-22",
              net_minor: "11400000",
            },
            {
              day: "2026-09-25",
              net_minor: "11450000",
            },
            {
              day: "2026-09-28",
              net_minor: "11500000",
            },
            {
              day: "2026-10-01",
              net_minor: "11550000",
            },
            {
              day: "2026-10-04",
              net_minor: "11600000",
            },
            {
              day: "2026-10-07",
              net_minor: "11650000",
            },
            {
              day: "2026-10-10",
              net_minor: "11700000",
            },
            {
              day: "2026-10-13",
              net_minor: "11750000",
            },
            {
              day: "2026-10-16",
              net_minor: "11800000",
            },
            {
              day: "2026-10-25",
              net_minor: "11950000",
            },
            {
              day: "2026-10-28",
              net_minor: "12000000",
            },
            {
              day: "2026-10-31",
              net_minor: "12050000",
            },
            {
              day: "2026-11-03",
              net_minor: "12100000",
            },
            {
              day: "2026-11-06",
              net_minor: "12150000",
            },
            {
              day: "2026-11-09",
              net_minor: "12200000",
            },
            {
              day: "2026-11-12",
              net_minor: "12250000",
            },
            {
              day: "2026-11-15",
              net_minor: "12300000",
            },
            {
              day: "2026-11-21",
              net_minor: "12400000",
            },
          ],
          baseline: {
            day: "2026-01-01",
            net_minor: "7000000",
          },
          latest: {
            day: "2026-11-21",
            net_minor: "12400000",
          },
          change_minor: "5400000",
          page: {
            offset: 0,
            limit: 8,
            total: 111,
            items: [
              {
                id: "1109",
                day: "2026-11-24",
                captured_at: "2026-11-24T12:00:00Z",
                net_minor: "12550000",
                missing_currencies: [],
              },
              {
                id: "1110",
                day: "2026-11-24",
                captured_at: "2026-11-24T11:59:59.123Z",
                net_minor: "12326544",
                missing_currencies: ["HKD"],
              },
              {
                id: "1108",
                day: "2026-11-21",
                captured_at: "2026-11-21T12:00:00Z",
                net_minor: "12400000",
                missing_currencies: [],
              },
              {
                id: "1107",
                day: "2026-11-18",
                captured_at: "2026-11-18T12:00:00Z",
                net_minor: "12350000",
                missing_currencies: [],
              },
              {
                id: "1106",
                day: "2026-11-15",
                captured_at: "2026-11-15T12:00:00Z",
                net_minor: "12300000",
                missing_currencies: [],
              },
              {
                id: "1105",
                day: "2026-11-12",
                captured_at: "2026-11-12T12:00:00Z",
                net_minor: "12250000",
                missing_currencies: [],
              },
              {
                id: "1104",
                day: "2026-11-09",
                captured_at: "2026-11-09T12:00:00Z",
                net_minor: "12200000",
                missing_currencies: [],
              },
              {
                id: "1103",
                day: "2026-11-06",
                captured_at: "2026-11-06T12:00:00Z",
                net_minor: "12150000",
                missing_currencies: [],
              },
            ],
          },
          gaps: {
            offset: 0,
            limit: 8,
            total: 10,
            items: [
              {
                day: "2026-11-24",
                missing_currencies: ["HKD"],
              },
              {
                day: "2026-10-22",
                missing_currencies: ["HKD"],
              },
              {
                day: "2026-09-19",
                missing_currencies: ["HKD"],
              },
              {
                day: "2026-08-17",
                missing_currencies: ["HKD"],
              },
              {
                day: "2026-07-15",
                missing_currencies: ["HKD"],
              },
              {
                day: "2026-06-12",
                missing_currencies: ["HKD"],
              },
              {
                day: "2026-05-10",
                missing_currencies: ["HKD"],
              },
              {
                day: "2026-04-07",
                missing_currencies: ["HKD"],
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
                  title: "每日最新留存",
                  type: "card",
                  children: [
                    {
                      control: {
                        key: "snapshot-period",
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
                      text: "2025-12-07 — 2026-12-06",
                      type: "text",
                    },
                    {
                      value: "CNY 124,000.00",
                      caption: "最新完整观测 · 2026-11-21",
                      type: "metric",
                    },
                    {
                      text: "较 2026-01-01：CNY +54,000.00",
                      type: "text",
                    },
                    {
                      label: "完整留存净值",
                      unit: "CNY",
                      points: [
                        {
                          day: "2026-01-01",
                          value: 70000,
                        },
                        {
                          day: "2026-01-04",
                          value: 70500,
                        },
                        {
                          day: "2026-01-07",
                          value: 71000,
                        },
                        {
                          day: "2026-01-10",
                          value: 71500,
                        },
                        {
                          day: "2026-01-13",
                          value: 72000,
                        },
                        {
                          day: "2026-01-16",
                          value: 72500,
                        },
                        {
                          day: "2026-01-19",
                          value: 73000,
                        },
                        {
                          day: "2026-01-22",
                          value: 73500,
                        },
                        {
                          day: "2026-01-25",
                          value: 74000,
                        },
                        {
                          day: "2026-02-03",
                          value: 75500,
                        },
                        {
                          day: "2026-02-06",
                          value: 76000,
                        },
                        {
                          day: "2026-02-09",
                          value: 76500,
                        },
                        {
                          day: "2026-02-12",
                          value: 77000,
                        },
                        {
                          day: "2026-02-15",
                          value: 77500,
                        },
                        {
                          day: "2026-02-18",
                          value: 78000,
                        },
                        {
                          day: "2026-02-21",
                          value: 78500,
                        },
                        {
                          day: "2026-02-24",
                          value: 79000,
                        },
                        {
                          day: "2026-02-27",
                          value: 79500,
                        },
                        {
                          day: "2026-03-08",
                          value: 81000,
                        },
                        {
                          day: "2026-03-11",
                          value: 81500,
                        },
                        {
                          day: "2026-03-14",
                          value: 82000,
                        },
                        {
                          day: "2026-03-17",
                          value: 82500,
                        },
                        {
                          day: "2026-03-20",
                          value: 83000,
                        },
                        {
                          day: "2026-03-23",
                          value: 83500,
                        },
                        {
                          day: "2026-03-26",
                          value: 84000,
                        },
                        {
                          day: "2026-03-29",
                          value: 84500,
                        },
                        {
                          day: "2026-04-01",
                          value: 85000,
                        },
                        {
                          day: "2026-04-10",
                          value: 86500,
                        },
                        {
                          day: "2026-04-13",
                          value: 87000,
                        },
                        {
                          day: "2026-04-16",
                          value: 87500,
                        },
                        {
                          day: "2026-04-19",
                          value: 88000,
                        },
                        {
                          day: "2026-04-22",
                          value: 88500,
                        },
                        {
                          day: "2026-04-25",
                          value: 89000,
                        },
                        {
                          day: "2026-04-28",
                          value: 89500,
                        },
                        {
                          day: "2026-05-01",
                          value: 90000,
                        },
                        {
                          day: "2026-05-04",
                          value: 90500,
                        },
                        {
                          day: "2026-05-13",
                          value: 92000,
                        },
                        {
                          day: "2026-05-16",
                          value: 92500,
                        },
                        {
                          day: "2026-05-19",
                          value: 93000,
                        },
                        {
                          day: "2026-05-22",
                          value: 93500,
                        },
                        {
                          day: "2026-05-25",
                          value: 94000,
                        },
                        {
                          day: "2026-05-28",
                          value: 94500,
                        },
                        {
                          day: "2026-05-31",
                          value: 95000,
                        },
                        {
                          day: "2026-06-03",
                          value: 95500,
                        },
                        {
                          day: "2026-06-06",
                          value: 96000,
                        },
                        {
                          day: "2026-06-15",
                          value: 97500,
                        },
                        {
                          day: "2026-06-18",
                          value: 98000,
                        },
                        {
                          day: "2026-06-21",
                          value: 98500,
                        },
                        {
                          day: "2026-06-24",
                          value: 99000,
                        },
                        {
                          day: "2026-06-27",
                          value: 99500,
                        },
                        {
                          day: "2026-06-30",
                          value: 100000,
                        },
                        {
                          day: "2026-07-03",
                          value: 100500,
                        },
                        {
                          day: "2026-07-06",
                          value: 101000,
                        },
                        {
                          day: "2026-07-09",
                          value: 101500,
                        },
                        {
                          day: "2026-07-18",
                          value: 103000,
                        },
                        {
                          day: "2026-07-21",
                          value: 103500,
                        },
                        {
                          day: "2026-07-24",
                          value: 104000,
                        },
                        {
                          day: "2026-07-27",
                          value: 104500,
                        },
                        {
                          day: "2026-07-30",
                          value: 105000,
                        },
                        {
                          day: "2026-08-02",
                          value: 105500,
                        },
                        {
                          day: "2026-08-05",
                          value: 106000,
                        },
                        {
                          day: "2026-08-08",
                          value: 106500,
                        },
                        {
                          day: "2026-08-11",
                          value: 107000,
                        },
                        {
                          day: "2026-08-20",
                          value: 108500,
                        },
                        {
                          day: "2026-08-23",
                          value: 109000,
                        },
                        {
                          day: "2026-08-26",
                          value: 109500,
                        },
                        {
                          day: "2026-08-29",
                          value: 110000,
                        },
                        {
                          day: "2026-09-01",
                          value: 110500,
                        },
                        {
                          day: "2026-09-04",
                          value: 111000,
                        },
                        {
                          day: "2026-09-07",
                          value: 111500,
                        },
                        {
                          day: "2026-09-10",
                          value: 112000,
                        },
                        {
                          day: "2026-09-13",
                          value: 112500,
                        },
                        {
                          day: "2026-09-22",
                          value: 114000,
                        },
                        {
                          day: "2026-09-25",
                          value: 114500,
                        },
                        {
                          day: "2026-09-28",
                          value: 115000,
                        },
                        {
                          day: "2026-10-01",
                          value: 115500,
                        },
                        {
                          day: "2026-10-04",
                          value: 116000,
                        },
                        {
                          day: "2026-10-07",
                          value: 116500,
                        },
                        {
                          day: "2026-10-10",
                          value: 117000,
                        },
                        {
                          day: "2026-10-13",
                          value: 117500,
                        },
                        {
                          day: "2026-10-16",
                          value: 118000,
                        },
                        {
                          day: "2026-10-25",
                          value: 119500,
                        },
                        {
                          day: "2026-10-28",
                          value: 120000,
                        },
                        {
                          day: "2026-10-31",
                          value: 120500,
                        },
                        {
                          day: "2026-11-03",
                          value: 121000,
                        },
                        {
                          day: "2026-11-06",
                          value: 121500,
                        },
                        {
                          day: "2026-11-09",
                          value: 122000,
                        },
                        {
                          day: "2026-11-12",
                          value: 122500,
                        },
                        {
                          day: "2026-11-15",
                          value: 123000,
                        },
                        {
                          day: "2026-11-21",
                          value: 124000,
                        },
                      ],
                      sparse: true,
                      connect_observed: true,
                      inspect: true,
                      type: "sparkline",
                    },
                    {
                      text: "110 个留存日期 · 100 日完整 · 10 日缺少汇率",
                      type: "text",
                    },
                    {
                      text: "图形保留 90 个完整代表日期（含首末）；下方快照完整分页。",
                      type: "text",
                    },
                    {
                      text: "同日只取最后一次留存构建趋势。图形仅连接实际完整观测；未留存或缺少汇率的日期不作为净值。",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "缺少汇率的日期",
                  type: "card",
                  children: [
                    {
                      text: "以下日期的最后一次留存尚不完整，未计入净值趋势。",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "2026-11-24",
                          value: "缺少汇率：HKD",
                        },
                        {
                          title: "2026-10-22",
                          value: "缺少汇率：HKD",
                        },
                        {
                          title: "2026-09-19",
                          value: "缺少汇率：HKD",
                        },
                        {
                          title: "2026-08-17",
                          value: "缺少汇率：HKD",
                        },
                        {
                          title: "2026-07-15",
                          value: "缺少汇率：HKD",
                        },
                        {
                          title: "2026-06-12",
                          value: "缺少汇率：HKD",
                        },
                        {
                          title: "2026-05-10",
                          value: "缺少汇率：HKD",
                        },
                        {
                          title: "2026-04-07",
                          value: "缺少汇率：HKD",
                        },
                      ],
                      type: "list",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 / 共 10 日",
                          type: "text",
                        },
                        {
                          label: "下一页缺少汇率日期",
                          action: "gaps-next",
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
                  title: "快照记录",
                  type: "card",
                  children: [
                    {
                      text: "每次留存独立保存，同日可有多次记录。留存时间以 UTC（Z）显示。",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "留存于 2026-11-24T12:00:00Z",
                          action: "snapshot-0",
                          payload: {
                            id: "1109",
                          },
                          type: "button",
                        },
                        {
                          text: "2026-11-24 · 净值 CNY 125,500.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "留存于 2026-11-24T11:59:59.123Z",
                          action: "snapshot-1",
                          payload: {
                            id: "1110",
                          },
                          type: "button",
                        },
                        {
                          text: "2026-11-24 · 已知金额 CNY 123,265.44",
                          type: "text",
                        },
                        {
                          text: "缺少汇率：HKD",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "留存于 2026-11-21T12:00:00Z",
                          action: "snapshot-2",
                          payload: {
                            id: "1108",
                          },
                          type: "button",
                        },
                        {
                          text: "2026-11-21 · 净值 CNY 124,000.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "留存于 2026-11-18T12:00:00Z",
                          action: "snapshot-3",
                          payload: {
                            id: "1107",
                          },
                          type: "button",
                        },
                        {
                          text: "2026-11-18 · 净值 CNY 123,500.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "留存于 2026-11-15T12:00:00Z",
                          action: "snapshot-4",
                          payload: {
                            id: "1106",
                          },
                          type: "button",
                        },
                        {
                          text: "2026-11-15 · 净值 CNY 123,000.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "留存于 2026-11-12T12:00:00Z",
                          action: "snapshot-5",
                          payload: {
                            id: "1105",
                          },
                          type: "button",
                        },
                        {
                          text: "2026-11-12 · 净值 CNY 122,500.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "留存于 2026-11-09T12:00:00Z",
                          action: "snapshot-6",
                          payload: {
                            id: "1104",
                          },
                          type: "button",
                        },
                        {
                          text: "2026-11-09 · 净值 CNY 122,000.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "留存于 2026-11-06T12:00:00Z",
                          action: "snapshot-7",
                          payload: {
                            id: "1103",
                          },
                          type: "button",
                        },
                        {
                          text: "2026-11-06 · 净值 CNY 121,500.00",
                          type: "text",
                        },
                      ],
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 / 共 111 次留存",
                          type: "text",
                        },
                        {
                          label: "下一页快照",
                          action: "snapshots-next",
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
                  label: "打开原生净值快照",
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
    id: "view-snapshots-open-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "snapshots",
          params: {},
        },
        storage: {},
        state: {
          "snapshot-period": "year",
          "query-period": "year",
          "snapshot-offset": 8,
          "gap-offset": 8,
          "selected-snapshot": null,
          "balance-offset": 0,
          "holding-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "snapshot-4",
        payload: {
          id: "1098",
        },
      },
      expected: {
        effect: {
          type: "query",
          id: "detail",
          query: {
            type: "snapshot-detail",
            id: "1098",
            balances: {
              offset: 0,
              limit: 8,
            },
            holdings: {
              offset: 0,
              limit: 8,
            },
          },
        },
        state: {
          "snapshot-period": "year",
          "query-period": "year",
          "snapshot-offset": 8,
          "gap-offset": 8,
          "selected-snapshot": "1098",
          "balance-offset": 0,
          "holding-offset": 0,
        },
      },
    },
  },
  {
    id: "view-snapshots-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "snapshots",
          params: {},
        },
        storage: {},
        state: {
          "snapshot-period": "year",
          "query-period": "year",
          "snapshot-offset": 8,
          "gap-offset": 8,
          "selected-snapshot": "1098",
          "balance-offset": 0,
          "holding-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "detail",
        query: "snapshot-detail",
        value: {
          summary: {
            id: "1098",
            day: "2026-10-22",
            captured_at: "2026-10-22T12:00:00Z",
            net_minor: "11900000",
            missing_currencies: ["HKD"],
          },
          assets_minor: "12930000",
          debt_minor: "1030000",
          balances: {
            offset: 0,
            limit: 8,
            total: 10,
            items: [
              {
                name: "留存港币账户",
                currency: "HKD",
                kind: "cash",
                native_minor: "9007199254740993",
              },
              {
                name: "旧现金账户",
                currency: "CNY",
                kind: "cash",
                native_minor: "420000",
              },
              {
                name: "旧银行账户",
                currency: "CNY",
                kind: "cash",
                native_minor: "2500000",
              },
              {
                name: "每日开销",
                currency: "CNY",
                kind: "cash",
                native_minor: "50000",
              },
              {
                name: "美元储蓄",
                currency: "USD",
                kind: "cash",
                native_minor: "100000",
              },
              {
                name: "信用账户",
                currency: "CNY",
                kind: "debt",
                native_minor: "-30000",
              },
              {
                name: "房贷",
                currency: "CNY",
                kind: "debt",
                native_minor: "-1000000",
              },
              {
                name: "旧券商资金",
                currency: "USD",
                kind: "cash",
                native_minor: "12040",
              },
            ],
          },
          holdings: {
            offset: 0,
            limit: 8,
            total: 9,
            items: [
              {
                id: "old-fund",
                name: "旧组合名",
                currency: "CNY",
                quantity_scaled: "10000000",
                cost_minor: "200000",
                value_minor: "245000",
                price_scaled: "245000000",
                price_day: "2026-10-22",
                source: "manual",
              },
              {
                id: "unquoted",
                name: "未报价旧持仓",
                currency: "HKD",
                quantity_scaled: "2500000",
                cost_minor: "125000",
                value_minor: "125000",
                price_scaled: null,
                price_day: null,
                source: "cost",
              },
              {
                id: "us-asset",
                name: "美元基金",
                currency: "USD",
                quantity_scaled: "1250000",
                cost_minor: "15000",
                value_minor: "15516",
                price_scaled: "124125000",
                price_day: "2026-10-22",
                source: "tencent:raw",
              },
              {
                id: "closed-asset",
                name: "已清仓标的",
                currency: "CNY",
                quantity_scaled: "0",
                cost_minor: "0",
                value_minor: "0",
                price_scaled: "10250000",
                price_day: "2026-10-22",
                source: "manual",
              },
              {
                id: "index-b",
                name: "指数基金",
                currency: "CNY",
                quantity_scaled: "10000000",
                cost_minor: "10000",
                value_minor: "15200",
                price_scaled: "15200000",
                price_day: "2026-10-22",
                source: "tencent",
              },
              {
                id: "index-c",
                name: "债券基金",
                currency: "CNY",
                quantity_scaled: "4500000",
                cost_minor: "4500",
                value_minor: "4726",
                price_scaled: "10501200",
                price_day: "2026-10-22",
                source: "tencent:raw",
              },
              {
                id: "hk-asset",
                name: "港币基金",
                currency: "HKD",
                quantity_scaled: "3000000",
                cost_minor: "6000",
                value_minor: "7500",
                price_scaled: "25000000",
                price_day: "2026-10-22",
                source: "tencent:raw",
              },
              {
                id: "money-fund",
                name: "货币基金",
                currency: "CNY",
                quantity_scaled: "18800000",
                cost_minor: "1980",
                value_minor: "2068",
                price_scaled: "1100000",
                price_day: "2026-10-22",
                source: "manual",
              },
            ],
          },
          rates: [
            {
              currency: "CNY",
              day: "2026-10-22",
              rate_scaled: "1000000",
              source: "base",
            },
            {
              currency: "USD",
              day: "2026-10-22",
              rate_scaled: "7100000",
              source: "frankfurter:ecb",
            },
          ],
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
                  title: "快照明细",
                  type: "card",
                  children: [
                    {
                      text: "留存日期 2026-10-22",
                      type: "text",
                    },
                    {
                      text: "留存于 2026-10-22T12:00:00Z",
                      type: "text",
                    },
                    {
                      value: "已知金额 CNY 119,000.00",
                      caption: "仅含可折算部分",
                      type: "metric",
                    },
                    {
                      items: [
                        {
                          title: "已知资产",
                          value: "CNY 129,300.00",
                        },
                        {
                          title: "已知负债",
                          value: "CNY 10,300.00",
                        },
                      ],
                      type: "list",
                    },
                    {
                      text: "缺少汇率：HKD",
                      type: "text",
                    },
                    {
                      text: "以下是本次快照保存的原始名称、金额与价格来源，不随当前账本变动。",
                      type: "text",
                    },
                    {
                      label: "返回快照记录",
                      action: "snapshot-back",
                      type: "button",
                    },
                  ],
                },
                {
                  title: "账户",
                  type: "card",
                  children: [
                    {
                      text: "原币账户余额，保留当时记录的正负号。",
                      type: "text",
                    },
                    {
                      items: [
                        {
                          title: "留存港币账户",
                          sub: "资金账户 · HKD",
                          value: "HKD 90,071,992,547,409.93",
                        },
                        {
                          title: "旧现金账户",
                          sub: "资金账户 · CNY",
                          value: "CNY 4,200.00",
                        },
                        {
                          title: "旧银行账户",
                          sub: "资金账户 · CNY",
                          value: "CNY 25,000.00",
                        },
                        {
                          title: "每日开销",
                          sub: "资金账户 · CNY",
                          value: "CNY 500.00",
                        },
                        {
                          title: "美元储蓄",
                          sub: "资金账户 · USD",
                          value: "USD 1,000.00",
                        },
                        {
                          title: "信用账户",
                          sub: "负债 · CNY",
                          value: "CNY −300.00",
                        },
                        {
                          title: "房贷",
                          sub: "负债 · CNY",
                          value: "CNY −10,000.00",
                        },
                        {
                          title: "旧券商资金",
                          sub: "资金账户 · USD",
                          value: "USD 120.40",
                        },
                      ],
                      type: "list",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 / 共 10 个账户",
                          type: "text",
                        },
                        {
                          label: "下一页账户",
                          action: "balances-next",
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
                  title: "持仓",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "旧组合名",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "10",
                            },
                            {
                              title: "成本",
                              value: "CNY 2,000.00",
                            },
                            {
                              title: "留存价值",
                              value: "CNY 2,450.00",
                            },
                            {
                              title: "单价",
                              value: "CNY 245",
                            },
                            {
                              title: "留存价格来源",
                              value: "手动录入",
                              sub: "2026-10-22",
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
                          text: "未报价旧持仓",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "2.5",
                            },
                            {
                              title: "成本",
                              value: "HKD 1,250.00",
                            },
                            {
                              title: "留存价值",
                              value: "HKD 1,250.00",
                            },
                            {
                              title: "单价",
                              value: "按成本计值",
                            },
                            {
                              title: "留存价格来源",
                              value: "按成本",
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
                          text: "美元基金",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "1.25",
                            },
                            {
                              title: "成本",
                              value: "USD 150.00",
                            },
                            {
                              title: "留存价值",
                              value: "USD 155.16",
                            },
                            {
                              title: "单价",
                              value: "USD 124.125",
                            },
                            {
                              title: "留存价格来源",
                              value: "腾讯未复权收盘价",
                              sub: "2026-10-22",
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
                          text: "已清仓标的",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "0",
                            },
                            {
                              title: "成本",
                              value: "CNY 0.00",
                            },
                            {
                              title: "留存价值",
                              value: "CNY 0.00",
                            },
                            {
                              title: "单价",
                              value: "CNY 10.25",
                            },
                            {
                              title: "留存价格来源",
                              value: "手动录入",
                              sub: "2026-10-22",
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
                          text: "指数基金",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "10",
                            },
                            {
                              title: "成本",
                              value: "CNY 100.00",
                            },
                            {
                              title: "留存价值",
                              value: "CNY 152.00",
                            },
                            {
                              title: "单价",
                              value: "CNY 15.2",
                            },
                            {
                              title: "留存价格来源",
                              value: "腾讯行情",
                              sub: "2026-10-22",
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
                          text: "债券基金",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "4.5",
                            },
                            {
                              title: "成本",
                              value: "CNY 45.00",
                            },
                            {
                              title: "留存价值",
                              value: "CNY 47.26",
                            },
                            {
                              title: "单价",
                              value: "CNY 10.5012",
                            },
                            {
                              title: "留存价格来源",
                              value: "腾讯未复权收盘价",
                              sub: "2026-10-22",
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
                          text: "港币基金",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "3",
                            },
                            {
                              title: "成本",
                              value: "HKD 60.00",
                            },
                            {
                              title: "留存价值",
                              value: "HKD 75.00",
                            },
                            {
                              title: "单价",
                              value: "HKD 25",
                            },
                            {
                              title: "留存价格来源",
                              value: "腾讯未复权收盘价",
                              sub: "2026-10-22",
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
                          text: "货币基金",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "18.8",
                            },
                            {
                              title: "成本",
                              value: "CNY 19.80",
                            },
                            {
                              title: "留存价值",
                              value: "CNY 20.68",
                            },
                            {
                              title: "单价",
                              value: "CNY 1.1",
                            },
                            {
                              title: "留存价格来源",
                              value: "手动录入",
                              sub: "2026-10-22",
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
                          text: "第 1–8 / 共 9 个持仓",
                          type: "text",
                        },
                        {
                          label: "下一页持仓",
                          action: "holdings-next",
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
                  title: "汇率",
                  type: "card",
                  children: [
                    {
                      type: "stack",
                      children: [
                        {
                          text: "CNY → CNY",
                          type: "text",
                        },
                        {
                          items: [
                            {
                              title: "留存汇率",
                              value: "1",
                            },
                            {
                              title: "汇率日期",
                              value: "2026-10-22",
                            },
                            {
                              title: "来源",
                              value: "本位币",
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
                          items: [
                            {
                              title: "留存汇率",
                              value: "7.1",
                            },
                            {
                              title: "汇率日期",
                              value: "2026-10-22",
                            },
                            {
                              title: "来源",
                              value: "欧洲央行",
                            },
                          ],
                          type: "list",
                        },
                      ],
                    },
                  ],
                },
                {
                  label: "打开原生净值快照",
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
    id: "view-snapshots-back",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "snapshots",
          params: {},
        },
        storage: {},
        state: {
          "snapshot-period": "year",
          "query-period": "year",
          "snapshot-offset": 8,
          "gap-offset": 8,
          "selected-snapshot": "1098",
          "balance-offset": 8,
          "holding-offset": 8,
        },
      },
      event: {
        type: "action",
        id: "snapshot-back",
      },
      expected: {
        effect: {
          type: "query",
          id: "history",
          query: {
            type: "snapshot-history",
            period: "year",
            page: {
              offset: 8,
              limit: 8,
            },
            gaps: {
              offset: 8,
              limit: 8,
            },
          },
        },
        state: {
          "snapshot-period": "year",
          "query-period": "year",
          "snapshot-offset": 8,
          "gap-offset": 8,
          "selected-snapshot": null,
          "balance-offset": 0,
          "holding-offset": 0,
        },
      },
    },
  },
  {
    id: "view-snapshots-native-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-06",
        scope: {
          type: "feature",
          route: "snapshots",
          params: {},
        },
        storage: {},
        state: {
          "snapshot-period": "year",
          "query-period": "year",
          "snapshot-offset": 0,
          "gap-offset": 0,
          "selected-snapshot": null,
          "balance-offset": 0,
          "holding-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "native-detail",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "open-native-snapshots",
          },
        },
      },
    },
  },
]);
