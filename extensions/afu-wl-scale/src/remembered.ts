import { NativePages } from "naviwealth/native";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { type NativeData, setPreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { Accessor } from "nsh";
import type { Identity } from "./protocol";

const KEY = "remembered-device";
export interface DeviceIdentity extends Identity {
  address: string;
  name: string;
}
function read(value: unknown): DeviceIdentity | null {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return null;
  }
  const device = value as Record<string, unknown>;
  if (
    typeof device.address !== "string" ||
    !/^([0-9a-f]{2}:){5}[0-9a-f]{2}$/i.test(device.address) ||
    typeof device.name !== "string" ||
    !device.name.startsWith("AFU-WL") ||
    device.deviceType !== 0x27 ||
    typeof device.protocolVersion !== "number" ||
    !Number.isInteger(device.protocolVersion) ||
    device.protocolVersion < 0 ||
    device.protocolVersion > 2
  ) {
    return null;
  }
  return {
    address: device.address,
    name: device.name,
    deviceType: device.deviceType,
    protocolVersion: device.protocolVersion,
  };
}
export function rememberedDevice(props: NativePageProps) {
  let previous: NaviExtension.Json = null;
  return {
    async load() {
      const data = (await NativePages.data(props.extension, props.scope)) as Accessor<{
        data?: NativeData;
        error?: string;
      }>;
      const value = data();
      if (value.error) {
        throw new Error(value.error);
      }
      previous = value.data?.storage?.[KEY] ?? null;
      return read(previous);
    },
    async save(device: DeviceIdentity) {
      const value = { ...device };
      await setPreference(props.extension, props.scope, KEY, value, previous);
      previous = value;
      return device;
    },
  };
}
