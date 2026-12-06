import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "service-daily-status-pending",
    type: "service",
    case: {
      id: "daily-status",
      version: "1.0.0",
      input: {
        day: "2026-12-05",
        done: false,
      },
      source: {
        total: 9,
        items: [
          {
            done: false,
          },
        ],
      },
      expected: {
        count: 9,
      },
    },
  },
  {
    id: "service-daily-status-empty",
    type: "service",
    case: {
      id: "daily-status",
      version: "1.0.0",
      input: {
        day: "2026-12-05",
        done: true,
      },
      source: {
        total: 0,
        items: [],
      },
      expected: {
        count: 0,
      },
    },
  },
]);
