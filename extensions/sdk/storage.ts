import { NativePages } from "naviwealth/native";
import { type Accessor, computed } from "nsh";
import type { NaviExtension } from "./index";
import { observeScope, type PageScope } from "./runtime";
export type NativeData = NaviExtension.Inputs & {
  scope: NaviExtension.Scope;
  permissions: NaviExtension.Permission[];
  /** readSuggestions only, with read-portfolio. Missing balances are unknown. */
  funding?: {
    id: string;
    currency: NaviExtension.CurrencyCode;
    balance_minor: string;
    checked_day: string;
  }[];
};

export function useExtensionData(extension: string, scope: () => PageScope) {
  const source = observeScope(
    scope,
    (current) =>
      NativePages.data(extension, current) as Promise<
        Accessor<{ data?: NativeData; error?: string }>
      >,
  );
  return {
    data: computed(() => source.data()?.data),
    error: computed(() => source.error() ?? source.data()?.error ?? null),
  };
}

/** Missing keys are null; undefined means that the current scope has not loaded. */
export function usePreference(extension: string, scope: () => PageScope, key: string) {
  const source = observeScope(
    scope,
    (current) =>
      NativePages.preference(extension, current, key) as Promise<
        Accessor<{ data?: NaviExtension.Json; error?: string }>
      >,
  );
  return {
    data: computed(() => source.data()?.data),
    error: computed(() => source.error() ?? source.data()?.error ?? null),
  };
}

export async function setPreference(
  extension: string,
  scope: PageScope,
  key: string,
  value: NaviExtension.Json,
  expected: NaviExtension.Json | null,
): Promise<void> {
  await NativePages.setPreference(extension, scope, key, value, expected);
}
