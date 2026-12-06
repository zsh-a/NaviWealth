import { shiftDay } from "../../sdk/dates";
import { type BudgetForm, SpendingDenied, SpendingPage } from "./views";

// This feature requests ledger aggregates on demand. It neither reconstructs
// account totals from a partial snapshot nor writes a budget to the ledger.
type SpendingPeriod = "month" | "week";

function requestSpending(today: string, period: SpendingPeriod): NaviExtension.Effect {
  const from = period === "month" ? `${today.slice(0, 7)}-01` : shiftDay(today, -6);
  return { type: "query", id: period, query: { type: "spending", from, to: today } };
}

function spendingReply(
  event: NaviExtension.Interaction | null,
): NaviExtension.SpendingSummary | null {
  if (
    event?.type !== "query-result" ||
    event.query !== "spending" ||
    (event.id !== "month" && event.id !== "week")
  ) {
    return null;
  }
  // The host query owns this response; money never becomes a JS number.
  return event.value;
}

function budgetForm(api: NaviExtension.API): BudgetForm {
  const saved = api.state["budget-yuan"];
  let yuan: number | null = null;
  if (saved === undefined) {
    yuan = 3000;
  } else if (
    typeof saved === "number" &&
    Number.isSafeInteger(saved) &&
    saved >= 100 &&
    saved <= 100000 &&
    saved % 100 === 0
  ) {
    yuan = saved;
  }
  return { allowed: api.can("propose-records"), yuan };
}

function page(api: NaviExtension.API, slot: NaviExtension.Slot): NaviExtension.Output {
  const event = api.event;
  const form = budgetForm(api);
  if (
    event?.type === "action" &&
    event.id === "propose-budget" &&
    form.allowed &&
    form.yuan !== null
  ) {
    return {
      effect: {
        type: "command",
        command: {
          type: "propose-records",
          records: [{ kind: "budget", day: api.today, budget: { monthly: `${form.yuan}.00` } }],
        },
      },
    };
  }
  if (!api.can("read-finance")) {
    return { views: [{ slot, view: SpendingDenied(form) }] };
  }
  const data = spendingReply(event);
  if (data) {
    return { views: [{ slot, view: SpendingPage(data, form) }] };
  }
  const selected =
    event?.type === "action" && (event.id === "week" || event.id === "month") ? event.id : null;
  const period = selected ?? (api.state.period === "week" ? "week" : "month");
  const effect = requestSpending(api.today, period);
  if (selected === null) {
    return { effect };
  }
  // Stage the owner's transient selection after a fresh query completes.
  // The proposed budget amount remains in this view's private state.
  return { effect, state: { ...api.state, period } };
}

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  return page(request.api, request.slot);
}
