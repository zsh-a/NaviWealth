import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, object, useCommand } from "naviwealth-sdk/assets/page-tools";
import { ActionRow, Caption, Choice, Stack } from "naviwealth-sdk/assets/ui";
import { useInfiniteQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { QueryContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { signal, untracked } from "nsh";
import { ChangesPage, ClosesPage, VersionsPage } from "./archives";
import {
  type AffectedItem,
  Entry,
  PAGE_SIZE,
  PERIODS,
  type Period,
  type RateCurrency,
  refreshSupported,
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
    if (!query.display()) {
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
    <QueryContent
      query={query}
      render={(data) => <HistoricalRatesPage data={data()} resource={query} />}
    />
  ));
}
function versionRoute(security: string | null, group: NaviExtension.ValuationCloseKey) {
  return {
    type: "open-page",
    route: "close-versions",
    params: { security: security ?? "", ...group },
  } as const;
}

function Versions(
  props: AssetPageProps & { security: string | null; group: NaviExtension.ValuationCloseKey },
) {
  const { security, group } = props;
  const enabled = () => props.active !== false;
  const versionQuery = useInfiniteQuery<
    NaviExtension.ValuationCloseVersionsResult,
    NaviExtension.ValuationBar
  >(
    EXT,
    () => props.scope,
    (page) => ({ type: "valuation-close-versions", security, group, page }),
    enabled,
    VERSION_PAGE_SIZE,
    (data) => data.page,
  );
  return (
    <QueryContent
      query={versionQuery}
      render={(data) => <VersionsPage data={data()} resource={versionQuery} />}
    />
  );
}

function Records(
  props: AssetPageProps & { security: string | null; initial: "closes" | "changes" },
) {
  const security = props.security;
  const enabled = () => props.active !== false;
  const native = useCommand(EXT, props);
  const section = signal(props.initial);
  const closeQuery = useInfiniteQuery<
    NaviExtension.ValuationClosesResult,
    NaviExtension.ValuationCloseGroup
  >(
    EXT,
    () => props.scope,
    (page) => (section() === "closes" ? { type: "valuation-closes", security, page } : null),
    enabled,
    PAGE_SIZE,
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
  function action(name: string, payload?: NaviExtension.Json) {
    if (name === "archive-section" && (payload === "closes" || payload === "changes")) {
      section.set(payload);
    } else if (section() === "closes" && /^close-group-\d+$/.test(name)) {
      const row = closeQuery.items()[Number(name.slice("close-group-".length))];
      if (row) {
        native.run(versionRoute(security, row.key));
      }
    }
  }
  return actionOwner(props, native.error, action, () => (
    <Stack gap={16}>
      <Choice
        controlKey="archive-section"
        label={tr("估值记录")}
        value={section()}
        options={[
          { value: "closes", label: tr("收盘价版本") },
          { value: "changes", label: tr("估值变动") },
        ]}
      />
      <If when={section() === "closes"}>
        <QueryContent query={closeQuery} render={() => <ClosesPage resource={closeQuery} />} />
      </If>
      <If when={section() === "changes"}>
        <QueryContent query={changeQuery} render={() => <ChangesPage resource={changeQuery} />} />
      </If>
    </Stack>
  ));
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
  const section = signal<"prices" | "rates">(
    security === null && start === "rates" ? "rates" : "prices",
  );
  const currency = signal<RateCurrency>(scope.params.currency === "HKD" ? "HKD" : "USD"),
    period = signal<Period>("month");
  const native = useCommand(EXT, props);
  const enabled = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
  const rateQuery = useInfiniteQuery<
    NaviExtension.ValuationRatesResult,
    NaviExtension.ValuationRate
  >(
    EXT,
    () => props.scope,
    (page) =>
      section() === "rates"
        ? {
            type: "valuation-rates",
            currency: currency(),
            period: period(),
            rates: page,
            affected: first,
          }
        : null,
    enabled,
    PAGE_SIZE,
    (data) => data.rates,
    () => "rate-collection",
  );
  const affectedQuery = useInfiniteQuery<NaviExtension.ValuationRatesResult, AffectedItem>(
    EXT,
    () => props.scope,
    (page) => {
      const shown = rateQuery.display();
      return shown?.affected && shown.affected.total > PAGE_SIZE
        ? {
            type: "valuation-rates",
            currency: shown.currency,
            period: shown.period,
            rates: first,
            affected: page,
          }
        : null;
    },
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
  function openVersions(group: NaviExtension.ValuationCloseKey) {
    native.run(versionRoute(security, group));
  }
  function run(target: NaviExtension.ValuationActionTarget) {
    native.run({ type: "valuation-action", target });
  }
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    if (name === "open-records") {
      native.run({
        type: "open-page",
        route: "valuation-records",
        params: { security: security ?? "", section: start === "changes" ? "changes" : "closes" },
      });
      return;
    }
    if (name === "section" && security === null && (payload === "prices" || payload === "rates")) {
      section.set(payload);
      return;
    }
    if (section() !== "rates") {
      return;
    }
    switch (name) {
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
        const day = rateQuery.data()?.day;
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
    }
    if (!rateQuery.data()) {
      return;
    }
    if (/^edit-rate-\d+$/.test(name) && typeof data.day === "string") {
      run({ type: "edit-rate", currency: currency(), day: data.day });
    }
  }
  return actionOwner(props, native.error, action, () => (
    <Stack gap={20}>
      {security === null && (
        <Choice
          controlKey="section"
          label={tr("查看")}
          value={section()}
          options={[
            { value: "prices", label: tr("证券价格") },
            { value: "rates", label: tr("汇率") },
          ]}
        />
      )}
      <If when={section() === "prices"}>
        {security === null ? (
          <QueryContent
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
        <QueryContent
          query={rateQuery}
          render={(data) => (
            <RatesPage
              data={data()}
              requested={period()}
              requestedCurrency={currency()}
              pending={rateQuery.previous()}
              rates={rateQuery}
              affected={affectedQuery}
            />
          )}
        />
      </If>
      <ActionRow label={tr("估值记录")} action="open-records" />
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
  const { route, params } = props.scope;
  const security = typeof params.security === "string" && params.security ? params.security : null;
  if (route === "valuation-records") {
    return (
      <Records
        scope={props.scope}
        active={props.active}
        security={security}
        initial={params.section === "changes" ? "changes" : "closes"}
      />
    );
  }
  if (route === "close-versions") {
    const { market, symbol, currency, day } = params;
    if (
      typeof market === "string" &&
      typeof symbol === "string" &&
      typeof day === "string" &&
      (currency === "CNY" || currency === "USD" || currency === "HKD")
    ) {
      return (
        <Versions
          scope={props.scope}
          active={props.active}
          security={security}
          group={{ market, symbol, currency, day }}
        />
      );
    }
  }
  return props.scope.route === "historical-rate" ? (
    <Historical scope={props.scope} active={props.active} contributions={props.contributions} />
  ) : props.scope.route === "valuation" ? (
    <Maintenance scope={props.scope} active={props.active} contributions={props.contributions} />
  ) : (
    <Caption text={tr("此估值维护页面不可用。")} />
  );
}
