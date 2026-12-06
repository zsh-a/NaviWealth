export const TABLE = "activity";
export const PAGE_SIZE = 8;
export type ActivityKind = "record-confirmed" | "import-committed";
export type Category = "all" | ActivityKind;
export type Activity = {
  id: string;
  day: string;
  kind: ActivityKind;
  count: number;
  kinds: NaviExtension.ConfirmedRecordKind[];
};

const KIND_LABELS: Record<NaviExtension.ConfirmedRecordKind, string> = {
  transaction: "交易",
  meal: "饮食",
  weight: "体重",
  event: "事件",
  trade: "持仓交易",
  balance: "余额核对",
  price: "价格",
  note: "笔记",
  account: "账户",
  budget: "预算",
};

export function categoryLabel(kind: ActivityKind): string {
  return kind === "record-confirmed" ? "记录确认" : "账单导入";
}

export function confirmedLabels(kinds: NaviExtension.ConfirmedRecordKind[]): string {
  return kinds.map((kind) => KIND_LABELS[kind]).join("、");
}

function confirmedKind(value: string): value is NaviExtension.ConfirmedRecordKind {
  return Object.hasOwn(KIND_LABELS, value);
}

/** The host validates primitive field types. Keep the journal-specific event
 * categories and identity semantics checked at this table's read boundary. */
export function activityFrom(row: NaviExtension.PrivateRow): Activity {
  const { day, kind, count, kinds } = row.values;
  if (
    !/^[0-9a-f]{32}$/.test(row.id) ||
    typeof day !== "string" ||
    (kind !== "record-confirmed" && kind !== "import-committed") ||
    typeof count !== "number" ||
    !Number.isSafeInteger(count) ||
    count < 1
  ) {
    throw new Error("Invalid saved activity");
  }
  if (kind === "import-committed") {
    if (kinds !== null && kinds !== undefined) {
      throw new Error("Invalid import metadata");
    }
    return { id: row.id, day, kind, count, kinds: [] };
  }
  if (typeof kinds !== "string") {
    throw new Error("Invalid record metadata");
  }
  const parts = kinds.split(",");
  if (!parts.length || !parts.every(confirmedKind)) {
    throw new Error("Invalid record kinds");
  }
  return { id: row.id, day, kind, count, kinds: parts };
}

/** A metadata-only handler never gets an API, reads a table, or writes one.
 * The event receipt's unique ID also makes a repeated insert fail safely. */
export function proposal(
  event: NaviExtension.ForegroundEvent,
): NaviExtension.ForegroundEventOutput {
  const payload = event.payload;
  if (payload.type !== "record-confirmed" && payload.type !== "import-committed") {
    return { suggestions: [] };
  }
  const confirmed = payload.type === "record-confirmed";
  const kinds = confirmed ? payload.kinds : [];
  return {
    suggestions: [
      {
        key: `save-${event.id}`,
        title: confirmed ? "保存本次记录活动" : "保存本次导入活动",
        subtitle: confirmed
          ? `${payload.count} 条已确认记录 · ${confirmedLabels(kinds)}`
          : `${payload.count} 条已导入记录`,
        operations: [
          {
            type: "insert",
            table: TABLE,
            row: {
              id: event.id,
              values: {
                day: event.day,
                kind: payload.type,
                count: payload.count,
                kinds: confirmed ? kinds.join(",") : null,
              },
            },
          },
        ],
      },
    ],
  };
}
