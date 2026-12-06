import { Denied, Entry, PAGE_SIZE, PERIODS, type Period } from "./common";
import { DetailPage } from "./detail";
import { HistoryPage } from "./history";

type State = Readonly<NaviExtension.State>;

function offset(value: unknown): number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 0xffffffff
    ? value
    : 0;
}

function validOffset(page: NaviExtension.Page<unknown>): number {
  return Math.min(page.offset, Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
}

function pageMatches(page: NaviExtension.Page<unknown>, at: number): boolean {
  return page.offset === at && page.limit === PAGE_SIZE;
}

function snapshotId(value: unknown): string | null {
  return typeof value === "string" &&
    /^[1-9]\d{0,18}$/.test(value) &&
    BigInt(value) <= 9223372036854775807n
    ? value
    : null;
}

function object(value: unknown): value is Record<string, NaviExtension.Json> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function historyOffsets(state: State): { period: Period; at: number; gaps: number } {
  const period = PERIODS.find(({ value }) => value === state["snapshot-period"])?.value ?? "month";
  const samePeriod = state["query-period"] === period;
  return {
    period,
    at: samePeriod ? offset(state["snapshot-offset"]) : 0,
    gaps: samePeriod ? offset(state["gap-offset"]) : 0,
  };
}

function queryHistory(
  state: State,
  period: Period,
  at: number,
  gaps: number,
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "history",
      query: {
        type: "snapshot-history",
        period,
        page: { offset: at, limit: PAGE_SIZE },
        gaps: { offset: gaps, limit: PAGE_SIZE },
      },
    },
    state: {
      ...state,
      "snapshot-period": period,
      "query-period": period,
      "snapshot-offset": at,
      "gap-offset": gaps,
      "selected-snapshot": null,
      "balance-offset": 0,
      "holding-offset": 0,
    },
  };
}

function queryDetail(
  state: State,
  id: string,
  balances: number,
  holdings: number,
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "detail",
      query: {
        type: "snapshot-detail",
        id,
        balances: { offset: balances, limit: PAGE_SIZE },
        holdings: { offset: holdings, limit: PAGE_SIZE },
      },
    },
    state: {
      ...state,
      "selected-snapshot": id,
      "balance-offset": balances,
      "holding-offset": holdings,
    },
  };
}

function historyOutput(api: NaviExtension.API, slot: NaviExtension.Slot): NaviExtension.Output {
  const { state, event } = api;
  const { period, at, gaps } = historyOffsets(state);
  if (event?.type === "action") {
    const payload = object(event.payload) ? event.payload : {};
    if (event.id === "snapshots-prev" || event.id === "snapshots-next") {
      return queryHistory(state, period, offset(payload.offset), gaps);
    }
    if (event.id === "gaps-prev" || event.id === "gaps-next") {
      return queryHistory(state, period, at, offset(payload.offset));
    }
    if (/^snapshot-\d+$/.test(event.id)) {
      const id = snapshotId(payload.id);
      if (id !== null) {
        return queryDetail(state, id, 0, 0);
      }
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "history" &&
    event.query === "snapshot-history"
  ) {
    const data = event.value;
    if (
      data.day !== api.today ||
      data.period !== period ||
      !pageMatches(data.page, at) ||
      !pageMatches(data.gaps, gaps)
    ) {
      throw new Error("Unexpected snapshot history response");
    }
    const validAt = validOffset(data.page);
    const validGaps = validOffset(data.gaps);
    if (validAt !== at || validGaps !== gaps) {
      return queryHistory(state, period, validAt, validGaps);
    }
    return { views: [{ slot, view: HistoryPage({ data }) }] };
  }
  return queryHistory(state, period, at, gaps);
}

function detailOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  id: string,
): NaviExtension.Output {
  const { state, event } = api;
  const balances = offset(state["balance-offset"]);
  const holdings = offset(state["holding-offset"]);
  if (event?.type === "action") {
    const payload = object(event.payload) ? event.payload : {};
    switch (event.id) {
      case "snapshot-back": {
        const { period, at, gaps } = historyOffsets(state);
        return queryHistory(state, period, at, gaps);
      }
      case "balances-prev":
      case "balances-next":
        return queryDetail(state, id, offset(payload.offset), holdings);
      case "holdings-prev":
      case "holdings-next":
        return queryDetail(state, id, balances, offset(payload.offset));
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "detail" &&
    event.query === "snapshot-detail"
  ) {
    const data = event.value;
    if (
      data.summary.id !== id ||
      !pageMatches(data.balances, balances) ||
      !pageMatches(data.holdings, holdings)
    ) {
      throw new Error("Unexpected snapshot detail response");
    }
    const validBalances = validOffset(data.balances);
    const validHoldings = validOffset(data.holdings);
    if (validBalances !== balances || validHoldings !== holdings) {
      return queryDetail(state, id, validBalances, validHoldings);
    }
    return { views: [{ slot, view: DetailPage({ data }) }] };
  }
  return queryDetail(state, id, balances, holdings);
}

export function snapshotOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (!api.can("read-valuation-snapshots")) {
    return { views: [{ slot, view: Denied() }] };
  }
  if (api.scope.type === "page") {
    if (api.event?.type === "action" && api.event.id === "open-snapshots") {
      return {
        effect: { type: "command", command: { type: "open-page", route: "snapshots", params: {} } },
      };
    }
    return { views: [{ slot, view: Entry() }] };
  }
  if (
    api.scope.type !== "feature" ||
    api.scope.route !== "snapshots" ||
    Object.keys(api.scope.params).length !== 0
  ) {
    throw new Error("Unsupported snapshot scope");
  }
  if (api.event?.type === "action" && api.event.id === "native-detail") {
    return { effect: { type: "command", command: { type: "open-native-snapshots" } } };
  }
  const selected = snapshotId(api.state["selected-snapshot"]);
  return selected === null ? historyOutput(api, slot) : detailOutput(api, slot, selected);
}
