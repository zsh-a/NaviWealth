import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import { computed, signal } from "nsh";
import { type Order, readOrder } from "./holdings";
export function usePortfolioLayout(
  scope: () => NaviExtension.Scope,
  onError: (error: string) => void,
) {
  const layout = usePreference("asset-overview", scope, "portfolio-layout");
  const saved = computed(() => {
    const v = layout.data();
    const fields = v && typeof v === "object" && !Array.isArray(v) ? v : {};
    return {
      order: readOrder(fields.order),
      currency: fields.currency === "USD" || fields.currency === "HKD" ? fields.currency : "CNY",
      section: typeof fields.section === "string" ? fields.section : "all",
      position: typeof fields.position === "number" ? Math.max(0, Math.min(1, fields.position)) : 0,
    } as { currency: NaviExtension.CurrencyCode; order: Order; section: string; position: number };
  });
  const local = signal<ReturnType<typeof saved> | null>(null);
  const settings = () => local() ?? saved();
  let writing = false;
  async function update(patch: Partial<ReturnType<typeof saved>>) {
    local.set({ ...settings(), ...patch });
    if (writing) {
      return;
    }
    writing = true;
    let expected = layout.data() ?? null;
    try {
      // Coalesce changes while the previous native write is in flight.
      for (;;) {
        const next = settings();
        await setPreference("asset-overview", scope(), "portfolio-layout", next, expected);
        if (next === local()) {
          break;
        }
        expected = next;
      }
    } catch (error) {
      onError(String(error));
    } finally {
      writing = false;
    }
  }
  return { settings, update, ready: () => layout.data() !== undefined || layout.error() !== null };
}
