import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-record-detail-delete",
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
        type: "action",
        id: "record-delete",
        payload: {
          record: {
            kind: "transaction",
            id: "t-coffee",
            day: "2026-12-05",
          },
          action: "delete",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "record-action",
            record: {
              kind: "transaction",
              id: "t-coffee",
              day: "2026-12-05",
            },
            action: "delete",
          },
        },
      },
    },
  },
]);
