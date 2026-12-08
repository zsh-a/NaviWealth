import type { NaviExtension } from "naviwealth-sdk/types";
import { short } from "./format";

export function eventAmount(value: string, unit: string): string {
  return unit === "" ? value : `${value} ${short(unit, Math.max(1, 150 - [...value].length))}`;
}

export function eventRef(event: NaviExtension.ReviewEvent): NaviExtension.ReviewEventRef {
  return { owner: event.owner, kind: event.kind };
}

export function sameEvent(
  a: NaviExtension.ReviewEventRef,
  b: NaviExtension.ReviewEventRef,
): boolean {
  return a.owner === b.owner && a.kind === b.kind;
}

export function originalValue(
  value: NaviExtension.EventValue,
  spec: NaviExtension.ValueSpec,
): string {
  switch (value.type) {
    case "occurrence":
      return "已记录";
    case "scale":
      return `${value.value}/5`;
    case "duration":
      return `${value.value} 分钟`;
    case "quantity": {
      if (spec.type !== "quantity") {
        throw new Error("Quantity spec mismatch");
      }
      return `${value.value} ${spec.unit}`;
    }
  }
}

export function sleepMinutes(minutes: number): string {
  return `${Math.floor(minutes / 60)} 小时 ${minutes % 60} 分`;
}
