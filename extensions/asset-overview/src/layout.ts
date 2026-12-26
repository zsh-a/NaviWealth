import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import { computed, signal } from "nsh";
import { type Order, readOrder } from "./holdings";

// Period and layout controls can change repeatedly before SQLite acknowledges
// the first selection. Coalesce the writes without changing the visible choice.
function useAssetPreference<T extends NonNullable<NaviExtension.Json>>(
  key: string,
  scope: () => NaviExtension.Scope,
  read: (raw: NaviExtension.Json | undefined) => T,
) {
  const stored = usePreference("asset-overview", scope, key);
  const saved = computed(() => read(stored.data()));
  const local = signal<T | null>(null);
  const value = () => local() ?? saved();
  let writing = false;
  async function set(next: T, onError: (error: string) => void) {
    local.set(next);
    if (writing) {
      return;
    }
    writing = true;
    let expected = stored.data() ?? null;
    try {
      for (;;) {
        const update = value();
        await setPreference("asset-overview", scope(), key, update, expected);
        if (update === local()) {
          break;
        }
        expected = update;
      }
    } catch (error) {
      onError(String(error));
    } finally {
      writing = false;
    }
  }
  return { value, set, ready: () => stored.data() !== undefined || stored.error() !== null };
}
export function useForecastPeriod(scope: () => NaviExtension.Scope) {
  return useAssetPreference<string>("forecast-days", scope, (v) =>
    v === "7" || v === "90" ? v : "30",
  );
}
export function usePortfolioLayout(
  scope: () => NaviExtension.Scope,
  onError: (error: string) => void,
) {
  const {
    value: settings,
    ready,
    set,
  } = useAssetPreference("portfolio-layout", scope, (v) => {
    const fields = v && typeof v === "object" && !Array.isArray(v) ? v : {};
    return {
      order: readOrder(fields.order),
      currency: fields.currency === "USD" || fields.currency === "HKD" ? fields.currency : "CNY",
      section: typeof fields.section === "string" ? fields.section : "all",
      position: typeof fields.position === "number" ? Math.max(0, Math.min(1, fields.position)) : 0,
    } as { currency: NaviExtension.CurrencyCode; order: Order; section: string; position: number };
  });
  const update = (patch: Partial<ReturnType<typeof settings>>) =>
    set({ ...settings(), ...patch }, onError);
  return { settings, update, ready };
}
