import { shiftDay } from "../sdk/dates";
import { HISTORY_PAGE_SIZE, HistoryDenied, HistoryPage } from "./history";
import { PortfolioDenied, PortfolioPage } from "./portfolio";

type Period = "week" | "month" | "quarter";
const PAGE_SIZE = 8;
const ASSET_TOOLS: readonly NaviExtension.AssetTool[] = [
  "statement-import",
  "archived-accounts",
  "closed-holdings",
  "prices-and-rates",
  "asset-history",
  "asset-snapshots",
];

function offset(value: NaviExtension.Json | undefined): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}

function portfolioQuery(accounts: number, holdings: number): NaviExtension.Effect {
  return {
    type: "query",
    id: "portfolio",
    query: {
      type: "portfolio",
      accounts: { offset: accounts, limit: PAGE_SIZE },
      holdings: { offset: holdings, limit: PAGE_SIZE },
    },
  };
}

function payload(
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
    if (/^account-\d+$/.test(event.id)) {
      return { type: "open-account", id: props.id };
    }
    if (/^holding-\d+$/.test(event.id)) {
      return { type: "open-holding", id: props.id };
    }
  }
  const tool = ASSET_TOOLS.find((candidate) => candidate === props.tool);
  if (tool && event.id === `tool-${tool}`) {
    return { type: "open-asset-tool", tool };
  }
  return null;
}

function historyQuery(today: string, period: Period): NaviExtension.Effect {
  const days = period === "week" ? 7 : period === "quarter" ? 90 : 30;
  return {
    type: "query",
    id: "history",
    query: { type: "portfolio-history", from: shiftDay(today, 1 - days), to: today },
  };
}

export function historyOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  const event = api.event;
  if (!api.can("read-portfolio-history")) {
    return { views: [{ slot, view: HistoryDenied() }] };
  }
  let period: Period =
    api.state["history-period"] === "week"
      ? "week"
      : api.state["history-period"] === "quarter"
        ? "quarter"
        : "month";
  if (event?.type === "action") {
    if (
      event.id === "history-week" ||
      event.id === "history-month" ||
      event.id === "history-quarter"
    ) {
      period =
        event.id === "history-week" ? "week" : event.id === "history-quarter" ? "quarter" : "month";
      return {
        effect: historyQuery(api.today, period),
        state: { ...api.state, "history-period": period, "history-offset": 0 },
      };
    }
    if (event.id === "history-newer" || event.id === "history-older") {
      return {
        effect: historyQuery(api.today, period),
        state: { ...api.state, "history-offset": offset(payload(event)?.offset) },
      };
    }
  }
  if (
    event?.type === "query-result" &&
    event.query === "portfolio-history" &&
    event.id === "history"
  ) {
    const data = event.value;
    const detailOffset = Math.min(
      offset(api.state["history-offset"]),
      Math.max(0, Math.floor((data.points.length - 1) / HISTORY_PAGE_SIZE) * HISTORY_PAGE_SIZE),
    );
    return {
      views: [
        {
          slot,
          view: HistoryPage({ data, detailOffset, canReadPortfolio: api.can("read-portfolio") }),
        },
      ],
    };
  }
  return { effect: historyQuery(api.today, period) };
}

function validOffset(page: NaviExtension.Page<unknown>): number {
  return Math.min(page.offset, Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
}

export function portfolioOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  const event = api.event;
  if (event?.type === "action" && event.id === "open-history") {
    return {
      effect: { type: "command", command: { type: "open-page", route: "history", params: {} } },
    };
  }
  if (!api.can("read-portfolio")) {
    return { views: [{ slot, view: PortfolioDenied() }] };
  }
  const accountOffset = offset(api.state["account-offset"]);
  const holdingOffset = offset(api.state["holding-offset"]);
  if (event?.type === "action") {
    if (event.id === "accounts-prev" || event.id === "accounts-next") {
      const next = offset(payload(event)?.offset);
      return {
        effect: portfolioQuery(next, holdingOffset),
        state: { ...api.state, "account-offset": next },
      };
    }
    if (event.id === "holdings-prev" || event.id === "holdings-next") {
      const next = offset(payload(event)?.offset);
      return {
        effect: portfolioQuery(accountOffset, next),
        state: { ...api.state, "holding-offset": next },
      };
    }
  }
  if (event?.type === "query-result" && event.query === "portfolio" && event.id === "portfolio") {
    const data = event.value;
    const accounts = validOffset(data.accounts);
    const holdings = validOffset(data.holdings);
    if (accounts !== data.accounts.offset || holdings !== data.holdings.offset) {
      return {
        effect: portfolioQuery(accounts, holdings),
        state: { ...api.state, "account-offset": accounts, "holding-offset": holdings },
      };
    }
    return { views: [{ slot, view: PortfolioPage({ data }) }] };
  }
  return { effect: portfolioQuery(accountOffset, holdingOffset) };
}
