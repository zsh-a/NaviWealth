import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import { Caption, Stack } from "naviwealth-sdk/assets/ui";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { QueryContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { signal, untracked } from "nsh";
import { RateChanges } from "./changes";
import { type AffectedItem, Entry, PAGE_SIZE, type Period, type RateCurrency } from "./common";
import { HistoricalRatesPage } from "./historical-rates";
import { tr } from "./i18n";
import { RatesPage } from "./rates";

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
  return actionOwner(props, native, () => (
    <QueryContent
      query={query}
      render={(data) => <HistoricalRatesPage data={data()} resource={query} />}
    />
  ));
}
function Maintenance(props: AssetPageProps) {
  // The shell keys instances by immutable scope; only active can change here.
  const scope = untracked(() => props.scope);
  if (scope.type !== "feature") {
    throw new Error("Invalid valuation route");
  }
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
    (page) => ({
      type: "valuation-rates",
      currency: currency(),
      period: period(),
      rates: page,
      affected: first,
    }),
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
  const changes = useInfiniteQuery<
    NaviExtension.ValuationChangesResult,
    NaviExtension.ValuationChange
  >(
    EXT,
    () => props.scope,
    (page) => ({ type: "valuation-changes", security: null, page }),
    enabled,
    PAGE_SIZE,
    (data) => data.page,
  );
  return actionOwner(props, native, () => (
    <Stack gap={4}>
      <QueryContent
        query={rateQuery}
        render={(data) => (
          <RatesPage
            choose={currency.set}
            changePeriod={period.set}
            data={data()}
            requested={period()}
            requestedCurrency={currency()}
            rates={rateQuery}
            affected={affectedQuery}
          />
        )}
      />
      <RateChanges resource={changes} />
    </Stack>
  ));
}
export function Page(props: AssetPageProps): JSX.Element {
  const native = useCommand(EXT, props);
  if (props.scope.type === "page") {
    return actionOwner(props, native, () => <Entry />);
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
