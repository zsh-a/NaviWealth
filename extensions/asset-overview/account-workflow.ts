import { ACCOUNT_PAGE_SIZE, AccountDenied, AccountPage } from "./account";

type State = Readonly<NaviExtension.State>;
type FeatureScope = Extract<NaviExtension.Scope, { type: "feature" }>;
const TARGETS = [
  "check-balance",
  "backfill-opening",
  "edit-account",
  "record",
  "native-detail",
] as const;
function offset(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}
function validOffset(page: NaviExtension.Page<unknown>): number {
  return Math.min(page.offset, Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
}
function query(
  id: string,
  transactions: number,
  checks: number,
  state: State,
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "account-detail",
      query: {
        type: "account-detail",
        id,
        transactions: { offset: transactions, limit: ACCOUNT_PAGE_SIZE },
        checks: { offset: checks, limit: ACCOUNT_PAGE_SIZE },
      },
    },
    state: {
      ...state,
      "account-id": id,
      "transaction-offset": transactions,
      "check-offset": checks,
    },
  };
}
function command(id: string, target: NaviExtension.AccountActionTarget): NaviExtension.Output {
  return { effect: { type: "command", command: { type: "account-action", id, target } } };
}
function payload(
  event: Extract<NaviExtension.Interaction, { type: "action" }>,
): Record<string, NaviExtension.Json> {
  return typeof event.payload === "object" &&
    event.payload !== null &&
    !Array.isArray(event.payload)
    ? event.payload
    : {};
}
export function accountOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  scope: FeatureScope,
): NaviExtension.Output {
  if (!api.can("read-portfolio") || !api.can("read-account-details")) {
    return { views: [{ slot, view: AccountDenied() }] };
  }
  const id = scope.params.id;
  if (typeof id !== "string" || !id) {
    throw new Error("Invalid account route");
  }
  const sameAccount = api.state["account-id"] === id;
  const tx = sameAccount ? offset(api.state["transaction-offset"]) : 0;
  const checks = sameAccount ? offset(api.state["check-offset"]) : 0;
  const event = api.event;
  if (event?.type === "action") {
    const data = payload(event);
    const target = TARGETS.find((type) => event.id === `account-${type}`);
    if (target !== undefined) {
      return command(id, { type: target });
    }
    if (
      (/^account-transaction-\d+$/.test(event.id) ||
        /^account-check-correction-\d+$/.test(event.id)) &&
      typeof data.id === "string" &&
      typeof data.day === "string"
    ) {
      return command(id, { type: "open-transaction", id: data.id, day: data.day });
    }
    if (event.id === "account-transactions-prev" || event.id === "account-transactions-next") {
      return query(id, offset(data.offset), checks, api.state);
    }
    if (event.id === "account-checks-prev" || event.id === "account-checks-next") {
      return query(id, tx, offset(data.offset), api.state);
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "account-detail" &&
    event.query === "account-detail"
  ) {
    const data = event.value;
    if (
      data.account.id !== id ||
      data.day !== api.today ||
      data.transactions.offset !== tx ||
      data.checks.offset !== checks ||
      data.transactions.limit !== ACCOUNT_PAGE_SIZE ||
      data.checks.limit !== ACCOUNT_PAGE_SIZE
    ) {
      throw new Error("Unexpected account detail response");
    }
    const txAt = validOffset(data.transactions),
      checkAt = validOffset(data.checks);
    if (txAt !== tx || checkAt !== checks) {
      return query(id, txAt, checkAt, api.state);
    }
    return { views: [{ slot, view: AccountPage({ data }) }] };
  }
  return query(id, tx, checks, api.state);
}
