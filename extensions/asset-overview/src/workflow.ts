import { ALLOCATION_PAGE_SIZE, AllocationPage, slices } from "./allocation";
import {
  type HistoryPeriod,
  historyAction,
  historyFrom,
  historyPoints,
  periodFrom,
} from "./history";
import { PortfolioDenied, PortfolioPage } from "./portfolio";

const PAGE_SIZE = 8;
const ASSET_TOOLS: readonly NaviExtension.AssetTool[] = [
  "new-entry",
  "statement-import",
  "archived-accounts",
  "closed-holdings",
  "prices-and-rates",
  "asset-history",
  "asset-snapshots",
];

export function offset(value: NaviExtension.Json | undefined): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}

function portfolioQuery(accounts: number, holdings: number, debts: number): NaviExtension.Effect {
  return {
    type: "query",
    id: "portfolio",
    query: {
      type: "portfolio",
      accounts: { offset: accounts, limit: PAGE_SIZE },
      holdings: { offset: holdings, limit: PAGE_SIZE },
      debts: { offset: debts, limit: PAGE_SIZE },
    },
  };
}

function portfolioRequest(
  api: NaviExtension.API,
  accounts: number,
  holdings: number,
  debts: number,
  period: HistoryPeriod,
  dimension: NaviExtension.PortfolioAllocationDimension | null,
): NaviExtension.Output {
  const state = {
    ...api.state,
    "account-offset": accounts,
    "holding-offset": holdings,
    "debt-offset": debts,
    "hero-period": period,
    "overview-dimension": dimension,
    "hero-history": null,
    "hero-history-day": null,
  };
  return {
    effect: api.can("read-portfolio-history")
      ? {
          type: "query",
          id: "hero-history",
          query: { type: "portfolio-history", from: historyFrom(api.today, period), to: api.today },
        }
      : portfolioQuery(accounts, holdings, debts),
    state,
  };
}

export function payload(
  event: NaviExtension.Interaction | null,
): Record<string, NaviExtension.Json> | null {
  if (
    event?.type !== "action" ||
    event.payload === null ||
    typeof event.payload !== "object" ||
    Array.isArray(event.payload)
  ) {
    return null;
  }
  return event.payload;
}

export function nativeCommand(api: NaviExtension.API): NaviExtension.Command | null {
  const event = api.event;
  if (!api.can("read-portfolio") || event?.type !== "action") {
    return null;
  }
  const props = payload(event);
  if (!props) {
    return null;
  }
  if (typeof props.id === "string") {
    if (/^(account|debt|allocation-account)-\d+$/.test(event.id)) {
      return { type: "open-account", id: props.id };
    }
    if (/^(holding|allocation-holding)-\d+$/.test(event.id)) {
      return { type: "open-holding", id: props.id };
    }
  }
  const tool = ASSET_TOOLS.find((candidate) => candidate === props.tool);
  if (tool && event.id === `tool-${tool}`) {
    return { type: "open-asset-tool", tool };
  }
  return null;
}

export function validOffset(page: NaviExtension.Page<unknown>): number {
  return Math.min(page.offset, Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
}

export function portfolioOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  const event = api.event;
  if (!api.can("read-portfolio")) {
    return { views: [{ slot, view: PortfolioDenied() }] };
  }
  if (event?.type === "action" && event.id === "open-allocation") {
    return {
      effect: { type: "command", command: { type: "open-page", route: "allocation", params: {} } },
    };
  }
  if (event?.type === "action" && event.id === "retry-portfolio-quotes") {
    return { effect: { type: "command", command: { type: "retry-portfolio-quotes" } } };
  }
  const currency = payload(event)?.currency;
  if (
    event?.type === "action" &&
    (currency === "USD" || currency === "HKD") &&
    event.id === `missing-rate-${currency.toLowerCase()}`
  ) {
    return {
      effect: { type: "command", command: { type: "open-missing-portfolio-rate", currency } },
    };
  }
  const accountOffset = offset(api.state["account-offset"]);
  const holdingOffset = offset(api.state["holding-offset"]);
  const debtOffset = offset(api.state["debt-offset"]);
  const period = periodFrom(api.state["hero-period"]);
  const dim = api.state["overview-dimension"];
  const dimension = dim === "currency" || dim === "type" ? dim : null;
  if (event?.type === "action") {
    const selected = historyAction(event.id);
    if (selected !== undefined && api.can("read-portfolio-history")) {
      return portfolioRequest(api, accountOffset, holdingOffset, debtOffset, selected, dimension);
    }
    if (event.id === "overview-allocation-type" || event.id === "overview-allocation-currency") {
      return portfolioRequest(
        api,
        accountOffset,
        holdingOffset,
        debtOffset,
        period,
        event.id === "overview-allocation-type" ? "type" : "currency",
      );
    }
    if (event.id === "accounts-prev" || event.id === "accounts-next") {
      const next = offset(payload(event)?.offset);
      return portfolioRequest(api, next, holdingOffset, debtOffset, period, dimension);
    }
    if (event.id === "holdings-prev" || event.id === "holdings-next") {
      const next = offset(payload(event)?.offset);
      return portfolioRequest(api, accountOffset, next, debtOffset, period, dimension);
    }
    if (event.id === "debts-prev" || event.id === "debts-next") {
      const next = offset(payload(event)?.offset);
      return portfolioRequest(api, accountOffset, holdingOffset, next, period, dimension);
    }
  }
  if (
    event?.type === "query-result" &&
    event.query === "portfolio-history" &&
    event.id === "hero-history"
  ) {
    if (event.value.from !== historyFrom(api.today, period) || event.value.to !== api.today) {
      throw new Error("Unexpected asset history window");
    }
    return {
      effect: portfolioQuery(accountOffset, holdingOffset, debtOffset),
      state: {
        ...api.state,
        "hero-history-day": api.today,
        "hero-history": event.value.points.map((point) => ({
          day: point.day,
          minor: point.status === "complete" ? point.net_minor : null,
        })),
      },
    };
  }
  if (event?.type === "query-result" && event.query === "portfolio" && event.id === "portfolio") {
    const data = event.value;
    const accounts = validOffset(data.accounts);
    const holdings = validOffset(data.holdings);
    const debts = validOffset(data.debts);
    if (
      accounts !== data.accounts.offset ||
      holdings !== data.holdings.offset ||
      debts !== data.debts.offset
    ) {
      return {
        effect: portfolioQuery(accounts, holdings, debts),
        state: {
          ...api.state,
          "account-offset": accounts,
          "holding-offset": holdings,
          "debt-offset": debts,
        },
      };
    }
    const canHistory = api.can("read-portfolio-history");
    return {
      views: [
        {
          slot,
          view: PortfolioPage({
            data,
            history: canHistory ? historyPoints(api.state, api.today, period) : [],
            period,
            dimension,
            canHistory,
            tab: api.scope.type === "tab",
          }),
        },
      ],
    };
  }
  return portfolioRequest(api, accountOffset, holdingOffset, debtOffset, period, dimension);
}

type AllocationDimension = NaviExtension.PortfolioAllocationDimension;
function allocationQuery(
  state: Readonly<NaviExtension.State>,
  dimension: AllocationDimension,
  key: string | null,
  at: number,
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "allocation",
      query: {
        type: "portfolio-allocation",
        dimension,
        key,
        page: { offset: at, limit: ALLOCATION_PAGE_SIZE },
      },
    },
    state: {
      ...state,
      "allocation-dimension": dimension,
      "allocation-key": key,
      "allocation-offset": at,
    },
  };
}
export function allocationOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (!api.can("read-portfolio")) {
    return { views: [{ slot, view: PortfolioDenied() }] };
  }
  const dimension = api.state["allocation-dimension"] === "currency" ? "currency" : "type";
  const raw = api.state["allocation-key"];
  const key = typeof raw === "string" ? raw : null;
  const at = offset(api.state["allocation-offset"]);
  const event = api.event;
  if (event?.type === "action") {
    const data = payload(event);
    if (event.id === "allocation-type" || event.id === "allocation-currency") {
      return allocationQuery(
        api.state,
        event.id === "allocation-type" ? "type" : "currency",
        null,
        0,
      );
    }
    if (event.id === "allocation-all") {
      return allocationQuery(api.state, dimension, null, 0);
    }
    if (/^allocation-slice-\d+$/.test(event.id) && typeof data?.key === "string") {
      return allocationQuery(api.state, dimension, data.key, 0);
    }
    if (event.id === "allocation-prev" || event.id === "allocation-next") {
      return allocationQuery(api.state, dimension, key, offset(data?.offset));
    }
  }
  if (
    event?.type === "query-result" &&
    event.query === "portfolio-allocation" &&
    event.id === "allocation"
  ) {
    const data = event.value;
    if (
      data.day !== api.today ||
      data.dimension !== dimension ||
      data.key !== key ||
      (key === null) !== (data.members === null)
    ) {
      throw new Error("Unexpected allocation view");
    }
    if (key !== null && !slices(data.allocation, dimension).some((slice) => slice.key === key)) {
      return allocationQuery(api.state, dimension, null, 0);
    }
    if (data.members !== null) {
      if (data.members.offset !== at || data.members.limit !== ALLOCATION_PAGE_SIZE) {
        throw new Error("Unexpected allocation members page");
      }
      const next = validOffset(data.members);
      if (next !== at) {
        return allocationQuery(api.state, dimension, key, next);
      }
    }
    return { views: [{ slot, view: AllocationPage({ data }) }] };
  }
  return allocationQuery(api.state, dimension, key, at);
}
