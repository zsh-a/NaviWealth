import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-records-review",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "tab",
          tab: "records",
        },
        storage: {},
        state: {
          period: 30,
          "range-end": "2026-12-05",
          kind: "all",
          search: "",
          "weights-only": false,
          "query-key": '["2026-11-06","2026-12-05","all","",false]',
          offset: 0,
          "draft-offset": 0,
        },
      },
      event: {
        type: "action",
        id: "record-review-0",
        payload: {
          record: {
            kind: "draft",
            id: "draft-1",
            day: "2026-12-05",
          },
          action: "review",
        },
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "record-action",
            record: {
              kind: "draft",
              id: "draft-1",
              day: "2026-12-05",
            },
            action: "review",
          },
        },
      },
    },
  },
]);
