import type { NaviExtension } from "naviwealth-sdk/types";
import { measured } from "./format";
import { tr } from "./i18n";

export function coverage(stats: NaviExtension.ReviewHealthStats, days: number) {
  return tr("完整 %{full} 天 · 部分 %{partial} 天 · 未记 %{missing} 天", {
    full: stats.complete_days,
    partial: stats.logged_days - stats.complete_days,
    missing: days - stats.logged_days,
  });
}

export function intake(stats: NaviExtension.ReviewHealthStats): string {
  return measured((stats.average ?? stats.logged_average)?.kcal ?? null, tr("kcal/日"));
}

export function sleep(seconds: number | null): string {
  if (seconds === null) {
    return "—";
  }
  const minutes = Math.round(seconds / 60);
  return tr("%{v} 小时 %{v1} 分", { v: Math.floor(minutes / 60), v1: minutes % 60 });
}

export function chartable(points: { value: number | null }[]): boolean {
  return (
    points.length >= 2 &&
    points.some((p) => p.value !== null) &&
    points.every((p) => p.value === null || (Number.isFinite(p.value) && Math.abs(p.value) <= 1e12))
  );
}

export function oneDecimal(value: number | null): number | null {
  return value === null ? null : Math.round(value * 10) / 10;
}
