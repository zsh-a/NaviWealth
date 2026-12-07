export function amount(minor: string, currency: string): string {
  const negative = minor.startsWith("-");
  const digits = (negative ? minor.slice(1) : minor).padStart(3, "0");
  return (
    currency +
    " " +
    (negative ? "−" : "") +
    digits.slice(0, -2).replace(/\B(?=(\d{3})+(?!\d))/g, ",") +
    "." +
    digits.slice(-2)
  );
}

/** Civil-day labels are deterministic on native engines without a complete Intl locale table. */
export function civilDate(day: string, language = "zh", includeWeekday = false): string {
  const date = new Date(`${day}T00:00:00Z`);
  const month = date.getUTCMonth();
  const weekday = date.getUTCDay();
  if (language.startsWith("zh")) {
    return `${month + 1}月${date.getUTCDate()}日${includeWeekday ? `，周${"日一二三四五六"[weekday]}` : ""}`;
  }
  const months = [
    "Jan",
    "Feb",
    "Mar",
    "Apr",
    "May",
    "Jun",
    "Jul",
    "Aug",
    "Sep",
    "Oct",
    "Nov",
    "Dec",
  ];
  const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  return `${months[month]} ${date.getUTCDate()}${includeWeekday ? `, ${weekdays[weekday]}` : ""}`;
}

export function shiftDay(day: string, offset: number): string {
  const date = new Date(`${day}T00:00:00Z`);
  date.setUTCDate(date.getUTCDate() + offset);
  return date.toISOString().slice(0, 10);
}

export function recordValue(row: NaviExtension.RecordRow): string {
  const s = row.summary;
  switch (s.type) {
    case "transaction":
      return s.postings.map((p) => amount(p.minor, p.currency)).join(" · ");
    case "meal":
      return `${s.kcal.toFixed(1)} kcal`;
    case "weight":
      return `${s.kg.toFixed(1)} kg`;
    // biome-ignore lint/suspicious/noFallthroughSwitchClause: the typed event value is exhaustive.
    case "event":
      switch (s.value.type) {
        case "occurrence":
          return "已记录";
        case "scale":
          return `${s.value.value}/5`;
        case "duration":
          return `${s.value.value} 分钟`;
        case "quantity":
          return s.value.value + (s.kind.value.type === "quantity" ? ` ${s.kind.value.unit}` : "");
      }
    case "garmin":
      return [
        s.summary.steps === undefined ? null : `${s.summary.steps} 步`,
        s.summary.burned_kcal === undefined ? null : `${s.summary.burned_kcal} kcal`,
      ]
        .filter(Boolean)
        .join(" · ");
    case "draft":
      return `${s.record_count} 条拟议记录`;
  }
}

export const kindNames: Record<NaviExtension.RecordType, string> = {
  transaction: "交易",
  meal: "饮食",
  weight: "体重",
  garmin: "Garmin",
  event: "事件",
  draft: "待审核草稿",
};
