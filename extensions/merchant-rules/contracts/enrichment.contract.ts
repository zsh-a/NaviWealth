import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "enrichment-merchant-category",
    type: "enrichment",
    case: {
      input: {
        row: {
          line: 2,
          date: "2026-12-05",
          kind: "expense",
          amount_minor: "-1250",
          currency: "CNY",
          payee: "FRESH MARKET #1234",
        },
      },
      expected: {
        suggestions: [
          {
            payee: "Fresh Market",
            category_hint: "groceries",
            reason: "Recognized merchant",
          },
        ],
      },
    },
  },
]);
