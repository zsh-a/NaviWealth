import { tr } from "./copy";
import { chinese } from "./i18n";
import type { NaviExtension } from "./index";
import { displayAmount, formatNativeAmount } from "./money";

const SHORT_MONTHS = [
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

export function calendarMonth(day: string, year = false) {
  const [y, m] = day.split("-").map(Number);
  // i18n-ignore: month names and calendar order.
  return chinese()
    ? `${year ? `${y}年` : ""}${m}月`
    : `${SHORT_MONTHS[m - 1]}${year ? ` ${y}` : ""}`;
}

/** Civil-day labels are deterministic on native engines without a complete Intl locale table. */
export function civilDate(
  day: string,
  language?: string,
  includeWeekday = false,
  includeYear = false,
): string {
  language ??= chinese() ? "zh" : "en";
  const date = new Date(`${day}T00:00:00Z`);
  const month = date.getUTCMonth();
  const weekday = date.getUTCDay();
  if (language.startsWith("zh")) {
    return `${includeYear ? `${date.getUTCFullYear()}年` : ""}${month + 1}月${date.getUTCDate()}日${includeWeekday ? `，周${"日一二三四五六"[weekday]}` : ""}`;
  }
  const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  return `${SHORT_MONTHS[month]} ${date.getUTCDate()}${includeYear ? `, ${date.getUTCFullYear()}` : ""}${includeWeekday ? `, ${weekdays[weekday]}` : ""}`;
}

/** A range of civil days. A shared year or month need only appear once. */
export function civilRange({ from, to }: { from: string; to: string }, withYear = false): string {
  const dated = (day: string) => civilDate(day, undefined, false, true);
  if (from === to) {
    return withYear ? dated(from) : civilDate(from);
  }
  if (from.slice(0, 4) !== to.slice(0, 4)) {
    return `${dated(from)} – ${dated(to)}`;
  }
  const zh = chinese();
  const first = civilDate(from, undefined, false, withYear && zh);
  if (from.slice(5, 7) === to.slice(5, 7)) {
    const last = Number(to.slice(-2));
    // i18n-ignore: compact range with a common month.
    return zh ? `${first}–${last}日` : `${first} – ${last}${withYear ? `, ${to.slice(0, 4)}` : ""}`;
  }
  return `${first} – ${civilDate(to, undefined, false, withYear && !zh)}`;
}

export function recordValue(row: NaviExtension.RecordRow): string {
  const s = row.summary;
  switch (s.type) {
    case "transaction":
      return s.postings.map((p) => formatNativeAmount(p.minor, p.currency)).join(" · ");
    case "meal":
      // Energy is an estimate: whole kilocalories, grouped like money.
      return `${Math.round(s.kcal).toLocaleString("en-US")} kcal`;
    case "weight":
      return `${s.kg.toFixed(1)} kg`;
    // biome-ignore lint/suspicious/noFallthroughSwitchClause: the typed event value is exhaustive.
    case "event":
      switch (s.value.type) {
        case "occurrence":
          return tr("已记录");
        case "scale":
          return `${s.value.value}/5`;
        case "duration":
          return tr("%{value} 分钟", { value: s.value.value });
        case "quantity":
          return s.value.value + (s.kind.value.type === "quantity" ? ` ${s.kind.value.unit}` : "");
      }
    case "garmin":
      return [
        s.summary.steps === undefined
          ? null
          : tr("%{steps} 步", { steps: s.summary.steps.toLocaleString("en-US") }),
        s.summary.burned_kcal === undefined
          ? null
          : `${s.summary.burned_kcal.toLocaleString("en-US")} kcal`,
      ]
        .filter(Boolean)
        .join(" · ");
    case "draft":
      return tr("%{record_count} 条拟议记录", { record_count: s.record_count });
  }
}

export const kindNames: Record<NaviExtension.RecordType, string> = {
  transaction: tr("交易"),
  meal: tr("饮食"),
  weight: tr("体重"),
  garmin: "Garmin",
  event: tr("事件"),
  draft: tr("AI 草稿"),
};

export function draftStatus(summary: NaviExtension.RecordSummary): string {
  if (summary.type !== "draft") {
    return tr("待确认");
  }
  return {
    editing: tr("待补充"),
    analyzing: tr("识别中"),
    ready: tr("待确认"),
    failed: tr("待重试"),
  }[summary.status];
}

export function sourceName(source: NaviExtension.RecordOrigin): string {
  switch (source.kind) {
    case "manual":
      return tr("手动记录");
    case "statement":
      switch (source.detail) {
        case "alipay":
          return tr("支付宝");
        case "jd":
          return chinese() ? "京东支付" : "JD Pay";
        case "wechat":
          return tr("微信支付");
        case "ccb":
          return chinese() ? "建行储蓄卡" : "CCB debit card";
        case "cmb-credit":
          return tr("招行信用卡");
        case "bank-sms":
          return tr("银行短信");
        case "generic":
          return tr("账单导入");
        default:
          return source.detail || tr("账单导入");
      }
    case "investment":
      return source.detail || tr("投资记录");
    case "recognition":
      return tr("识别记录");
    case "extension":
      return source.detail || tr("扩展记录");
    case "balance-check":
      return tr("余额核对");
    case "unknown":
      return tr("来源未记录");
  }
}

/** Paired own-account movements: keep both signed amounts for an exchange. */
export function ownTransfer(postings: NaviExtension.RecordPosting[]) {
  if (postings.length !== 2) {
    return null;
  }
  const [a, b] = postings.map((posting) => BigInt(posting.minor));
  const exchange = postings[0].currency !== postings[1].currency;
  if (a * b >= 0n || (!exchange && a + b !== 0n)) {
    return null;
  }
  const [from, to] = a < 0n ? postings : [postings[1], postings[0]];
  const name = (posting: NaviExtension.RecordPosting) => posting.account.split(":").at(-1);
  return { from: name(from), to: name(to), minor: to.minor, currency: to.currency, exchange };
}

/** A row names its origin only when it is not the ordinary owner-confirmed record. */
function rowSource(source: NaviExtension.RecordOrigin): string | null {
  return source.kind === "manual" ? null : sourceName(source);
}

export function recordSubtitle(row: NaviExtension.RecordRow, compact = false): string {
  const s = row.summary;
  switch (s.type) {
    case "transaction": {
      const transfer = ownTransfer(s.postings);
      if (transfer) {
        return [`${transfer.from} → ${transfer.to}`, rowSource(s.source)]
          .filter(Boolean)
          .join(" · ");
      }
      const account = s.postings[0]?.account.split(":").at(-1);
      return [account, rowSource(s.source)].filter(Boolean).join(" · ") || sourceName(s.source);
    }
    case "meal": {
      const v = { breakfast: tr("早餐"), lunch: tr("午餐"), dinner: tr("晚餐"), snack: tr("加餐") }[
        s.slot
      ];
      if (compact) {
        return v;
      }
      return s.food_count === 1
        ? tr("%{v} · 1 项食物", { v })
        : tr("%{v} · %{food_count} 项食物", { v, food_count: s.food_count });
    }
    case "weight":
      return tr("体重记录");
    case "garmin":
      return tr("日同步汇总");
    case "event":
      return kindNames[row.record.kind];
    case "draft":
      return draftStatus(s);
  }
}

export function recordDisplayValues(row: NaviExtension.RecordRow): string[] {
  const summary = row.summary;
  if (summary.type !== "transaction") {
    return [recordValue(row)];
  }
  const transfer = ownTransfer(summary.postings);
  return transfer && !transfer.exchange
    ? [displayAmount(transfer.minor, transfer.currency)]
    : summary.postings.map((posting) => displayAmount(posting.minor, posting.currency));
}
