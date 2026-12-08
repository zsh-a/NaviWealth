import { Hardware } from "naviwealth/native";
import type { NativePageProps } from "./runtime";

export interface BleStatus {
  available: boolean;
  enabled: boolean;
  permissionGranted?: boolean;
  requiresPermission?: boolean;
}

export interface BleDevice {
  sessionId: string;
  address: string;
  name: string;
  rssi: number;
  manufacturerData: Record<string, string>;
  serviceUuids: string[];
  serviceData?: Record<string, string>;
}

export interface BleConnection {
  sessionId: string;
  state: "connecting" | "ready" | "disconnected" | "scan_stopped";
  reason?: string;
}

export interface BleNotification {
  sessionId: string;
  dataBase64: string | null;
  serviceUuid?: string;
  characteristicUuid?: string;
}

export interface BleError {
  sessionId: string;
  code: string;
  message: string;
}

export interface BleSession {
  readonly sessionId: string;
  status(): Promise<BleStatus>;
  startScan(timeoutMs: number): Promise<void>;
  stopScan(): Promise<void>;
  connect(address: string): Promise<void>;
  disconnect(): Promise<void>;
  write(dataBase64: string): Promise<void>;
  onDevice(listener: (event: BleDevice) => void): () => void;
  onConnection(listener: (event: BleConnection) => void): () => void;
  onNotification(listener: (event: BleNotification) => void): () => void;
  onError(listener: (event: BleError) => void): () => void;
  close(): Promise<void>;
}

type BleEvent =
  | (BleDevice & { type: "device" })
  | (BleConnection & { type: "connection" })
  | (BleNotification & { type: "notification" })
  | (BleError & { type: "error" });

function statusValue(value: unknown): BleStatus {
  if (
    typeof value !== "object" ||
    value === null ||
    !("available" in value) ||
    typeof value.available !== "boolean" ||
    !("enabled" in value) ||
    typeof value.enabled !== "boolean" ||
    ("permissionGranted" in value && typeof value.permissionGranted !== "boolean") ||
    ("requiresPermission" in value && typeof value.requiresPermission !== "boolean")
  ) {
    throw new Error("invalid_bluetooth_status");
  }
  return value as BleStatus;
}

export async function bleStatus(props: NativePageProps): Promise<BleStatus> {
  return statusValue(await Hardware.status(props.extension, props.scope));
}

/** Start a page-owned foreground lease for a reviewed GATT profile.
 * Close when leaving the feature, including while a scan or connect is pending.
 */
export async function createBleSession(
  props: NativePageProps,
  profile: string,
): Promise<BleSession> {
  const devices = new Set<(event: BleDevice) => void>();
  const connections = new Set<(event: BleConnection) => void>();
  const notifications = new Set<(event: BleNotification) => void>();
  const errors = new Set<(event: BleError) => void>();
  let closed = false;
  const sessionId = await Hardware.begin(
    props.extension,
    props.scope,
    profile,
    (value: unknown) => {
      const event = value as BleEvent; // Validated by Hardware.
      if (closed || event.sessionId !== sessionId) {
        return;
      }
      switch (event.type) {
        case "device":
          for (const listener of devices) {
            listener(event);
          }
          break;
        case "connection":
          for (const listener of connections) {
            listener(event);
          }
          break;
        case "notification":
          for (const listener of notifications) {
            listener(event);
          }
          break;
        case "error":
          for (const listener of errors) {
            listener(event);
          }
          break;
      }
    },
  );

  async function request(operation: string, input: Record<string, unknown> = {}) {
    if (closed) {
      throw new Error("Bluetooth session is no longer active");
    }
    return Hardware.operation(props.extension, sessionId, operation, input);
  }
  async function acknowledge(operation: string, input: Record<string, unknown>, key: string) {
    const value = await request(operation, input);
    if (
      typeof value !== "object" ||
      value === null ||
      (value as Record<string, unknown>)[key] !== true
    ) {
      throw new Error(`invalid_ble_${key}_ack`);
    }
  }
  function subscribe<T>(listeners: Set<(event: T) => void>, listener: (event: T) => void) {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }
  return {
    sessionId,
    status: async () => statusValue(await request("status")),
    startScan: (timeoutMs) => acknowledge("scan.start", { timeoutMs }, "started"),
    stopScan: async () => {
      await request("scan.stop");
    },
    connect: (address) => acknowledge("connect", { address }, "connected"),
    disconnect: async () => {
      await request("disconnect");
    },
    write: (dataBase64) => acknowledge("write", { dataBase64 }, "written"),
    onDevice: (listener) => subscribe(devices, listener),
    onConnection: (listener) => subscribe(connections, listener),
    onNotification: (listener) => subscribe(notifications, listener),
    onError: (listener) => subscribe(errors, listener),
    async close() {
      if (closed) {
        return;
      }
      closed = true;
      devices.clear();
      connections.clear();
      notifications.clear();
      errors.clear();
      await Hardware.end(props.extension, sessionId);
    },
  };
}
