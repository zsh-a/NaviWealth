import { Denied, Entry, PAGE_SIZE, PERIODS, type Period } from "./common";
import { BreakdownPage, HistoryPage } from "./history";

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
function object(value: unknown): value is Record<string, NaviExtension.Json> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function periodOf(state: State, comparison: boolean): Period {
  if (comparison && state["history-period"] === "comparison") {
    return "comparison";
  }
  return (
    PERIODS.find((item) => item.value === state["history-period"])?.value ??
    (comparison ? "comparison" : "month")
  );
}
function historyOffsets(state: State, comparison: boolean) {
  const period = periodOf(state, comparison);
  const same = state["history-query-period"] === period;
  return {
    period,
    points: same ? offset(state["history-points-offset"]) : 0,
    gaps: same ? offset(state["history-gaps-offset"]) : 0,
  };
}
function queryHistory(
  state: State,
  period: Period,
  points: number,
  gaps: number,
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "history",
      query: {
        type: "asset-history",
        period,
        page: { offset: points, limit: PAGE_SIZE },
        gaps: { offset: gaps, limit: PAGE_SIZE },
      },
    },
    state: {
      ...state,
      "history-period": period,
      "history-query-period": period,
      "history-points-offset": points,
      "history-gaps-offset": gaps,
      "history-end": null,
      "breakdown-offset": 0,
    },
  };
}
function queryDetail(state: State, period: Period, end: string, at: number): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "breakdown",
      query: {
        type: "asset-history-breakdown",
        period,
        end,
        page: { offset: at, limit: PAGE_SIZE },
      },
    },
    state: { ...state, "history-end": end, "breakdown-offset": at },
  };
}
function command(target: NaviExtension.AssetHistoryAction): NaviExtension.Output {
  return { effect: { type: "command", command: { type: "asset-history-action", target } } };
}
function selected(
  history: boolean,
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  comparison: boolean,
): NaviExtension.Output {
  const { state, event } = api;
  const { period, points, gaps } = historyOffsets(state, comparison);
  const end = state["history-end"];
  if (event?.type === "action") {
    const payload = object(event.payload) ? event.payload : {};
    switch (event.id) {
      case "history-native":
        return command({ type: "native-detail", period });
      case "history-refresh":
        return command({ type: "refresh", period });
      case "history-snapshots":
        return command({ type: "snapshots" });
      case "history-points-prev":
      case "history-points-next":
        return queryHistory(state, period, offset(payload.offset), gaps);
      case "history-gaps-prev":
      case "history-gaps-next":
        return queryHistory(state, period, points, offset(payload.offset));
      case "breakdown-back":
        return queryHistory(state, period, points, gaps);
      case "breakdown-prev":
      case "breakdown-next":
        if (typeof end === "string") {
          return queryDetail(state, period, end, offset(payload.offset));
        }
        break;
    }
    if (
      (event.id === "history-breakdown" || /^history-day-\d+$/.test(event.id)) &&
      typeof payload.end === "string"
    ) {
      return queryDetail(state, period, payload.end, 0);
    }
    if (
      /^history-gap-\d+$/.test(event.id) &&
      typeof payload.currency === "string" &&
      typeof payload.from === "string" &&
      typeof payload.to === "string"
    ) {
      return command({
        type: "historical-rate",
        period,
        currency: payload.currency,
        from: payload.from,
        to: payload.to,
      });
    }
    if (
      /^breakdown-row-\d+$/.test(event.id) &&
      typeof end === "string" &&
      typeof payload.id === "string"
    ) {
      if (payload.kind === "holding") {
        return command({ type: "open-holding", period, end, id: payload.id });
      }
      if (typeof payload.day === "string") {
        return command({ type: "open-transaction", period, end, id: payload.id, day: payload.day });
      }
    }
  }
  if (history) {
    if (
      event?.type === "query-result" &&
      event.id === "history" &&
      event.query === "asset-history"
    ) {
      const data = event.value;
      if (
        data.day !== api.today ||
        data.period !== period ||
        !pageMatches(data.points, points) ||
        !pageMatches(data.gaps, gaps)
      ) {
        throw new Error("Unexpected history reply");
      }
      const at = validOffset(data.points),
        gapAt = validOffset(data.gaps);
      if (at !== points || gapAt !== gaps) {
        return queryHistory(state, period, at, gapAt);
      }
      return { views: [{ slot, view: HistoryPage({ data, comparison }) }] };
    }
    return queryHistory(state, period, points, gaps);
  }
  if (typeof end !== "string") {
    throw new Error("Missing breakdown date");
  }
  const at = offset(state["breakdown-offset"]);
  if (
    event?.type === "query-result" &&
    event.id === "breakdown" &&
    event.query === "asset-history-breakdown"
  ) {
    const data = event.value;
    if (data.to !== end || !pageMatches(data.details, at)) {
      throw new Error("Unexpected breakdown reply");
    }
    const valid = validOffset(data.details);
    if (valid !== at) {
      return queryDetail(state, period, end, valid);
    }
    return { views: [{ slot, view: BreakdownPage({ data }) }] };
  }
  return queryDetail(state, period, end, at);
}
export function historyOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (!api.can("read-asset-history")) {
    return { views: [{ slot, view: Denied() }] };
  }
  if (api.scope.type === "page") {
    if (api.event?.type === "action" && api.event.id === "open-history") {
      return {
        effect: {
          type: "command",
          command: { type: "open-page", route: "history", params: { from: "", to: "" } },
        },
      };
    }
    return { views: [{ slot, view: Entry() }] };
  }
  if (
    api.scope.type !== "feature" ||
    api.scope.route !== "history" ||
    typeof api.scope.params.from !== "string" ||
    typeof api.scope.params.to !== "string"
  ) {
    throw new Error("Unsupported history scope");
  }
  const comparison = api.scope.params.from !== "" && api.scope.params.to !== "";
  return selected(typeof api.state["history-end"] !== "string", api, slot, comparison);
}
