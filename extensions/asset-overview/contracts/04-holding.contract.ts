import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-holding-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "holding",
          params: {
            id: "fund-1",
          },
        },
        storage: {},
      },
      expected: {
        effect: {
          type: "query",
          id: "holding-detail",
          query: {
            type: "holding-detail",
            id: "fund-1",
            period: "month",
            trades: {
              offset: 0,
              limit: 4,
            },
            prices: {
              offset: 0,
              limit: 8,
            },
          },
        },
        state: {
          "holding-id": "fund-1",
          "holding-period": "month",
          "query-period": "month",
          "trade-offset": 0,
          "price-offset": 0,
        },
      },
    },
  },
  {
    id: "view-holding-detail",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "holding",
          params: {
            id: "fund-1",
          },
        },
        storage: {},
        state: {
          "holding-id": "fund-1",
          "holding-period": "year",
          "query-period": "year",
          "trade-offset": 0,
          "price-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "holding-detail",
        query: "holding-detail",
        value: {
          day: "2026-12-05",
          holding: {
            id: "fund-1",
            name: "基金 A",
            currency: "CNY",
            quantity_scaled: "1500000",
            cost_minor: "9750",
            value_minor: "12345",
            quote_day: "2026-12-05",
            price_scaled: "82300000",
            quote_source: "tencent",
            basis: "quote",
            fx_day: "2026-12-05",
            fx_source: "base",
            unrealized_minor: "2595",
          },
          average_price_scaled: "65000000",
          realized_minor: "1750",
          dividends_minor: "455",
          closed_at: null,
          realized_total_minor: "2205",
          unrealized_tenths: "266",
          binding: {
            market: "cn_a",
            symbol: "510300",
            currency: "CNY",
          },
          quote_observation: {
            observed_at: "2026-12-05T06:30:00Z",
            previous_close: true,
            earlier: true,
          },
          period: "year",
          from: "2025-12-06",
          to: "2026-12-05",
          prices: {
            offset: 0,
            limit: 8,
            total: 100,
            items: [
              {
                day: "2026-12-05",
                price_scaled: "82300000",
                source: "tencent",
              },
              {
                day: "2026-12-02",
                price_scaled: "81850000",
                source: "manual",
              },
              {
                day: "2026-11-29",
                price_scaled: "81525000",
                source: "manual",
              },
              {
                day: "2026-11-26",
                price_scaled: "81200000",
                source: "manual",
              },
              {
                day: "2026-11-23",
                price_scaled: "80875000",
                source: "manual",
              },
              {
                day: "2026-11-20",
                price_scaled: "80550000",
                source: "manual",
              },
              {
                day: "2026-11-17",
                price_scaled: "80225000",
                source: "manual",
              },
              {
                day: "2026-11-14",
                price_scaled: "79900000",
                source: "manual",
              },
            ],
          },
          trend: [
            {
              day: "2026-02-11",
              price_scaled: "50000000",
              source: "manual",
            },
            {
              day: "2026-02-14",
              price_scaled: "50325000",
              source: "manual",
            },
            {
              day: "2026-02-17",
              price_scaled: "50650000",
              source: "manual",
            },
            {
              day: "2026-02-20",
              price_scaled: "50975000",
              source: "manual",
            },
            {
              day: "2026-02-23",
              price_scaled: "51300000",
              source: "manual",
            },
            {
              day: "2026-02-26",
              price_scaled: "51625000",
              source: "manual",
            },
            {
              day: "2026-03-01",
              price_scaled: "51950000",
              source: "manual",
            },
            {
              day: "2026-03-04",
              price_scaled: "52275000",
              source: "manual",
            },
            {
              day: "2026-03-07",
              price_scaled: "52600000",
              source: "manual",
            },
            {
              day: "2026-03-13",
              price_scaled: "53250000",
              source: "manual",
            },
            {
              day: "2026-03-16",
              price_scaled: "53575000",
              source: "manual",
            },
            {
              day: "2026-03-19",
              price_scaled: "53900000",
              source: "manual",
            },
            {
              day: "2026-03-22",
              price_scaled: "54225000",
              source: "manual",
            },
            {
              day: "2026-03-25",
              price_scaled: "54550000",
              source: "manual",
            },
            {
              day: "2026-03-28",
              price_scaled: "54875000",
              source: "manual",
            },
            {
              day: "2026-03-31",
              price_scaled: "55200000",
              source: "manual",
            },
            {
              day: "2026-04-03",
              price_scaled: "55525000",
              source: "manual",
            },
            {
              day: "2026-04-06",
              price_scaled: "55850000",
              source: "manual",
            },
            {
              day: "2026-04-12",
              price_scaled: "56500000",
              source: "manual",
            },
            {
              day: "2026-04-15",
              price_scaled: "56825000",
              source: "manual",
            },
            {
              day: "2026-04-18",
              price_scaled: "57150000",
              source: "manual",
            },
            {
              day: "2026-04-21",
              price_scaled: "57475000",
              source: "manual",
            },
            {
              day: "2026-04-24",
              price_scaled: "57800000",
              source: "manual",
            },
            {
              day: "2026-04-27",
              price_scaled: "58125000",
              source: "manual",
            },
            {
              day: "2026-04-30",
              price_scaled: "58450000",
              source: "manual",
            },
            {
              day: "2026-05-03",
              price_scaled: "58775000",
              source: "manual",
            },
            {
              day: "2026-05-06",
              price_scaled: "59100000",
              source: "manual",
            },
            {
              day: "2026-05-12",
              price_scaled: "59750000",
              source: "manual",
            },
            {
              day: "2026-05-15",
              price_scaled: "60075000",
              source: "manual",
            },
            {
              day: "2026-05-18",
              price_scaled: "60400000",
              source: "manual",
            },
            {
              day: "2026-05-21",
              price_scaled: "60725000",
              source: "manual",
            },
            {
              day: "2026-05-24",
              price_scaled: "61050000",
              source: "manual",
            },
            {
              day: "2026-05-27",
              price_scaled: "61375000",
              source: "manual",
            },
            {
              day: "2026-05-30",
              price_scaled: "61700000",
              source: "manual",
            },
            {
              day: "2026-06-02",
              price_scaled: "62025000",
              source: "manual",
            },
            {
              day: "2026-06-05",
              price_scaled: "62350000",
              source: "manual",
            },
            {
              day: "2026-06-11",
              price_scaled: "63000000",
              source: "manual",
            },
            {
              day: "2026-06-14",
              price_scaled: "63325000",
              source: "manual",
            },
            {
              day: "2026-06-17",
              price_scaled: "63650000",
              source: "manual",
            },
            {
              day: "2026-06-20",
              price_scaled: "63975000",
              source: "manual",
            },
            {
              day: "2026-06-23",
              price_scaled: "64300000",
              source: "manual",
            },
            {
              day: "2026-06-26",
              price_scaled: "64625000",
              source: "manual",
            },
            {
              day: "2026-06-29",
              price_scaled: "64950000",
              source: "manual",
            },
            {
              day: "2026-07-02",
              price_scaled: "65275000",
              source: "manual",
            },
            {
              day: "2026-07-05",
              price_scaled: "65600000",
              source: "manual",
            },
            {
              day: "2026-07-11",
              price_scaled: "66250000",
              source: "manual",
            },
            {
              day: "2026-07-14",
              price_scaled: "66575000",
              source: "manual",
            },
            {
              day: "2026-07-17",
              price_scaled: "66900000",
              source: "manual",
            },
            {
              day: "2026-07-20",
              price_scaled: "67225000",
              source: "manual",
            },
            {
              day: "2026-07-23",
              price_scaled: "67550000",
              source: "manual",
            },
            {
              day: "2026-07-26",
              price_scaled: "67875000",
              source: "manual",
            },
            {
              day: "2026-07-29",
              price_scaled: "68200000",
              source: "manual",
            },
            {
              day: "2026-08-01",
              price_scaled: "68525000",
              source: "manual",
            },
            {
              day: "2026-08-04",
              price_scaled: "68850000",
              source: "manual",
            },
            {
              day: "2026-08-10",
              price_scaled: "69500000",
              source: "manual",
            },
            {
              day: "2026-08-13",
              price_scaled: "69825000",
              source: "manual",
            },
            {
              day: "2026-08-16",
              price_scaled: "70150000",
              source: "manual",
            },
            {
              day: "2026-08-19",
              price_scaled: "70475000",
              source: "manual",
            },
            {
              day: "2026-08-22",
              price_scaled: "70800000",
              source: "manual",
            },
            {
              day: "2026-08-25",
              price_scaled: "71125000",
              source: "manual",
            },
            {
              day: "2026-08-28",
              price_scaled: "71450000",
              source: "manual",
            },
            {
              day: "2026-08-31",
              price_scaled: "71775000",
              source: "manual",
            },
            {
              day: "2026-09-03",
              price_scaled: "72100000",
              source: "manual",
            },
            {
              day: "2026-09-09",
              price_scaled: "72750000",
              source: "manual",
            },
            {
              day: "2026-09-12",
              price_scaled: "73075000",
              source: "manual",
            },
            {
              day: "2026-09-15",
              price_scaled: "73400000",
              source: "manual",
            },
            {
              day: "2026-09-18",
              price_scaled: "73725000",
              source: "manual",
            },
            {
              day: "2026-09-21",
              price_scaled: "74050000",
              source: "manual",
            },
            {
              day: "2026-09-24",
              price_scaled: "74375000",
              source: "manual",
            },
            {
              day: "2026-09-27",
              price_scaled: "74700000",
              source: "manual",
            },
            {
              day: "2026-09-30",
              price_scaled: "75025000",
              source: "manual",
            },
            {
              day: "2026-10-03",
              price_scaled: "75350000",
              source: "manual",
            },
            {
              day: "2026-10-09",
              price_scaled: "76000000",
              source: "manual",
            },
            {
              day: "2026-10-12",
              price_scaled: "76325000",
              source: "manual",
            },
            {
              day: "2026-10-15",
              price_scaled: "76650000",
              source: "manual",
            },
            {
              day: "2026-10-18",
              price_scaled: "76975000",
              source: "manual",
            },
            {
              day: "2026-10-21",
              price_scaled: "77300000",
              source: "manual",
            },
            {
              day: "2026-10-24",
              price_scaled: "77625000",
              source: "manual",
            },
            {
              day: "2026-10-27",
              price_scaled: "77950000",
              source: "manual",
            },
            {
              day: "2026-10-30",
              price_scaled: "78275000",
              source: "manual",
            },
            {
              day: "2026-11-02",
              price_scaled: "78600000",
              source: "manual",
            },
            {
              day: "2026-11-08",
              price_scaled: "79250000",
              source: "manual",
            },
            {
              day: "2026-11-11",
              price_scaled: "79575000",
              source: "manual",
            },
            {
              day: "2026-11-14",
              price_scaled: "79900000",
              source: "manual",
            },
            {
              day: "2026-11-17",
              price_scaled: "80225000",
              source: "manual",
            },
            {
              day: "2026-11-20",
              price_scaled: "80550000",
              source: "manual",
            },
            {
              day: "2026-11-23",
              price_scaled: "80875000",
              source: "manual",
            },
            {
              day: "2026-11-26",
              price_scaled: "81200000",
              source: "manual",
            },
            {
              day: "2026-11-29",
              price_scaled: "81525000",
              source: "manual",
            },
            {
              day: "2026-12-05",
              price_scaled: "82300000",
              source: "tencent",
            },
          ],
          trades: {
            offset: 0,
            limit: 4,
            total: 5,
            items: [
              {
                id: "dividend-final",
                day: "2026-12-01",
                time: "14:30:00",
                kind: "dividend",
                quantity_scaled: "0",
                price_scaled: "0",
                amount_minor: "400",
                fee_minor: "0",
                cash_account: "资产:银行",
              },
              {
                id: "sell",
                day: "2026-11-30",
                time: "10:00:00",
                kind: "sell",
                quantity_scaled: "500000",
                price_scaled: "100000000",
                amount_minor: "0",
                fee_minor: "0",
                cash_account: "资产:银行",
              },
              {
                id: "dividend-first",
                day: "2026-11-15",
                time: "09:00:00",
                kind: "dividend",
                quantity_scaled: "0",
                price_scaled: "0",
                amount_minor: "55",
                fee_minor: "0",
                cash_account: "资产:银行",
              },
              {
                id: "buy",
                day: "2026-11-01",
                time: "08:00:00",
                kind: "buy",
                quantity_scaled: "1000000",
                price_scaled: "70000000",
                amount_minor: "0",
                fee_minor: "0",
                cash_account: "资产:银行",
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
                  title: "基金 A",
                  type: "section",
                  children: [
                    {
                      text: "CNY · 510300",
                      type: "text",
                    },
                    {
                      type: "figure",
                      label: "市值",
                      value: "CNY 123.45",
                      scale: "display",
                    },
                    {
                      items: [
                        {
                          title: "未实现盈亏",
                          value: "CNY +25.95 · +26.6%",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "记录交易",
                      action: "holding-record",
                      type: "action-button",
                      variant: "primary",
                    },
                    {
                      label: "更新价格",
                      action: "holding-update-price",
                      type: "action-button",
                      variant: "tonal",
                    },
                    {
                      label: "编辑持仓",
                      action: "holding-edit-holding",
                      type: "action-button",
                      variant: "ghost",
                    },
                  ],
                },
                {
                  title: "持仓信息",
                  type: "section",
                  children: [
                    {
                      items: [
                        {
                          title: "数量",
                          value: "1.5",
                        },
                        {
                          title: "平均成本",
                          value: "CNY 65",
                        },
                        {
                          title: "持仓成本",
                          value: "CNY 97.50",
                        },
                        {
                          title: "已实现盈亏",
                          value: "CNY +17.50",
                        },
                        {
                          title: "分红",
                          value: "CNY 4.55",
                        },
                        {
                          title: "累计实现收益",
                          value: "CNY +22.05",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  title: "报价与标的",
                  type: "section",
                  children: [
                    {
                      items: [
                        {
                          title: "市场",
                          value: "A 股",
                        },
                        {
                          title: "标的代码",
                          value: "510300",
                        },
                        {
                          title: "报价币种",
                          value: "CNY",
                        },
                      ],
                      type: "list",
                    },
                    {
                      label: "修改关联标的",
                      action: "holding-bind-listing",
                      type: "action-row",
                    },
                    {
                      value: "CNY 82.3",
                      caption: "最近单位价格",
                      type: "metric",
                    },
                    {
                      text: "腾讯行情 · 前收盘价 · 2026-12-05 · 较早报价",
                      type: "text",
                    },
                    {
                      text: "采样时间 2026-12-05T06:30:00Z",
                      type: "text",
                    },
                    {
                      label: "价格历史",
                      action: "holding-price-history",
                      type: "action-row",
                    },
                  ],
                },
                {
                  title: "单位价格走势",
                  type: "section",
                  children: [
                    {
                      control: {
                        key: "holding-period",
                        label: "价格期间",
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
                      label: "刷新本期价格",
                      action: "holding-refresh-prices",
                      type: "action-row",
                    },
                    {
                      label: "单位价格",
                      unit: "CNY",
                      points: [
                        {
                          day: "2026-02-11",
                          value: 50,
                        },
                        {
                          day: "2026-02-14",
                          value: 50.325,
                        },
                        {
                          day: "2026-02-17",
                          value: 50.65,
                        },
                        {
                          day: "2026-02-20",
                          value: 50.975,
                        },
                        {
                          day: "2026-02-23",
                          value: 51.3,
                        },
                        {
                          day: "2026-02-26",
                          value: 51.625,
                        },
                        {
                          day: "2026-03-01",
                          value: 51.95,
                        },
                        {
                          day: "2026-03-04",
                          value: 52.275,
                        },
                        {
                          day: "2026-03-07",
                          value: 52.6,
                        },
                        {
                          day: "2026-03-13",
                          value: 53.25,
                        },
                        {
                          day: "2026-03-16",
                          value: 53.575,
                        },
                        {
                          day: "2026-03-19",
                          value: 53.9,
                        },
                        {
                          day: "2026-03-22",
                          value: 54.225,
                        },
                        {
                          day: "2026-03-25",
                          value: 54.55,
                        },
                        {
                          day: "2026-03-28",
                          value: 54.875,
                        },
                        {
                          day: "2026-03-31",
                          value: 55.2,
                        },
                        {
                          day: "2026-04-03",
                          value: 55.525,
                        },
                        {
                          day: "2026-04-06",
                          value: 55.85,
                        },
                        {
                          day: "2026-04-12",
                          value: 56.5,
                        },
                        {
                          day: "2026-04-15",
                          value: 56.825,
                        },
                        {
                          day: "2026-04-18",
                          value: 57.15,
                        },
                        {
                          day: "2026-04-21",
                          value: 57.475,
                        },
                        {
                          day: "2026-04-24",
                          value: 57.8,
                        },
                        {
                          day: "2026-04-27",
                          value: 58.125,
                        },
                        {
                          day: "2026-04-30",
                          value: 58.45,
                        },
                        {
                          day: "2026-05-03",
                          value: 58.775,
                        },
                        {
                          day: "2026-05-06",
                          value: 59.1,
                        },
                        {
                          day: "2026-05-12",
                          value: 59.75,
                        },
                        {
                          day: "2026-05-15",
                          value: 60.075,
                        },
                        {
                          day: "2026-05-18",
                          value: 60.4,
                        },
                        {
                          day: "2026-05-21",
                          value: 60.725,
                        },
                        {
                          day: "2026-05-24",
                          value: 61.05,
                        },
                        {
                          day: "2026-05-27",
                          value: 61.375,
                        },
                        {
                          day: "2026-05-30",
                          value: 61.7,
                        },
                        {
                          day: "2026-06-02",
                          value: 62.025,
                        },
                        {
                          day: "2026-06-05",
                          value: 62.35,
                        },
                        {
                          day: "2026-06-11",
                          value: 63,
                        },
                        {
                          day: "2026-06-14",
                          value: 63.325,
                        },
                        {
                          day: "2026-06-17",
                          value: 63.65,
                        },
                        {
                          day: "2026-06-20",
                          value: 63.975,
                        },
                        {
                          day: "2026-06-23",
                          value: 64.3,
                        },
                        {
                          day: "2026-06-26",
                          value: 64.625,
                        },
                        {
                          day: "2026-06-29",
                          value: 64.95,
                        },
                        {
                          day: "2026-07-02",
                          value: 65.275,
                        },
                        {
                          day: "2026-07-05",
                          value: 65.6,
                        },
                        {
                          day: "2026-07-11",
                          value: 66.25,
                        },
                        {
                          day: "2026-07-14",
                          value: 66.575,
                        },
                        {
                          day: "2026-07-17",
                          value: 66.9,
                        },
                        {
                          day: "2026-07-20",
                          value: 67.225,
                        },
                        {
                          day: "2026-07-23",
                          value: 67.55,
                        },
                        {
                          day: "2026-07-26",
                          value: 67.875,
                        },
                        {
                          day: "2026-07-29",
                          value: 68.2,
                        },
                        {
                          day: "2026-08-01",
                          value: 68.525,
                        },
                        {
                          day: "2026-08-04",
                          value: 68.85,
                        },
                        {
                          day: "2026-08-10",
                          value: 69.5,
                        },
                        {
                          day: "2026-08-13",
                          value: 69.825,
                        },
                        {
                          day: "2026-08-16",
                          value: 70.15,
                        },
                        {
                          day: "2026-08-19",
                          value: 70.475,
                        },
                        {
                          day: "2026-08-22",
                          value: 70.8,
                        },
                        {
                          day: "2026-08-25",
                          value: 71.125,
                        },
                        {
                          day: "2026-08-28",
                          value: 71.45,
                        },
                        {
                          day: "2026-08-31",
                          value: 71.775,
                        },
                        {
                          day: "2026-09-03",
                          value: 72.1,
                        },
                        {
                          day: "2026-09-09",
                          value: 72.75,
                        },
                        {
                          day: "2026-09-12",
                          value: 73.075,
                        },
                        {
                          day: "2026-09-15",
                          value: 73.4,
                        },
                        {
                          day: "2026-09-18",
                          value: 73.725,
                        },
                        {
                          day: "2026-09-21",
                          value: 74.05,
                        },
                        {
                          day: "2026-09-24",
                          value: 74.375,
                        },
                        {
                          day: "2026-09-27",
                          value: 74.7,
                        },
                        {
                          day: "2026-09-30",
                          value: 75.025,
                        },
                        {
                          day: "2026-10-03",
                          value: 75.35,
                        },
                        {
                          day: "2026-10-09",
                          value: 76,
                        },
                        {
                          day: "2026-10-12",
                          value: 76.325,
                        },
                        {
                          day: "2026-10-15",
                          value: 76.65,
                        },
                        {
                          day: "2026-10-18",
                          value: 76.975,
                        },
                        {
                          day: "2026-10-21",
                          value: 77.3,
                        },
                        {
                          day: "2026-10-24",
                          value: 77.625,
                        },
                        {
                          day: "2026-10-27",
                          value: 77.95,
                        },
                        {
                          day: "2026-10-30",
                          value: 78.275,
                        },
                        {
                          day: "2026-11-02",
                          value: 78.6,
                        },
                        {
                          day: "2026-11-08",
                          value: 79.25,
                        },
                        {
                          day: "2026-11-11",
                          value: 79.575,
                        },
                        {
                          day: "2026-11-14",
                          value: 79.9,
                        },
                        {
                          day: "2026-11-17",
                          value: 80.225,
                        },
                        {
                          day: "2026-11-20",
                          value: 80.55,
                        },
                        {
                          day: "2026-11-23",
                          value: 80.875,
                        },
                        {
                          day: "2026-11-26",
                          value: 81.2,
                        },
                        {
                          day: "2026-11-29",
                          value: 81.525,
                        },
                        {
                          day: "2026-12-05",
                          value: 82.3,
                        },
                      ],
                      inspect: true,
                      connect_observed: true,
                      sparse: true,
                      type: "sparkline",
                    },
                    {
                      text: "本期共 100 个实际报价，图中抽样 90 点并保留首末日期；下方记录完整分页。",
                      type: "text",
                    },
                    {
                      text: "沿真实报价日期绘制，不为缺失日期补价。",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "本期价格记录",
                  type: "section",
                  children: [
                    {
                      items: [
                        {
                          title: "2026-12-05",
                          sub: "腾讯行情",
                          value: "CNY 82.3",
                        },
                        {
                          title: "2026-12-02",
                          sub: "手动录入",
                          value: "CNY 81.85",
                        },
                        {
                          title: "2026-11-29",
                          sub: "手动录入",
                          value: "CNY 81.525",
                        },
                        {
                          title: "2026-11-26",
                          sub: "手动录入",
                          value: "CNY 81.2",
                        },
                        {
                          title: "2026-11-23",
                          sub: "手动录入",
                          value: "CNY 80.875",
                        },
                        {
                          title: "2026-11-20",
                          sub: "手动录入",
                          value: "CNY 80.55",
                        },
                        {
                          title: "2026-11-17",
                          sub: "手动录入",
                          value: "CNY 80.225",
                        },
                        {
                          title: "2026-11-14",
                          sub: "手动录入",
                          value: "CNY 79.9",
                        },
                      ],
                      type: "list",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–8 / 共 100 个报价",
                          type: "text",
                        },
                        {
                          label: "下一页报价",
                          action: "holding-prices-next",
                          payload: {
                            offset: 8,
                          },
                          type: "action-button",
                          variant: "ghost",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "holding-contributions",
                },
                {
                  title: "交易记录",
                  type: "section",
                  children: [
                    {
                      text: "全部历史交易，不受价格期间影响。",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "分红 · 2026-12-01 14:30:00",
                          action: "holding-trade-0",
                          payload: {
                            id: "dividend-final",
                            day: "2026-12-01",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "分红金额",
                              value: "CNY 4.00",
                            },
                            {
                              title: "费用",
                              value: "CNY 0.00",
                            },
                            {
                              title: "资金账户",
                              value: "资产:银行",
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
                          label: "卖出 · 2026-11-30 10:00:00",
                          action: "holding-trade-1",
                          payload: {
                            id: "sell",
                            day: "2026-11-30",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "0.5",
                            },
                            {
                              title: "成交单位价格",
                              value: "CNY 100",
                            },
                            {
                              title: "费用",
                              value: "CNY 0.00",
                            },
                            {
                              title: "资金账户",
                              value: "资产:银行",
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
                          label: "分红 · 2026-11-15 09:00:00",
                          action: "holding-trade-2",
                          payload: {
                            id: "dividend-first",
                            day: "2026-11-15",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "分红金额",
                              value: "CNY 0.55",
                            },
                            {
                              title: "费用",
                              value: "CNY 0.00",
                            },
                            {
                              title: "资金账户",
                              value: "资产:银行",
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
                          label: "买入 · 2026-11-01 08:00:00",
                          action: "holding-trade-3",
                          payload: {
                            id: "buy",
                            day: "2026-11-01",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "1",
                            },
                            {
                              title: "成交单位价格",
                              value: "CNY 70",
                            },
                            {
                              title: "费用",
                              value: "CNY 0.00",
                            },
                            {
                              title: "资金账户",
                              value: "资产:银行",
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
                          text: "第 1–4 / 共 5 笔交易",
                          type: "text",
                        },
                        {
                          label: "下一页交易",
                          action: "holding-trades-next",
                          payload: {
                            offset: 4,
                          },
                          type: "action-button",
                          variant: "ghost",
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
  {
    id: "view-holding-closed",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "holding",
          params: {
            id: "closed-fund",
          },
        },
        storage: {},
        state: {
          "holding-id": "closed-fund",
          "holding-period": "month",
          "query-period": "month",
          "trade-offset": 0,
          "price-offset": 0,
        },
      },
      event: {
        type: "query-result",
        id: "holding-detail",
        query: "holding-detail",
        value: {
          day: "2026-12-05",
          holding: {
            id: "closed-fund",
            name: "已清仓基金",
            currency: "CNY",
            quantity_scaled: "0",
            cost_minor: "0",
            value_minor: "0",
            quote_day: "2026-12-04",
            price_scaled: "62500000",
            quote_source: "manual",
            basis: "cost",
            fx_day: "2026-12-05",
            fx_source: "base",
            unrealized_minor: null,
          },
          average_price_scaled: null,
          realized_minor: "2500",
          dividends_minor: "455",
          closed_at: "2026-12-04T15:00:00",
          realized_total_minor: "2955",
          unrealized_tenths: null,
          binding: null,
          quote_observation: {
            observed_at: null,
            previous_close: false,
            earlier: false,
          },
          period: "month",
          from: "2026-11-06",
          to: "2026-12-05",
          prices: {
            offset: 0,
            limit: 8,
            total: 1,
            items: [
              {
                day: "2026-12-04",
                price_scaled: "62500000",
                source: "manual",
              },
            ],
          },
          trend: [
            {
              day: "2026-12-04",
              price_scaled: "62500000",
              source: "manual",
            },
          ],
          trades: {
            offset: 0,
            limit: 4,
            total: 3,
            items: [
              {
                id: "close-sell",
                day: "2026-12-04",
                time: "15:00:00",
                kind: "sell",
                quantity_scaled: "2000000",
                price_scaled: "62500000",
                amount_minor: "0",
                fee_minor: "0",
                cash_account: "资产:银行",
              },
              {
                id: "close-dividend",
                day: "2026-12-02",
                time: "10:00:00",
                kind: "dividend",
                quantity_scaled: "0",
                price_scaled: "0",
                amount_minor: "455",
                fee_minor: "0",
                cash_account: "资产:银行",
              },
              {
                id: "close-opening",
                day: "2026-11-01",
                time: "08:00:00",
                kind: "opening",
                quantity_scaled: "2000000",
                price_scaled: "50000000",
                amount_minor: "0",
                fee_minor: "0",
                cash_account: null,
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
                  title: "已清仓基金",
                  type: "section",
                  children: [
                    {
                      text: "CNY · 已清仓",
                      type: "text",
                    },
                    {
                      text: "清仓时间 2026-12-04 15:00:00",
                      type: "text",
                    },
                    {
                      type: "figure",
                      label: "累计实现收益",
                      value: "CNY +29.55",
                      scale: "display",
                    },
                    {
                      label: "记录交易",
                      action: "holding-record",
                      type: "action-button",
                      variant: "primary",
                    },
                    {
                      label: "编辑持仓",
                      action: "holding-edit-holding",
                      type: "action-button",
                      variant: "ghost",
                    },
                  ],
                },
                {
                  title: "持仓信息",
                  type: "section",
                  children: [
                    {
                      items: [
                        {
                          title: "数量",
                          value: "0",
                        },
                        {
                          title: "平均成本",
                          value: "—",
                        },
                        {
                          title: "持仓成本",
                          value: "CNY 0.00",
                        },
                        {
                          title: "已实现盈亏",
                          value: "CNY +25.00",
                        },
                        {
                          title: "分红",
                          value: "CNY 4.55",
                        },
                        {
                          title: "累计实现收益",
                          value: "CNY +29.55",
                        },
                      ],
                      type: "list",
                    },
                  ],
                },
                {
                  title: "报价与标的",
                  type: "section",
                  children: [
                    {
                      text: "尚未关联市场标的。",
                      type: "text",
                    },
                    {
                      label: "关联市场标的",
                      action: "holding-bind-listing",
                      type: "action-row",
                    },
                    {
                      value: "CNY 62.5",
                      caption: "最近单位价格",
                      type: "metric",
                    },
                    {
                      text: "手动录入 · 2026-12-04",
                      type: "text",
                    },
                    {
                      label: "价格历史",
                      action: "holding-price-history",
                      type: "action-row",
                    },
                  ],
                },
                {
                  title: "单位价格走势",
                  type: "section",
                  children: [
                    {
                      control: {
                        key: "holding-period",
                        label: "价格期间",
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
                      value: "CNY 62.5",
                      caption: "2026-12-04",
                      type: "metric",
                    },
                    {
                      text: "手动录入",
                      type: "text",
                    },
                  ],
                },
                {
                  title: "本期价格记录",
                  type: "section",
                  children: [
                    {
                      items: [
                        {
                          title: "2026-12-04",
                          sub: "手动录入",
                          value: "CNY 62.5",
                        },
                      ],
                      type: "list",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          text: "第 1–1 / 共 1 个报价",
                          type: "text",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "holding-contributions",
                },
                {
                  title: "交易记录",
                  type: "section",
                  children: [
                    {
                      text: "全部历史交易，不受价格期间影响。",
                      type: "text",
                    },
                    {
                      type: "stack",
                      children: [
                        {
                          label: "卖出 · 2026-12-04 15:00:00",
                          action: "holding-trade-0",
                          payload: {
                            id: "close-sell",
                            day: "2026-12-04",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "2",
                            },
                            {
                              title: "成交单位价格",
                              value: "CNY 62.5",
                            },
                            {
                              title: "费用",
                              value: "CNY 0.00",
                            },
                            {
                              title: "资金账户",
                              value: "资产:银行",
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
                          label: "分红 · 2026-12-02 10:00:00",
                          action: "holding-trade-1",
                          payload: {
                            id: "close-dividend",
                            day: "2026-12-02",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "分红金额",
                              value: "CNY 4.55",
                            },
                            {
                              title: "费用",
                              value: "CNY 0.00",
                            },
                            {
                              title: "资金账户",
                              value: "资产:银行",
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
                          label: "期初持仓 · 2026-11-01 08:00:00",
                          action: "holding-trade-2",
                          payload: {
                            id: "close-opening",
                            day: "2026-11-01",
                          },
                          type: "action-row",
                        },
                        {
                          items: [
                            {
                              title: "数量",
                              value: "2",
                            },
                            {
                              title: "成交单位价格",
                              value: "CNY 50",
                            },
                            {
                              title: "费用",
                              value: "CNY 0.00",
                            },
                            {
                              title: "资金账户",
                              value: "未关联",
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
                          text: "第 1–3 / 共 3 笔交易",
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
  {
    id: "view-holding-refresh-prices",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "feature",
          route: "holding",
          params: {
            id: "fund-1",
          },
        },
        storage: {},
        state: {
          "holding-id": "fund-1",
          "holding-period": "year",
          "query-period": "year",
          "trade-offset": 0,
          "price-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "holding-refresh-prices",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "holding-action",
            id: "fund-1",
            target: {
              type: "refresh-prices",
              period: "year",
            },
          },
        },
      },
    },
  },
]);
