import { formatNativeAmount } from "../../sdk/format";

export type ConfirmedKind = Exclude<NaviExtension.RecordType, "draft">;
export type KindFilter = "all" | "body" | ConfirmedKind;
export type Period = 7 | 30 | 90 | 365;
export type Filters = {
  period: Period;
  earliest: string;
  today: string;
  from: string;
  to: string;
  kind: KindFilter;
  search: string;
  offset: number;
  weightsOnly: boolean;
  focus: boolean;
  filtersOpen: boolean;
};

/** Mirrors the package declaration; the host gates every query independently. */
export const RECORD_KINDS: readonly NaviExtension.RecordType[] = [
  "transaction",
  "meal",
  "weight",
  "garmin",
  "event",
  "draft",
];
export const CONFIRMED_KINDS: readonly ConfirmedKind[] = [
  "transaction",
  "meal",
  "weight",
  "garmin",
  "event",
];
export const RECORD_WINDOW_DAYS = 3660;
export const PAGE_SIZE = 8;

export const KIND_LABELS: Record<NaviExtension.RecordType, string> = {
  transaction: "交易",
  meal: "饮食",
  weight: "体重",
  garmin: "Garmin",
  event: "事件",
  draft: "待审核草稿",
};
export const ACTION_LABELS: Record<NaviExtension.RecordAction, string> = {
  open: "打开原生记录",
  edit: "编辑记录",
  delete: "删除记录",
  review: "继续审核草稿",
};

export function recordKind(value: unknown): NaviExtension.RecordType | null {
  return RECORD_KINDS.find((kind) => kind === value) ?? null;
}

export function recordRef(value: unknown): NaviExtension.RecordRef | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return null;
  }
  if (!("kind" in value) || !("id" in value) || !("day" in value)) {
    return null;
  }
  const kind = recordKind(value.kind);
  return kind && typeof value.id === "string" && typeof value.day === "string"
    ? { kind, id: value.id, day: value.day }
    : null;
}

export function shortened(value: string, limit: number): string {
  const chars = Array.from(value);
  return chars.length > limit ? `${chars.slice(0, limit - 1).join("")}…` : value;
}

export function recordTitle(row: NaviExtension.RecordRow): string {
  return row.title.trim() ? row.title : `${KIND_LABELS[row.record.kind]}记录`;
}

export function recordWhen(row: NaviExtension.RecordRow): string {
  return `${row.record.day} · ${row.time ?? "时间未记录"}`;
}

export function draftStatus(status: NaviExtension.DraftRecordStatus): string {
  switch (status) {
    case "ready":
      return "待确认";
    case "editing":
      return "编辑中";
    case "analyzing":
      return "解析中";
    case "failed":
      return "解析失败";
  }
}

export function mealSlot(
  slot: Extract<NaviExtension.RecordSummary, { type: "meal" }>["slot"],
): string {
  switch (slot) {
    case "breakfast":
      return "早餐";
    case "lunch":
      return "午餐";
    case "dinner":
      return "晚餐";
    case "snack":
      return "加餐";
  }
}

export function eventValue(
  summary: Extract<NaviExtension.RecordSummary, { type: "event" }>,
): string {
  const { value, kind } = summary;
  switch (value.type) {
    case "occurrence":
      return "已记录";
    case "quantity":
      return `${value.value}${kind.value.type === "quantity" ? ` ${kind.value.unit}` : ""}`;
    case "scale":
      return `${value.value}/5`;
    case "duration":
      return `${value.value} 分钟`;
  }
}

export function originLabel(origin: NaviExtension.RecordOrigin): string {
  const kinds: Record<NaviExtension.RecordOrigin["kind"], string> = {
    manual: "手动",
    recognition: "识别",
    extension: "扩展",
    statement: "账单导入",
    investment: "投资",
    "balance-check": "余额核对",
    unknown: "未知",
  };
  return kinds[origin.kind];
}

export function postingItem(posting: NaviExtension.RecordPosting): {
  title: string;
  value: string;
} {
  return {
    title: shortened(posting.account, 160),
    value: formatNativeAmount(posting.minor, posting.currency),
  };
}

export function summaryLabel(summary: NaviExtension.RecordSummary): string {
  switch (summary.type) {
    case "transaction":
      return `${summary.posting_count} 条账户分录 · ${originLabel(summary.source)}`;
    case "meal":
      return `${mealSlot(summary.slot)} · ${summary.kcal.toFixed(1)} kcal · ${summary.food_count} 项食物`;
    case "weight":
      return `${summary.kg} kg`;
    case "garmin": {
      const measured = summary.summary;
      if (measured.steps !== undefined) {
        return `${measured.steps} 步`;
      }
      if (measured.sleep_seconds !== undefined) {
        return `睡眠 ${measured.sleep_seconds} 秒`;
      }
      if (measured.resting_hr !== undefined) {
        return `静息心率 ${measured.resting_hr} bpm`;
      }
      return "已记录健康测量";
    }
    case "event":
      return shortened(eventValue(summary), 160);
    case "draft":
      return `${draftStatus(summary.status)} · ${summary.record_count} 条拟议记录`;
  }
}
