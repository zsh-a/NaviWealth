import { shiftDay } from "naviwealth-sdk/dates";
import { locale } from "nsh";

// Civil day strings are already projected in the owner's time zone. Do not
// convert them through the device time zone or rely on QuickJS's Intl locale
// support (which may fall back to English even for a Chinese app locale).
// i18n-ignore: Chinese weekday glyphs for the zh date branch.
export const weekdays = ["日", "一", "二", "三", "四", "五", "六"] as const;
export const weekdaysEn = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const;
export const monthsEn = [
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
