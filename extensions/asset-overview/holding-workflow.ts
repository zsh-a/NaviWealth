import {
  HoldingDenied,
  HoldingPage,
  PERIODS,
  PRICE_PAGE_SIZE,
  refreshSupported,
  TRADE_PAGE_SIZE,
} from "./holding";

type State = Readonly<NaviExtension.State>;
type Scope = Extract<NaviExtension.Scope, { type: "feature" }>;
type Period = NaviExtension.HoldingPeriod;
const TARGETS = [
  "record",
  "edit-holding",
  "update-price",
  "bind-listing",
  "price-history",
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
  period: Period,
  trades: number,
  prices: number,
  state: State,
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "holding-detail",
      query: {
        type: "holding-detail",
        id,
        period,
        trades: { offset: trades, limit: TRADE_PAGE_SIZE },
        prices: { offset: prices, limit: PRICE_PAGE_SIZE },
      },
    },
    state: {
      ...state,
      "holding-id": id,
      "holding-period": period,
      "query-period": period,
      "trade-offset": trades,
      "price-offset": prices,
    },
  };
}
function command(id: string, target: NaviExtension.HoldingActionTarget): NaviExtension.Output {
  return { effect: { type: "command", command: { type: "holding-action", id, target } } };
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
export function holdingOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  scope: Scope,
): NaviExtension.Output {
  if (!api.can("read-portfolio") || !api.can("read-holding-details")) {
    return { views: [{ slot, view: HoldingDenied() }] };
  }
  const id = scope.params.id;
  if (typeof id !== "string" || !id) {
    throw new Error("Invalid holding route");
  }
  const same = api.state["holding-id"] === id;
  const period = same
    ? (PERIODS.find((item) => item.value === api.state["holding-period"])?.value ?? "month")
    : "month";
  const tradeAt = same ? offset(api.state["trade-offset"]) : 0;
  const priceAt =
    same && api.state["query-period"] === period ? offset(api.state["price-offset"]) : 0;
  const event = api.event;
  if (event?.type === "action") {
    const data = payload(event);
    const target = TARGETS.find((type) => event.id === `holding-${type}`);
    if (target !== undefined) {
      return command(id, { type: target });
    }
    if (event.id === "holding-refresh-prices" && refreshSupported(period)) {
      return command(id, { type: "refresh-prices", period });
    }
    if (
      /^holding-trade-\d+$/.test(event.id) &&
      typeof data.id === "string" &&
      typeof data.day === "string"
    ) {
      return command(id, { type: "open-trade", id: data.id, day: data.day });
    }
    if (event.id === "holding-trades-prev" || event.id === "holding-trades-next") {
      return query(id, period, offset(data.offset), priceAt, api.state);
    }
    if (event.id === "holding-prices-prev" || event.id === "holding-prices-next") {
      return query(id, period, tradeAt, offset(data.offset), api.state);
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "holding-detail" &&
    event.query === "holding-detail"
  ) {
    const data = event.value;
    if (
      data.holding.id !== id ||
      data.day !== api.today ||
      data.period !== period ||
      data.trades.limit !== TRADE_PAGE_SIZE ||
      data.prices.limit !== PRICE_PAGE_SIZE ||
      data.trades.offset !== tradeAt ||
      data.prices.offset !== priceAt
    ) {
      throw new Error("Unexpected holding detail response");
    }
    const nextTrade = validOffset(data.trades),
      nextPrice = validOffset(data.prices);
    if (nextTrade !== tradeAt || nextPrice !== priceAt) {
      return query(id, period, nextTrade, nextPrice, api.state);
    }
    return { views: [{ slot, view: HoldingPage({ data }) }] };
  }
  return query(id, period, tradeAt, priceAt, api.state);
}
