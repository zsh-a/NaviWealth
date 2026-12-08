import { Hardware } from "naviwealth/native";
import { host } from "nsh";

interface Request {
  operation: string;
  input: Record<string, unknown>;
}

const timeouts = {
  status: 15_000,
  "scan.start": 60_000,
  "scan.stop": 15_000,
  connect: 60_000,
  disconnect: 15_000,
  write: 15_000,
} as const;

let installed = false;

/** Register the trusted application bridge once, before rendering extensions.
 * No platform transport token is passed into extension modules.
 */
export function installBleTransport() {
  if (installed) return;
  installed = true;

  const registration: Promise<string> = Hardware.installTransport(
    async (value: unknown): Promise<unknown> => {
      const { operation, input } = value as Request;
      if (!Object.hasOwn(timeouts, operation)) throw new Error("invalid Bluetooth operation");
      if (!host.available()) {
        if (operation === "status") return { available: false, enabled: false };
        throw new Error("bluetooth_unavailable");
      }
      const token = await registration;
      await binding;
      return host.call(
        `ble.${operation}`,
        { ...input, transportToken: token },
        { timeout: timeouts[operation as keyof typeof timeouts] },
      );
    },
  );
  const binding = registration.then(async (transportToken) => {
    if (!host.available()) return;
    const reply = await host.call<{ bound: boolean }>("ble.bind", {
      transportToken,
    });
    if (!reply?.bound) throw new Error("Bluetooth transport unavailable");
  });
  void binding.catch(() => {});
  for (const type of ["device", "connection", "notification", "error"]) {
    host.on<unknown>(`ble.${type}`, (event) => {
      if (typeof event !== "object" || event === null || Array.isArray(event)) return;
      void registration
        .then((token) => Hardware.receiveEvent(token, { ...event, type }))
        .catch(() => {});
    });
  }
}
