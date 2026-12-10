import { shiftDay } from "naviwealth-sdk/dates";
import { kindNames } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import { locale } from "nsh";

// Civil day strings are already projected in the owner's time zone. Do not
// convert them through the device time zone or rely on QuickJS's Intl locale
// support (which may fall back to English even for a Chinese app locale).
export const weekdays = ["日", "一", "二", "三", "四", "五", "六"] as const;
export const weekdaysEn = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const;
const monthsEn = [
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
] as const;
export function dateLabel(day: string, current?: string) {
  const [year, month, date] = day.split("-").map(Number);
  const zh = locale().startsWith("zh");
  const weekday = new Date(`${day}T00:00:00Z`).getUTCDay();
  const sameYear = current?.startsWith(`${year}-`) ?? true;
  const order = locale().startsWith("en-US")
    ? `${monthsEn[month - 1]} ${date}`
    : `${date} ${monthsEn[month - 1]}`;
  return {
    date: zh
      ? `${sameYear ? "" : `${year}年`}${month}月${date}日`
      : `${order}${sameYear ? "" : ` ${year}`}`,
    weekday: zh ? `周${weekdays[weekday]}` : weekdaysEn[weekday],
    relative:
      day === current
        ? zh
          ? "今天"
          : "Today"
        : current && day === shiftDay(current, -1)
          ? zh
            ? "昨天"
            : "Yesterday"
          : null,
  };
}

export function draftStatus(summary: NaviExtension.RecordSummary): string {
  if (summary.type !== "draft") {
    return "待确认";
  }
  return {
    editing: "待补充",
    analyzing: "识别中",
    ready: "待确认",
    failed: "待重试",
  }[summary.status];
}

export function sourceName(source: NaviExtension.RecordOrigin): string {
  switch (source.kind) {
    case "manual":
      return "手动记录";
    case "statement":
      return source.detail || "账单导入";
    case "investment":
      return source.detail || "投资记录";
    case "recognition":
      return "识别记录";
    case "extension":
      return source.detail || "扩展记录";
    case "balance-check":
      return "余额核对";
    case "unknown":
      return "来源未记录";
  }
}

/** A move between two own accounts in one currency: one amount, a direction. */
export function ownTransfer(postings: NaviExtension.RecordPosting[]) {
  if (postings.length !== 2 || postings[0].currency !== postings[1].currency) {
    return null;
  }
  const [a, b] = postings.map((posting) => BigInt(posting.minor));
  if (a + b !== 0n || a === 0n) {
    return null;
  }
  const [from, to] = a < 0n ? postings : [postings[1], postings[0]];
  const name = (posting: NaviExtension.RecordPosting) => posting.account.split(":").at(-1);
  return { from: name(from), to: name(to), minor: to.minor, currency: to.currency };
}

export function recordSubtitle(row: NaviExtension.RecordRow): string {
  const s = row.summary;
  switch (s.type) {
    case "transaction": {
      const transfer = ownTransfer(s.postings);
      if (transfer) {
        return [`${transfer.from} → ${transfer.to}`, sourceName(s.source)].join(" · ");
      }
      const account = s.postings[0]?.account.split(":").at(-1);
      return [account, sourceName(s.source)].filter(Boolean).join(" · ");
    }
    case "meal":
      return `${{ breakfast: "早餐", lunch: "午餐", dinner: "晚餐", snack: "加餐" }[s.slot]} · ${s.food_count} 项食物`;
    case "weight":
      return "体重记录";
    case "garmin":
      return "日同步汇总";
    case "event":
      return kindNames[row.record.kind];
    case "draft":
      return draftStatus(s);
  }
}
