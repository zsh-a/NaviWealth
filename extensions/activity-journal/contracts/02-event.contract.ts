import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "event-record-confirmed",
    type: "event",
    case: {
      event: {
        id: "00000000000000000000000000000001",
        day: "2026-12-05",
        payload: {
          type: "record-confirmed",
          kinds: ["transaction", "weight"],
          count: 3,
        },
      },
      expected: {
        suggestions: [
          {
            key: "save-00000000000000000000000000000001",
            title: "保存本次记录活动",
            subtitle: "3 条已确认记录 · 交易、体重",
            operations: [
              {
                type: "insert",
                table: "activity",
                row: {
                  id: "00000000000000000000000000000001",
                  values: {
                    day: "2026-12-05",
                    kind: "record-confirmed",
                    count: 3,
                    kinds: "transaction,weight",
                  },
                },
              },
            ],
          },
        ],
      },
    },
  },
  {
    id: "event-import-committed",
    type: "event",
    case: {
      event: {
        id: "00000000000000000000000000000002",
        day: "2026-12-04",
        payload: {
          type: "import-committed",
          count: 12,
        },
      },
      expected: {
        suggestions: [
          {
            key: "save-00000000000000000000000000000002",
            title: "保存本次导入活动",
            subtitle: "12 条已导入记录",
            operations: [
              {
                type: "insert",
                table: "activity",
                row: {
                  id: "00000000000000000000000000000002",
                  values: {
                    day: "2026-12-04",
                    kind: "import-committed",
                    count: 12,
                    kinds: null,
                  },
                },
              },
            ],
          },
        ],
      },
    },
  },
]);
