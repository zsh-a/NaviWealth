import { shiftDay } from "naviwealth-sdk/dates";
import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";

export type Day = Readonly<NaviExtension.WearableDayInput>;
export type Range = { from: string; to: string };

export const METRICS = [
  { key: "sleep_seconds", label: tr("睡眠时长"), unit: "" },
  { key: "sleep_score", label: tr("睡眠评分"), unit: tr("分") },
  { key: "resting_hr", label: tr("静息心率"), unit: "bpm" },
  { key: "hrv_ms", label: "HRV", unit: "ms" },
  { key: "body_battery_high", label: tr("身体电量峰值"), unit: tr("分") },
  { key: "steps", label: tr("步数"), unit: tr("步") },
  { key: "stress_avg", label: tr("平均压力"), unit: tr("分") },
  { key: "burned_kcal", label: tr("总消耗"), unit: "kcal" },
  { key: "active_burned_kcal", label: tr("活动消耗"), unit: "kcal" },
  { key: "resting_burned_kcal", label: tr("静息消耗"), unit: "kcal" },
] as const;
export type MetricSpec = (typeof METRICS)[number];
export type MetricKey = MetricSpec["key"];

export const SPECIALTY_METRICS = METRICS.filter(
  ({ key }) =>
    !["sleep_seconds", "burned_kcal", "active_burned_kcal", "resting_burned_kcal"].includes(key),
);
export const GLANCE_METRICS = SPECIALTY_METRICS.filter(({ key }) =>
  ["sleep_score", "hrv_ms", "body_battery_high", "steps"].includes(key),
);

export function metric(key: MetricKey): MetricSpec {
  // The metric key space is exactly the keys of METRICS.
  return METRICS.find((item) => item.key === key) as MetricSpec;
}

function grouped(value: number, decimals: number): string {
  return value.toFixed(decimals).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

export function figure(spec: MetricSpec, value: number | undefined, average = false) {
  if (value === undefined) {
    return { value: "—", unit: undefined };
  }
  if (spec.key === "sleep_seconds") {
    const minutes = Math.round(value / 60);
    return {
      value: tr("%{v} 时 %{v1} 分", { v: Math.floor(minutes / 60), v1: minutes % 60 }),
      unit: undefined,
    };
  }
  const decimals =
    average &&
    !["steps", "burned_kcal", "active_burned_kcal", "resting_burned_kcal"].includes(spec.key)
      ? 1
      : 0;
  return { value: grouped(value, decimals), unit: spec.unit || undefined };
}

export function valueLabel(spec: MetricSpec, value: number | undefined, average = false): string {
  const parts = figure(spec, value, average);
  return [parts.value, parts.unit].filter(Boolean).join(" ");
}

export function observations(rows: readonly Day[], key: MetricKey) {
  const values = rows.flatMap((row) => (row[key] === undefined ? [] : [row[key]]));
  return {
    count: values.length,
    mean:
      values.length > 0 ? values.reduce((sum, value) => sum + value, 0) / values.length : undefined,
  };
}

export function formatHrv(status: string) {
  switch (status.toUpperCase()) {
    case "BALANCED":
      return tr("平衡");
    case "UNBALANCED":
      return tr("不平衡");
    case "LOW":
      return tr("偏低");
    case "POOR":
      return tr("较差");
  }
  return status
    .toLowerCase()
    .replaceAll("_", " ")
    .replace(/^./, (first) => first.toUpperCase());
}

export function authorizedRange(today: string, from: string, to: string): Range | null {
  if (!today) {
    return null;
  }
  const first = from < shiftDay(today, -365) ? shiftDay(today, -365) : from;
  const last = to > today ? today : to;
  return first <= last ? { from: first, to: last } : null;
}

export function dates(range: Range): string[] {
  const days: string[] = [];
  for (let day = range.from; day <= range.to; day = shiftDay(day, 1)) {
    days.push(day);
  }
  return days;
}

export function trendPoints(range: Range, rows: readonly Day[], spec: MetricSpec) {
  const indexed = new Map(rows.map((row) => [row.day, row]));
  return dates(range).map((day) => {
    const value = indexed.get(day)?.[spec.key];
    return { day, value: value ?? null, amount: valueLabel(spec, value) };
  });
}
