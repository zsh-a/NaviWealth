import { NativePages } from "naviwealth/native";
import { type Accessor, computed } from "nsh";
import type { NaviExtension } from "./index";
import { sameSnapshot } from "./query-state";

export { sameSnapshot };

/** Keep an unchanged section stable across fresh JSON responses. */
export function section<T>(read: () => T): Accessor<T> {
  return computed(read, { equals: sameSnapshot });
}

export type PageScope = NaviExtension.Scope;
/** One-shot host input, separate from route identity so the page stays mounted. */
export interface FeatureInput {
  revision: number;
  action: "search" | "more" | "settings" | { day: string };
}

export interface NativePageProps {
  input?: FeatureInput;
  extension: string;
  scope: PageScope;
  active?: boolean;
  granted: NaviExtension.Permission[];
}

export function today(): Promise<string> {
  return NativePages.today();
}

export function useDay() {
  const clock = computed(async () => NativePages.currentDay());
  return {
    day: () => clock()?.() ?? "",
    error: () => (clock.state() === "errored" ? String(clock.error()) : null),
  };
}

/** Never expose the old scope's data while NSH retains it during a reload. */
export function observeScope<T>(
  scope: () => PageScope,
  connect: (current: PageScope) => Promise<Accessor<T>>,
) {
  const activeScope = computed(scope);
  const source = computed(async () => {
    const current = activeScope();
    return { scope: current, read: await connect(current) };
  });
  return {
    data: () => {
      const value = source();
      return source.state() === "ready" && value && value.scope === activeScope()
        ? value.read()
        : undefined;
    },
    error: () => (source.state() === "errored" ? String(source.error()) : null),
  };
}
