import { type FinanceKind, financeKind } from "./selection";

type Target = NaviExtension.ReviewFinanceTarget;
type TxnKind = NaviExtension.ReviewFinanceTransactionKind;

export function transactionKind(kind: FinanceKind): TxnKind | null {
  return kind === "income-records" ||
    kind === "spending-records" ||
    kind === "openings" ||
    kind === "adjustments"
    ? kind
    : null;
}

export function breakdownAction(id: string): FinanceKind | null {
  return id === "net-income-records"
    ? "income-records"
    : id.startsWith("open-")
      ? financeKind(id.slice(5))
      : null;
}

export function utilityTarget(id: string): Target | null {
  switch (id) {
    case "open-budget":
      return { type: "budget" };
    case "open-spending":
      return { type: "spending" };
    case "open-trend":
      return { type: "trend" };
    case "open-fx-hkd":
      return { type: "exchange-rate", currency: "HKD" };
    case "open-fx-usd":
      return { type: "exchange-rate", currency: "USD" };
    default:
      return null;
  }
}

/** The host supplies payloads only from the currently accepted view tree. */
export function payload(event: {
  payload?: NaviExtension.Json;
}): Record<string, NaviExtension.Json> {
  const value = event.payload;
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : {};
}
