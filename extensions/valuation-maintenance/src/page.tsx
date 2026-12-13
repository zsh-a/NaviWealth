import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, object, QueryView, useCommand } from "naviwealth-sdk/assets/page-tools";
import { Caption, Stack } from "naviwealth-sdk/assets/ui";
import { useInfiniteQuery, useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { InfiniteContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { batch, signal, untracked, View } from "nsh";
import type { ListRef, ViewRef } from "nsh/types";
import { ChangesPage, ClosesPage, VersionsPage } from "./archives";
import {
  type AffectedItem,
  closeKey,
  Entry,
  PAGE_SIZE,
  PERIODS,
  type Period,
  type RateCurrency,
  refreshSupported,
  type Section,
  Sections,
  VERSION_PAGE_SIZE,
} from "./common";
import { Explorer, type PriceWindow } from "./explorer";
import { HistoricalRatesPage } from "./historical-rates";
import { tr } from "./i18n";
import { RatesPage } from "./rates";
import { Securities } from "./securities";

const EXT = "valuation-maintenance";
function Historical(props: AssetPageProps): JSX.Element {
  const native = useCommand(EXT, props);
  const query = useInfiniteQuery<NaviExtension.HistoricalRatesResult, NaviExtension.ValuationRate>(
    EXT,
    () => props.scope,
    (page) => ({ type: "historical-rates", page }),
    () => props.active !== false,
    PAGE_SIZE,
    (data) => data.rates,
  );
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    if (!query.first()) {
      return;
    }
    if (name === "retry-historical-rate") {
      native.run({ type: "valuation-action", target: { type: "retry-historical-rate" } });
    } else if (/^edit-historical-rate(?:-\d+)?$/.test(name) && typeof data.day === "string") {
      native.run({
        type: "valuation-action",
        target: { type: "edit-historical-rate", day: data.day },
      });
    }
  }
  return actionOwner(props, native.error, action, () => (
    <InfiniteContent
      query={query}
      render={(data) => <HistoricalRatesPage data={data()} resource={query} />}
    />
  ));
}
function group(value: unknown): NaviExtension.ValuationCloseKey | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return null;
  }
  const data = value as Record<string, unknown>;
  if (
    typeof data.market !== "string" ||
    typeof data.symbol !== "string" ||
    typeof data.day !== "string" ||
    (data.currency !== "CNY" && data.currency !== "USD" && data.currency !== "HKD")
  ) {
    return null;
  }
  return { market: data.market, symbol: data.symbol, day: data.day, currency: data.currency };
}
function Maintenance(props: AssetPageProps) {
  // The shell keys instances by immutable scope; only active can change here.
  const scope = untracked(() => props.scope);
  if (scope.type !== "feature") {
    throw new Error("Invalid valuation route");
  }
  const security =
    typeof scope.params.security === "string" && scope.params.security !== ""
      ? scope.params.security
      : null;
  const start = scope.params.section;
  const focus = signal<PriceWindow>({
    period: PERIODS.find((p) => p.value === scope.params.period)?.value ?? "month",
    cursor:
      typeof scope.params.cursor === "string" && scope.params.cursor ? scope.params.cursor : null,
    span: 0,
    ...(scope.params.cursor ? { mode: "line" as const } : {}),
  });
  const section = signal<Section>(
    security !== null ? "prices" : start === "closes" || start === "changes" ? start : "rates",
  );
  const currency = signal<RateCurrency>(scope.params.currency === "HKD" ? "HKD" : "USD"),
    period = signal<Period>("month"),
    selectedGroup = signal<NaviExtension.ValuationCloseKey | null>(null);
  const native = useCommand(EXT, props);
  const enabled = () => props.active !== false;
  // A fixed first-page query owns the chart and its retained presentation.
  // Both independent lists start with that same request, sharing the native
  // cached result without driving the chart from whichever list appends last.
  const firstPage: NaviExtension.PageRequest = { offset: 0, limit: PAGE_SIZE };
  const rateRequest = (rates: NaviExtension.PageRequest, affected: NaviExtension.PageRequest) =>
    section() === "rates"
      ? ({
          type: "valuation-rates",
          currency: currency(),
          period: period(),
          rates,
          affected,
        } as const)
      : null;
  const rateSummary = useQuery<NaviExtension.ValuationRatesResult>(
    EXT,
    () => props.scope,
    () => rateRequest(firstPage, firstPage),
    enabled,
    () => "rate-collection",
  );
  const rateQuery = useInfiniteQuery<
    NaviExtension.ValuationRatesResult,
    NaviExtension.ValuationRate
  >(
    EXT,
    () => props.scope,
    (page) => rateRequest(page, firstPage),
    enabled,
    PAGE_SIZE,
    (data) => data.rates,
  );
  const affectedQuery = useInfiniteQuery<NaviExtension.ValuationRatesResult, AffectedItem>(
    EXT,
    () => props.scope,
    (page) => rateRequest(firstPage, page),
    enabled,
    PAGE_SIZE,
    (data) => data.affected,
  );
  const securities = useInfiniteQuery<
    NaviExtension.ValuationSecuritiesResult,
    NaviExtension.ValuationInstrument
  >(
    EXT,
    () => props.scope,
    (page) =>
      section() === "prices" && security === null ? { type: "valuation-securities", page } : null,
    enabled,
    PAGE_SIZE,
    (data) => data.page,
  );
  const closeQuery = useInfiniteQuery<
    NaviExtension.ValuationClosesResult,
    NaviExtension.ValuationCloseGroup
  >(
    EXT,
    () => props.scope,
    (page) => (section() === "closes" ? { type: "valuation-closes", security, page } : null),
    () => enabled() && selectedGroup() === null,
    PAGE_SIZE,
    (data) => data.page,
  );
  const versionQuery = useInfiniteQuery<
    NaviExtension.ValuationCloseVersionsResult,
    NaviExtension.ValuationBar
  >(
    EXT,
    () => props.scope,
    (page) => {
      const group = selectedGroup();
      return group !== null ? { type: "valuation-close-versions", security, group, page } : null;
    },
    enabled,
    VERSION_PAGE_SIZE,
    (data) => data.page,
  );
  const changeQuery = useInfiniteQuery<
    NaviExtension.ValuationChangesResult,
    NaviExtension.ValuationChange
  >(
    EXT,
    () => props.scope,
    (page) => (section() === "changes" ? { type: "valuation-changes", security, page } : null),
    enabled,
    PAGE_SIZE,
    (data) => data.page,
  );
  function openVersions(key: NaviExtension.ValuationCloseKey) {
    selectedGroup.set(key);
    pageTop?.reveal({ vertical: "start", animated: false });
  }
  let pageTop: ViewRef | undefined;
  let restoreGroup: NaviExtension.ValuationCloseKey | null = null;
  function restoreClosePosition(list: ListRef) {
    if (restoreGroup === null) {
      return;
    }
    const key = closeKey(restoreGroup);
    const index = closeQuery.items().findIndex((row) => closeKey(row.key) === key);
    restoreGroup = null;
    if (index >= 0) {
      list.scrollToIndex({ index, animated: false, viewPosition: 0.5 });
    }
  }
  function run(target: NaviExtension.ValuationActionTarget) {
    native.run({ type: "valuation-action", target });
  }
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    // View controls are independent of results; object and date-bound actions
    // require the current selection, never a previous currency/period chart.
    if (
      !["section", "archive-section", "rate-period", "pair-usd", "pair-hkd", "close-back"].includes(
        name,
      ) &&
      !(section() === "rates"
        ? rateSummary.data()
        : section() === "changes"
          ? changeQuery.first()
          : selectedGroup() === null
            ? closeQuery.first()
            : versionQuery.first())
    ) {
      return;
    }
    switch (name) {
      case "section":
      case "archive-section":
        if (payload === "archive") {
          payload = start === "changes" ? "changes" : "closes";
        }
        if (
          payload === "prices" ||
          payload === "closes" ||
          payload === "changes" ||
          (payload === "rates" && security === null)
        ) {
          batch(() => {
            section.set(payload as Section);
            selectedGroup.set(null);
            restoreGroup = null;
          });
        }
        return;
      case "rate-period": {
        const next = PERIODS.find((item) => item.value === payload)?.value;
        if (next) {
          period.set(next);
        }
        return;
      }
      case "pair-usd":
      case "pair-hkd":
        if (currency() === (name === "pair-usd" ? "USD" : "HKD")) {
          return;
        }
        currency.set(name === "pair-usd" ? "USD" : "HKD");
        return;
      case "edit-today-rate": {
        const day = rateSummary.data()?.day;
        if (day) {
          run({ type: "edit-rate", currency: currency(), day });
        }
        return;
      }
      case "retry-rate":
        run({ type: "retry-rate", currency: currency() });
        return;
      case "refresh-rates":
        if (refreshSupported(period())) {
          run({ type: "refresh-rates", currency: currency(), period: period() });
        }
        return;
      case "close-back":
        selectedGroup.set(null);
        return;
    }
    if (/^edit-rate-\d+$/.test(name) && typeof data.day === "string") {
      run({ type: "edit-rate", currency: currency(), day: data.day });
    } else if (/^close-group-\d+$/.test(name)) {
      const key = group(data.group);
      if (key) {
        restoreGroup = key;
        selectedGroup.set(key);
        pageTop?.reveal({ vertical: "start", animated: false });
      }
    }
  }
  return actionOwner(props, native.error, action, () => (
    <Stack gap={20}>
      <View
        ref={(node) => {
          pageTop = node;
        }}
      >
        <Sections security={security} section={section()} />
      </View>
      <If when={section() === "prices" && selectedGroup() === null}>
        {security === null ? (
          <InfiniteContent
            query={securities}
            render={() => (
              <Securities
                resource={securities}
                open={(id) =>
                  native.run({
                    type: "open-page",
                    route: "valuation",
                    params: {
                      security: id,
                      currency: "",
                      section: "closes",
                      period: "",
                      cursor: "",
                    },
                  })
                }
              />
            )}
          />
        ) : (
          <Explorer
            id={security}
            scope={props.scope}
            active={props.active}
            focus={focus}
            run={run}
            versions={openVersions}
          />
        )}
      </If>
      <If when={section() === "rates"}>
        <QueryView
          query={rateSummary}
          render={(data) => (
            <RatesPage
              data={data()}
              requested={period()}
              requestedCurrency={currency()}
              pending={rateSummary.previous()}
              rates={rateQuery}
              affected={affectedQuery}
            />
          )}
        />
      </If>
      <If when={section() === "closes" && selectedGroup() === null}>
        <InfiniteContent
          query={closeQuery}
          render={() => <ClosesPage resource={closeQuery} onMount={restoreClosePosition} />}
        />
      </If>
      <If when={selectedGroup() !== null}>
        <InfiniteContent
          query={versionQuery}
          render={(data) => (
            <VersionsPage
              fromPrice={section() === "prices"}
              data={data()}
              resource={versionQuery}
            />
          )}
        />
      </If>
      <If when={section() === "changes"}>
        <InfiniteContent
          query={changeQuery}
          render={() => <ChangesPage resource={changeQuery} />}
        />
      </If>
    </Stack>
  ));
}
export function Page(props: AssetPageProps): JSX.Element {
  const native = useCommand(EXT, props);
  if (props.scope.type === "page") {
    return actionOwner(
      props,
      native.error,
      (name) => {
        if (name === "open-valuation") {
          native.run({
            type: "open-page",
            route: "valuation",
            params: { security: "", currency: "", section: "rates", period: "", cursor: "" },
          });
        }
      },
      () => <Entry />,
    );
  }
  if (props.scope.type !== "feature") {
    return <Caption text={tr("此估值维护页面不可用。")} />;
  }
  return props.scope.route === "historical-rate" ? (
    <Historical scope={props.scope} active={props.active} contributions={props.contributions} />
  ) : props.scope.route === "valuation" ? (
    <Maintenance scope={props.scope} active={props.active} contributions={props.contributions} />
  ) : (
    <Caption text={tr("此估值维护页面不可用。")} />
  );
}
