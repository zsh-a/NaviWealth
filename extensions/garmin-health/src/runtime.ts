import { NativePages } from "naviwealth/native";
import { command } from "naviwealth-sdk/commands";
import { useQuery } from "naviwealth-sdk/queries";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { signal } from "nsh";
import type { Range } from "./observations";

export function canRead(props: NativePageProps) {
  return props.granted.includes("read-health-series");
}
export function canConnect(props: NativePageProps) {
  return props.granted.includes("run-integration");
}
export function canManage(props: NativePageProps) {
  return canConnect(props) && props.granted.includes("write-health-observations");
}

export function useGarminStatus(props: NativePageProps) {
  return useQuery<NaviExtension.IntegrationStatus>(
    props.extension,
    () => props.scope,
    () => (canConnect(props) ? { type: "integration-status" } : null),
    () => props.active !== false,
  );
}

export function useHealth(props: NativePageProps, range: () => Range | null, retain = false) {
  return useQuery<NaviExtension.HealthSummary>(
    props.extension,
    () => props.scope,
    () => {
      const requested = range();
      return canRead(props) && requested ? { type: "health", ...requested } : null;
    },
    () => props.active !== false,
    retain ? () => "garmin-trend" : undefined,
  );
}

export function useGarminActions(props: NativePageProps) {
  const error = signal<string | null>(null);
  const pending = signal(false);
  function perform(action: () => Promise<unknown>) {
    if (pending()) {
      return;
    }
    error.set(null);
    pending.set(true);
    void action()
      .catch((problem: unknown) => error.set(String(problem)))
      .finally(() => pending.set(false));
  }
  function run(intent: NaviExtension.Command) {
    perform(() => command(props.extension, props.scope, intent));
  }
  return {
    error,
    pending,
    run,
    openDay: (day: string) => run({ type: "open-page", route: "day", params: { day } }),
    openDashboard: () => perform(() => NativePages.openExtension(props.extension)),
  };
}
export type Actions = ReturnType<typeof useGarminActions>;
