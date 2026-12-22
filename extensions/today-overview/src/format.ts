import type { NaviExtension } from "naviwealth-sdk/types";
import { fontScale, windowSize } from "nsh";

export type Summary = NaviExtension.TodaySummary;
export type TodayActions = { action: (target: NaviExtension.TodayAction) => void };

export function measure(value: number, unit: string, decimals = 0) {
  return `${value.toFixed(decimals).replace(/^-/, "−")} ${unit}`;
}

export function wideMetrics() {
  return fontScale() <= 1.2 && windowSize().width / fontScale() >= 350;
}

export function grouped(value: number) {
  return Math.round(value)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}
