import type { NaviExtension } from "naviwealth-sdk/types";
import { measured } from "./format";

export function intake(stats: NaviExtension.ReviewHealthStats): string {
  return measured(stats.average?.kcal ?? null, "kcal/日");
}

export function sleep(seconds: number | null): string {
  if (seconds === null) {
    return "—";
  }
  const minutes = Math.round(seconds / 60);
  return `${Math.floor(minutes / 60)} 小时 ${minutes % 60} 分`;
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
