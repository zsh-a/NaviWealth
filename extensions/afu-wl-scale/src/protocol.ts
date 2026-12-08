/** AFU-WL/Welland live protocol. Wire fixtures documented at Mzdyl/ant-afu-welland-scale. */
export const SERVICE = "0000ffb0-0000-1000-8000-00805f9b34fb";
export const WRITE = "0000ffb1-0000-1000-8000-00805f9b34fb";
export const NOTIFY = "0000ffb2-0000-1000-8000-00805f9b34fb";
export interface Identity {
  deviceType: number;
  protocolVersion: number;
}
export interface Profile {
  height_cm: number;
  age_years: number;
  sex: "male" | "female";
}
export interface Reading {
  weight_grams: number;
  stable: boolean;
}
export interface Evidence {
  weight_grams: number;
  resistance_ohm: number | null;
}
export type Event =
  | ({ kind: "weight" } & Reading)
  | { kind: "impedance"; weight_grams: number; adc: number[] };
export interface Advertisement {
  name: string;
  manufacturerData: Record<string, string>;
  serviceData?: Record<string, string>;
}
const MIN_GRAMS = 20_000;
const MAX_GRAMS = 0x3ffff;
const valid = (grams: number) => grams >= MIN_GRAMS && grams <= MAX_GRAMS;
const sum = (data: Uint8Array) => data.slice(2, 19).reduce((a, b) => a + b, 0);
const ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
function decode(value: string): Uint8Array {
  if (value.length % 4 !== 0 || !/^[A-Za-z0-9+/]*={0,2}$/.test(value)) {
    throw new Error("invalid_base64");
  }
  let held = 0,
    bits = 0;
  const bytes: number[] = [];
  for (const char of value) {
    if (char === "=") {
      break;
    }
    held = (held << 6) | ALPHABET.indexOf(char);
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      bytes.push((held >> bits) & 255);
    }
  }
  return Uint8Array.from(bytes);
}
export function base64(data: Uint8Array): string {
  let encoded = "";
  for (let i = 0; i < data.length; i += 3) {
    const remaining = data.length - i;
    const value = (data[i] << 16) | ((data[i + 1] ?? 0) << 8) | (data[i + 2] ?? 0);
    encoded +=
      ALPHABET[(value >> 18) & 63] +
      ALPHABET[(value >> 12) & 63] +
      (remaining > 1 ? ALPHABET[(value >> 6) & 63] : "=") +
      (remaining > 2 ? ALPHABET[value & 63] : "=");
  }
  return encoded;
}
function companyId(key: string): number | null {
  const normalized = key.toLowerCase();
  if (/^\d+$/.test(normalized)) {
    return Number(normalized);
  }
  if (/^0x[0-9a-f]{1,4}$/.test(normalized)) {
    return Number.parseInt(normalized, 16);
  }
  return null;
}
function serviceId(key: string): number | null {
  const match = /^(?:0000([0-9a-f]{4})-0000-1000-8000-00805f9b34fb|([0-9a-f]{4}))$/i.exec(key);
  return match ? Number.parseInt(match[1] ?? match[2], 16) : null;
}
export function identify(device: Advertisement): Identity | null {
  if (!device.name.startsWith("AFU-WL")) {
    return null;
  }
  const manufacturer = Object.entries(device.manufacturerData);
  const service = Object.entries(device.serviceData ?? {});
  if (manufacturer.length > 32 || service.length > 32) {
    return null;
  }
  const candidates = [
    ...manufacturer.map(([key, data]) => [companyId(key), data] as const),
    ...service.map(([key, data]) => [serviceId(key), data] as const),
  ];
  let found: Identity | null = null;
  for (const [company, encoded] of candidates) {
    if (company !== 0x27ac || encoded.length > 340) {
      continue;
    }
    let data: Uint8Array;
    try {
      data = decode(encoded);
    } catch {
      continue;
    }
    if (data.length < 7 || data.length > 254) {
      continue;
    }
    const protocolVersion = data[6];
    if (found && found.protocolVersion !== protocolVersion) {
      return null;
    }
    found = { deviceType: 0x27, protocolVersion };
  }
  return found && found.protocolVersion <= 2 ? found : null;
}
export function readPacket(data: Uint8Array): Event | null {
  if (
    data.length !== 20 ||
    data[0] !== 0xac ||
    data[1] < 0x20 ||
    data[1] > 0x2f ||
    (sum(data) & 31) !== (data[19] & 31)
  ) {
    throw new Error("invalid_scale_packet");
  }
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  if (data[18] === 0xd5) {
    const encoded = view.getUint32(2);
    const weight_grams = encoded & MAX_GRAMS;
    const stable = !!(encoded & 0x80000000);
    if (stable && !valid(weight_grams)) {
      throw new Error("invalid_scale_weight");
    }
    return { kind: "weight", weight_grams, stable };
  }
  if (data[18] === 0xd6) {
    const count = data[2];
    const end = 4 + count * 2;
    if (count < 1 || count > 5 || end + 5 > 18 || data[end] !== 1) {
      throw new Error("invalid_scale_packet");
    }
    const encoded = view.getUint32(end + 1);
    const weight_grams = encoded & MAX_GRAMS;
    if (!(encoded & 0x80000000) || !valid(weight_grams)) {
      throw new Error("invalid_scale_weight");
    }
    const adc = Array.from({ length: count }, (_, i) => view.getUint16(4 + i * 2));
    return { kind: "impedance", weight_grams, adc };
  }
  return null;
}
function resistance(grams: number, adc: number[]): number | null {
  // This proxy is not a calibrated wrist-to-ankle resistance measurement.
  const raw = adc[0];
  const value =
    adc.length === 5
      ? adc[4]
      : raw >= 1500
        ? Math.round(((raw - 1000 - (grams / 1000) * 4) / 6) * 100) / 100
        : raw;
  return value >= 100 && value <= 1500 ? value : null;
}
/** A session emits only current-load evidence. undefined retains the existing draft; null clears it. */
export class Protocol {
  latest: Evidence | null = null;
  reading: Reading | null = null;
  feed(data: string): Evidence | null | undefined {
    try {
      const event = readPacket(decode(data));
      if (!event) {
        return undefined;
      }
      if (event.kind === "weight") {
        this.reading = { weight_grams: event.weight_grams, stable: event.stable };
        if (!event.stable) {
          this.latest = null;
          return null;
        }
        if (this.latest?.weight_grams === event.weight_grams) {
          return undefined;
        }
        this.latest = { weight_grams: event.weight_grams, resistance_ohm: null };
      } else {
        if (this.latest?.weight_grams !== event.weight_grams) {
          throw new Error("stale_scale_measurement");
        }
        const value = resistance(event.weight_grams, event.adc);
        if (value === null || value === this.latest.resistance_ohm) {
          return undefined;
        }
        this.latest = { weight_grams: event.weight_grams, resistance_ohm: value };
      }
      return this.latest;
    } catch (error) {
      this.latest = null;
      this.reading = null;
      throw error;
    }
  }
}
export function initialization(
  profile: Profile,
  seconds: number,
  offset: number,
  identity: Identity,
  name: string,
): Uint8Array[] {
  if (
    !Number.isInteger(profile.height_cm) ||
    profile.height_cm < 80 ||
    profile.height_cm > 230 ||
    !Number.isInteger(profile.age_years) ||
    profile.age_years < 5 ||
    profile.age_years > 120 ||
    !Number.isInteger(offset) ||
    offset < -48 ||
    offset > 56 ||
    identity.deviceType !== 0x27 ||
    identity.protocolVersion < 0 ||
    identity.protocolVersion > 2 ||
    !Number.isInteger(seconds) ||
    seconds < 0 ||
    seconds > 0xffffffff
  ) {
    throw new Error("invalid_scale_initialization");
  }
  const packet = new Uint8Array(20);
  packet.set([0xac, identity.deviceType]);
  new DataView(packet.buffer).setUint32(2, seconds);
  packet[6] = offset;
  packet[8] = 1;
  packet[9] = profile.height_cm;
  packet[12] = profile.age_years;
  packet[13] = profile.sex === "male" ? 1 : 2;
  packet[16] = 3;
  packet[18] = 0xd0;
  packet[19] = sum(packet) & 255;
  if (name !== "AFU-WL-TZ-A1") {
    return [packet];
  }
  const clock = new Uint8Array(20);
  clock.set([0xac, identity.deviceType, 8]);
  new DataView(clock.buffer).setUint32(3, seconds);
  clock[7] = offset;
  clock[18] = 0xdf;
  clock[19] = sum(clock) & 255;
  return [clock, packet];
}
