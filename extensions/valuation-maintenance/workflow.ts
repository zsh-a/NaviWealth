import { ChangesPage, ClosesPage, VersionsPage } from "./archives";
import {
  Denied,
  Entry,
  PAGE_SIZE,
  PERIODS,
  type Period,
  type RateCurrency,
  refreshSupported,
  type Section,
  VERSION_PAGE_SIZE,
} from "./common";
import { HistoricalRatesPage } from "./historical-rates";
import { RatesPage } from "./rates";

type State = Readonly<NaviExtension.State>;
type Scope = Extract<NaviExtension.Scope, { type: "feature" }>;
type Key = NaviExtension.ValuationCloseKey;
type Context = {
  security: string | null;
  section: Section;
  currency: RateCurrency;
  scopeKey: string;
  state: State;
};
function offset(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}
function validOffset(page: NaviExtension.Page<unknown>): number {
  return Math.min(page.offset, Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
}
function section(value: unknown): Section | null {
  return value === "rates" || value === "closes" || value === "changes" ? value : null;
}
function currency(value: unknown): RateCurrency | null {
  return value === "USD" || value === "HKD" ? value : null;
}
function object(value: unknown): value is Record<string, NaviExtension.Json> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function group(value: unknown): Key | null {
  if (
    !object(value) ||
    typeof value.market !== "string" ||
    typeof value.symbol !== "string" ||
    typeof value.day !== "string" ||
    (value.currency !== "CNY" && value.currency !== "USD" && value.currency !== "HKD")
  ) {
    return null;
  }
  return { market: value.market, symbol: value.symbol, day: value.day, currency: value.currency };
}
function sameGroup(a: Key, b: Key): boolean {
  return (
    a.market === b.market && a.symbol === b.symbol && a.day === b.day && a.currency === b.currency
  );
}
function context(scope: Scope, original: State): Context {
  const { security, currency: pair, section: initial } = scope.params;
  const start = section(initial);
  if (
    scope.route !== "valuation" ||
    typeof security !== "string" ||
    typeof pair !== "string" ||
    start === null ||
    (pair !== "" && (currency(pair) === null || start !== "rates")) ||
    (security !== "" && (pair !== "" || start === "rates"))
  ) {
    throw new Error("Invalid valuation maintenance route");
  }
  const scopeKey = JSON.stringify([security, pair, initial]);
  const state = original["scope-key"] === scopeKey ? original : {};
  const selected = section(state.section) ?? start;
  return {
    security: security || null,
    section: security !== "" && selected === "rates" ? start : selected,
    currency: currency(state.currency) ?? currency(pair) ?? "USD",
    scopeKey,
    state,
  };
}
function keep(ctx: Context, extra: State = {}): NaviExtension.State {
  return {
    ...ctx.state,
    "scope-key": ctx.scopeKey,
    section: ctx.section,
    currency: ctx.currency,
    ...extra,
  };
}
function command(target: NaviExtension.ValuationActionTarget): NaviExtension.Output {
  return { effect: { type: "command", command: { type: "valuation-action", target } } };
}
function readRates(ctx: Context): { period: Period; rates: number; affected: number } {
  const period = PERIODS.find((item) => item.value === ctx.state["rate-period"])?.value ?? "month";
  const samePair = ctx.state["rate-query-currency"] === ctx.currency;
  return {
    period,
    rates:
      samePair && ctx.state["rate-query-period"] === period ? offset(ctx.state["rate-offset"]) : 0,
    affected: samePair ? offset(ctx.state["affected-offset"]) : 0,
  };
}
function queryRates(
  ctx: Context,
  period: Period,
  rates: number,
  affected: number,
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "rates",
      query: {
        type: "valuation-rates",
        currency: ctx.currency,
        period,
        rates: { offset: rates, limit: PAGE_SIZE },
        affected: { offset: affected, limit: PAGE_SIZE },
      },
    },
    state: keep(ctx, {
      "rate-period": period,
      "rate-query-period": period,
      "rate-query-currency": ctx.currency,
      "rate-offset": rates,
      "affected-offset": affected,
    }),
  };
}
function queryGroups(ctx: Context, at: number): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "closes",
      query: {
        type: "valuation-closes",
        security: ctx.security,
        page: { offset: at, limit: PAGE_SIZE },
      },
    },
    state: keep(ctx, { "groups-offset": at, "close-group": null, "versions-offset": 0 }),
  };
}
function queryVersions(ctx: Context, key: Key, at: number): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "versions",
      query: {
        type: "valuation-close-versions",
        security: ctx.security,
        group: key,
        page: { offset: at, limit: VERSION_PAGE_SIZE },
      },
    },
    state: keep(ctx, { "close-group": key, "versions-offset": at }),
  };
}
function queryChanges(ctx: Context, at: number): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "changes",
      query: {
        type: "valuation-changes",
        security: ctx.security,
        page: { offset: at, limit: PAGE_SIZE },
      },
    },
    state: keep(ctx, { "changes-offset": at }),
  };
}
function pageMatches(page: NaviExtension.Page<unknown>, at: number, size: number): boolean {
  return page.offset === at && page.limit === size;
}
function ratesOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  ctx: Context,
): NaviExtension.Output {
  const current = readRates(ctx);
  const event = api.event;
  if (event?.type === "action") {
    const data = object(event.payload) ? event.payload : {};
    switch (event.id) {
      case "pair-usd":
      case "pair-hkd": {
        const selected = event.id === "pair-usd" ? "USD" : "HKD";
        if (selected !== ctx.currency) {
          return queryRates({ ...ctx, currency: selected }, current.period, 0, 0);
        }
        break;
      }
      case "edit-today-rate":
        return command({ type: "edit-rate", currency: ctx.currency, day: api.today });
      case "retry-rate":
        return command({ type: "retry-rate", currency: ctx.currency });
      case "refresh-rates":
        if (refreshSupported(current.period)) {
          return command({ type: "refresh-rates", currency: ctx.currency, period: current.period });
        }
        break;
      case "rates-prev":
      case "rates-next":
        return queryRates(ctx, current.period, offset(data.offset), current.affected);
      case "affected-prev":
      case "affected-next":
        return queryRates(ctx, current.period, current.rates, offset(data.offset));
      default:
        if (/^edit-rate-\d+$/.test(event.id) && typeof data.day === "string") {
          return command({ type: "edit-rate", currency: ctx.currency, day: data.day });
        }
    }
  }
  if (event?.type === "query-result" && event.id === "rates" && event.query === "valuation-rates") {
    const data = event.value;
    if (
      data.day !== api.today ||
      data.currency !== ctx.currency ||
      data.period !== current.period ||
      !pageMatches(data.rates, current.rates, PAGE_SIZE) ||
      (data.affected !== null && !pageMatches(data.affected, current.affected, PAGE_SIZE))
    ) {
      throw new Error("Unexpected valuation rates response");
    }
    const rates = validOffset(data.rates),
      affected = data.affected === null ? 0 : validOffset(data.affected);
    if (rates !== current.rates || (data.affected !== null && affected !== current.affected)) {
      return queryRates(ctx, current.period, rates, affected);
    }
    return {
      views: [{ slot, view: RatesPage({ data }) }],
      ...(data.affected === null && current.affected !== 0
        ? { state: keep(ctx, { "affected-offset": 0 }) }
        : {}),
    };
  }
  return queryRates(ctx, current.period, current.rates, current.affected);
}
function closesOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  ctx: Context,
): NaviExtension.Output {
  const key = group(ctx.state["close-group"]);
  const groups = offset(ctx.state["groups-offset"]),
    versions = offset(ctx.state["versions-offset"]);
  const event = api.event;
  if (event?.type === "action") {
    const data = object(event.payload) ? event.payload : {};
    if (event.id === "close-back") {
      return queryGroups(ctx, groups);
    }
    if (/^close-group-\d+$/.test(event.id)) {
      const selected = group(data.group);
      if (selected !== null) {
        return queryVersions(ctx, selected, 0);
      }
    }
    if (event.id === "close-groups-prev" || event.id === "close-groups-next") {
      return queryGroups(ctx, offset(data.offset));
    }
    if (
      key !== null &&
      (event.id === "close-versions-prev" || event.id === "close-versions-next")
    ) {
      return queryVersions(ctx, key, offset(data.offset));
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "closes" &&
    event.query === "valuation-closes"
  ) {
    const data = event.value;
    if (
      data.security !== ctx.security ||
      key !== null ||
      !pageMatches(data.page, groups, PAGE_SIZE)
    ) {
      throw new Error("Unexpected valuation close groups");
    }
    const at = validOffset(data.page);
    return at !== groups ? queryGroups(ctx, at) : { views: [{ slot, view: ClosesPage({ data }) }] };
  }
  if (
    event?.type === "query-result" &&
    event.id === "versions" &&
    event.query === "valuation-close-versions"
  ) {
    const data = event.value;
    if (
      data.security !== ctx.security ||
      key === null ||
      !sameGroup(key, data.group) ||
      !pageMatches(data.page, versions, VERSION_PAGE_SIZE)
    ) {
      throw new Error("Unexpected valuation close versions");
    }
    const at = validOffset(data.page);
    return at !== versions
      ? queryVersions(ctx, key, at)
      : { views: [{ slot, view: VersionsPage({ data }) }] };
  }
  return key === null ? queryGroups(ctx, groups) : queryVersions(ctx, key, versions);
}
function changesOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  ctx: Context,
): NaviExtension.Output {
  const at = offset(ctx.state["changes-offset"]);
  const event = api.event;
  if (event?.type === "action" && (event.id === "changes-prev" || event.id === "changes-next")) {
    return queryChanges(ctx, offset(object(event.payload) ? event.payload.offset : undefined));
  }
  if (
    event?.type === "query-result" &&
    event.id === "changes" &&
    event.query === "valuation-changes"
  ) {
    const data = event.value;
    if (data.security !== ctx.security || !pageMatches(data.page, at, PAGE_SIZE)) {
      throw new Error("Unexpected valuation change records");
    }
    const valid = validOffset(data.page);
    return valid !== at
      ? queryChanges(ctx, valid)
      : { views: [{ slot, view: ChangesPage({ data }) }] };
  }
  return queryChanges(ctx, at);
}
function historicalOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  scope: Scope,
): NaviExtension.Output {
  const { currency: pair, from, to } = scope.params;
  if (currency(pair) === null || typeof from !== "string" || typeof to !== "string" || from > to) {
    throw new Error("Invalid historical rate scope");
  }
  const scopeKey = JSON.stringify(["historical-rate", pair, from, to]);
  const at = api.state["scope-key"] === scopeKey ? offset(api.state["historical-rate-offset"]) : 0;
  function query(pageOffset: number): NaviExtension.Output {
    return {
      effect: {
        type: "query",
        id: "historical-rates",
        query: { type: "historical-rates", page: { offset: pageOffset, limit: PAGE_SIZE } },
      },
      state: { "scope-key": scopeKey, "historical-rate-offset": pageOffset },
    };
  }
  const event = api.event;
  if (event?.type === "action") {
    const payload = object(event.payload) ? event.payload : {};
    switch (event.id) {
      case "historical-rates-prev":
      case "historical-rates-next":
        return query(offset(payload.offset));
      case "retry-historical-rate":
        return command({ type: "retry-historical-rate" });
      case "native-detail":
        return command({ type: "native-detail" });
      default:
        if (
          /^edit-historical-rate(?:-\d+)?$/.test(event.id) &&
          typeof payload.day === "string" &&
          payload.day >= from &&
          payload.day <= to
        ) {
          return command({ type: "edit-historical-rate", day: payload.day });
        }
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "historical-rates" &&
    event.query === "historical-rates"
  ) {
    const data = event.value;
    if (
      data.currency !== pair ||
      data.from !== from ||
      data.to !== to ||
      !pageMatches(data.rates, at, PAGE_SIZE)
    ) {
      throw new Error("Unexpected historical rates response");
    }
    const valid = validOffset(data.rates);
    return valid !== at ? query(valid) : { views: [{ slot, view: HistoricalRatesPage({ data }) }] };
  }
  return query(at);
}
export function valuationOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (!api.can("read-valuation-records")) {
    return { views: [{ slot, view: Denied() }] };
  }
  if (api.scope.type === "page") {
    if (api.event?.type === "action" && api.event.id === "open-valuation") {
      return {
        effect: {
          type: "command",
          command: {
            type: "open-page",
            route: "valuation",
            params: { security: "", currency: "", section: "rates" },
          },
        },
      };
    }
    return { views: [{ slot, view: Entry() }] };
  }
  if (api.scope.type !== "feature") {
    throw new Error("Unsupported valuation scope");
  }
  if (api.scope.route === "historical-rate") {
    return historicalOutput(api, slot, api.scope);
  }
  const ctx = context(api.scope, api.state);
  if (api.event?.type === "action" && api.event.id === "native-detail") {
    return command({ type: "native-detail" });
  }
  switch (ctx.section) {
    case "rates":
      return ratesOutput(api, slot, ctx);
    case "closes":
      return closesOutput(api, slot, ctx);
    case "changes":
      return changesOutput(api, slot, ctx);
  }
}
