import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-today-summary",
    type: "view",
    case: {
      slot: "today-cards",
      inputs: {
        today: "2026-12-01",
        scope: {
          type: "today",
        },
        storage: {},
        events: [
          {
            extension_id: "supplement-tracker",
            kind_id: "vitd",
            day: "2026-12-01",
            at_ms: 0,
            value: {
              type: "occurrence",
            },
          },
        ],
      },
      expected: {
        views: [
          {
            slot: "today-cards",
            view: {
              type: "card",
              title: "Supplements today",
              children: [
                {
                  type: "progress",
                  label: "Daily check-in",
                  value: 1,
                  max: 2,
                },
              ],
            },
          },
        ],
      },
    },
  },
]);
