import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "hook-subscription-detected",
    type: "hook",
    case: {
      input: {
        today: "2026-12-05",
        receipt_id: "11111111111111111111111111111111",
        rows: [
          {
            day: "2026-12-05",
            payee: "Apple Music",
            minor: -1100,
            account: "资产:New wallet",
            id: "alipay:new",
          },
        ],
        transactions: [
          {
            day: "2026-10-05",
            payee: "Apple Music",
            minor: -1100,
            account: "资产:Old wallet",
            id: "old-0",
          },
          {
            day: "2026-11-05",
            payee: "Apple Music",
            minor: -1100,
            account: "资产:Old wallet",
            id: "old-1",
          },
        ],
        storage: {},
      },
      expected: {
        suggestions: [
          {
            key: "account-change-5ee646231cb1b509",
            title: "Apple Music 换了扣款账户？",
            subtitle: "账单使用「New wallet」，之前连续扣款在「Old wallet」",
            patch: [
              {
                key: "subscription-2ea5a33a7d654576",
                expected: null,
                value:
                  '{"name":"Apple Music","minor":1100,"from":"资产:Old wallet","to":"资产:New wallet","oldLast":"2026-11-05","newDay":"2026-12-05","newId":"alipay:new"}',
              },
            ],
          },
        ],
      },
    },
  },
  {
    id: "hook-subscription-ignored",
    type: "hook",
    case: {
      input: {
        today: "2026-12-05",
        receipt_id: "22222222222222222222222222222222",
        rows: [
          {
            day: "2026-12-05",
            payee: "Apple Music",
            minor: -1100,
            account: "资产:New wallet",
            id: "alipay:new",
          },
        ],
        transactions: [
          {
            day: "2026-10-05",
            payee: "Apple Music",
            minor: -1100,
            account: "资产:Old wallet",
            id: "old-0",
          },
        ],
        storage: {},
      },
      expected: {
        suggestions: [],
      },
    },
  },
]);
