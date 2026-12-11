import type { NaviExtension } from "naviwealth-sdk/types";
import { short } from "./format";
import { tr } from "./i18n";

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
      return tr("已记录");
    case "scale":
      return `${value.value}/5`;
    case "duration":
      return tr("%{value} 分钟", { value: value.value });
    case "quantity": {
      if (spec.type !== "quantity") {
        throw new Error("Quantity spec mismatch");
      }
      return `${value.value} ${spec.unit}`;
    }
  }
}

export function sleepMinutes(minutes: number): string {
  return tr("%{v} 小时 %{v1} 分", { v: Math.floor(minutes / 60), v1: minutes % 60 });
}
