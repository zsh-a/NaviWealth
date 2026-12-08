// Reads only the declared, granted coffee kind from General events.
// These owner-selected parameters are estimates, not medical measurements.
import type { NativeData } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";

export const SETTINGS = {
  limitMg: { initial: 250, min: 50, max: 1000, step: 25 },
  mgPerCup: { initial: 95, min: 5, max: 500, step: 5 },
};
export type SettingKey = keyof typeof SETTINGS;
export type CaffeineSettings = { limitMg: number | null; mgPerCup: number | null };

function readSetting(storage: NaviExtension.Storage, key: SettingKey): number | null {
  const { initial, min, max, step } = SETTINGS[key];
  const stored = storage[key];
  if (stored === null || stored === undefined) {
    return initial;
  }
  return typeof stored === "number" &&
    Number.isSafeInteger(stored) &&
    stored >= min &&
    stored <= max &&
    (stored - min) % step === 0
    ? stored
    : null;
}

export function configuration(storage: NaviExtension.Storage): CaffeineSettings {
  return { limitMg: readSetting(storage, "limitMg"), mgPerCup: readSetting(storage, "mgPerCup") };
}

export type Estimate = {
  cups: number;
  mg: number;
  kind: Readonly<NaviExtension.RecordKind>;
  limitMg: number;
  mgPerCup: number;
};

export function readEstimate(
  data: Pick<NativeData, "shared" | "today">,
  settings: CaffeineSettings,
): Estimate | { error: string } {
  const unavailable = (error: string) => ({ error });
  if (settings.limitMg === null || settings.mgPerCup === null) {
    return unavailable("保存的设置值无效。");
  }
  const coffee = data.shared
    ?.find((source) => source.provider === "events")
    ?.records?.find((record) => record.kind.id === "coffee");
  if (!coffee) {
    return unavailable("咖啡事件的计量单位不匹配，无法估算。");
  }
  const kind = coffee.kind;
  if (
    kind.id !== "coffee" ||
    kind.value.type !== "quantity" ||
    kind.value.unit !== "杯" ||
    kind.value.step !== 1
  ) {
    return unavailable("咖啡事件的计量单位不匹配，无法估算。");
  }
  const events = coffee.events;
  let cups = 0;
  for (const e of events) {
    if (
      e.extension_id !== "events" ||
      e.kind_id !== "coffee" ||
      e.day !== data.today ||
      e.value.type !== "quantity" ||
      !Number.isSafeInteger(e.value.value) ||
      e.value.value < 1
    ) {
      return unavailable("今天的咖啡记录无法核对。");
    }
    cups += e.value.value;
    if (!Number.isSafeInteger(cups) || cups > 10000) {
      return unavailable("今日杯数超出估算范围。");
    }
  }
  return {
    cups,
    mg: cups * settings.mgPerCup,
    kind,
    limitMg: settings.limitMg,
    mgPerCup: settings.mgPerCup,
  };
}
