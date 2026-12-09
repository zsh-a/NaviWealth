import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import {
  actionOwner,
  clamp,
  object,
  offset,
  pageOffset,
  QueryView,
  useCommand,
} from "naviwealth-sdk/assets/page-tools";
import { Caption, Stack } from "naviwealth-sdk/assets/ui";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { batch, effect, signal, untracked } from "nsh";
import { ChangesPage, ClosesPage, VersionsPage } from "./archives";
import {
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
import { HistoricalRatesPage } from "./historical-rates";
import { RatesPage } from "./rates";

const EXT = "valuation-maintenance";
function Historical(props: AssetPageProps): JSX.Element {
  const native = useCommand(EXT, props),
    at = signal(0);
  const query = useQuery<NaviExtension.HistoricalRatesResult>(
    EXT,
    () => props.scope,
    () => ({ type: "historical-rates", page: { offset: at(), limit: PAGE_SIZE } }),
    () => props.active !== false,
    () => "historical-rates",
  );
  clamp(query.data, (data) => data.rates, at);
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    if (!query.data()) {
      return;
    }
    if (/^historical-rates-(prev|next)$/.test(name)) {
      at.set(offset(data.offset));
    } else if (name === "retry-historical-rate") {
      native.run({ type: "valuation-action", target: { type: "retry-historical-rate" } });
    } else if (/^edit-historical-rate(?:-\d+)?$/.test(name) && typeof data.day === "string") {
      native.run({
        type: "valuation-action",
        target: { type: "edit-historical-rate", day: data.day },
      });
    }
  }
  return actionOwner(props, native.error, action, () => (
    <QueryView
      query={query}
      render={(data) => <HistoricalRatesPage data={data()} pending={query.previous()} />}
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
  const section = signal<Section>(start === "closes" || start === "changes" ? start : "rates");
  const currency = signal<RateCurrency>(scope.params.currency === "HKD" ? "HKD" : "USD"),
    period = signal<Period>("month"),
    rates = signal(0),
    affected = signal(0),
    groups = signal(0),
    versions = signal(0),
    changes = signal(0),
    selectedGroup = signal<NaviExtension.ValuationCloseKey | null>(null);
  const native = useCommand(EXT, props);
  const enabled = () => props.active !== false;
  const rateQuery = useQuery<NaviExtension.ValuationRatesResult>(
    EXT,
    () => props.scope,
    () =>
      section() !== "rates"
        ? null
        : {
            type: "valuation-rates",
            currency: currency(),
            period: period(),
            rates: { offset: rates(), limit: PAGE_SIZE },
            affected: { offset: affected(), limit: PAGE_SIZE },
          },
    enabled,
    () => "rate-collection",
  );
  const closeQuery = useQuery<NaviExtension.ValuationClosesResult>(
    EXT,
    () => props.scope,
    () =>
      section() === "closes" && selectedGroup() === null
        ? { type: "valuation-closes", security, page: { offset: groups(), limit: PAGE_SIZE } }
        : null,
    enabled,
    () => JSON.stringify(["closes", security]),
  );
  const versionQuery = useQuery<NaviExtension.ValuationCloseVersionsResult>(
    EXT,
    () => props.scope,
    () => {
      const group = selectedGroup();
      return section() === "closes" && group !== null
        ? {
            type: "valuation-close-versions",
            security,
            group,
            page: { offset: versions(), limit: VERSION_PAGE_SIZE },
          }
        : null;
    },
    enabled,
    () => JSON.stringify(["close-versions", security, selectedGroup()]),
  );
  const changeQuery = useQuery<NaviExtension.ValuationChangesResult>(
    EXT,
    () => props.scope,
    () =>
      section() === "changes"
        ? { type: "valuation-changes", security, page: { offset: changes(), limit: PAGE_SIZE } }
        : null,
    enabled,
    () => JSON.stringify(["changes", security]),
  );
  clamp(rateQuery.data, (data) => data.rates, rates);
  clamp(closeQuery.data, (data) => data.page, groups);
  clamp(versionQuery.data, (data) => data.page, versions);
  clamp(changeQuery.data, (data) => data.page, changes);
  effect(() => {
    const data = rateQuery.data();
    if (data && data.affected !== null && data.affected.offset === affected()) {
      const next = pageOffset(data.affected);
      if (next !== affected()) {
        affected.set(next);
      }
    }
  });
  function run(target: NaviExtension.ValuationActionTarget) {
    native.run({ type: "valuation-action", target });
  }
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    // View controls are independent of results; object and date-bound actions
    // require the exact current revision, never the retained presentation.
    if (
      !["section", "rate-period", "pair-usd", "pair-hkd", "close-back"].includes(name) &&
      !(section() === "rates"
        ? rateQuery.data()
        : section() === "changes"
          ? changeQuery.data()
          : selectedGroup() === null
            ? closeQuery.data()
            : versionQuery.data())
    ) {
      return;
    }
    switch (name) {
      case "section":
        if (
          payload === "closes" ||
          payload === "changes" ||
          (payload === "rates" && security === null)
        ) {
          batch(() => {
            section.set(payload as Section);
            selectedGroup.set(null);
            versions.set(0);
          });
        }
        return;
      case "rate-period": {
        const next = PERIODS.find((item) => item.value === payload)?.value;
        if (next) {
          batch(() => {
            period.set(next);
            rates.set(0);
          });
        }
        return;
      }
      case "pair-usd":
      case "pair-hkd":
        if (currency() === (name === "pair-usd" ? "USD" : "HKD")) {
          return;
        }
        batch(() => {
          currency.set(name === "pair-usd" ? "USD" : "HKD");
          rates.set(0);
          affected.set(0);
        });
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
      case "rates-prev":
      case "rates-next":
        rates.set(offset(data.offset));
        return;
      case "affected-prev":
      case "affected-next":
        affected.set(offset(data.offset));
        return;
      case "close-back":
        selectedGroup.set(null);
        return;
      case "close-groups-prev":
      case "close-groups-next":
        groups.set(offset(data.offset));
        return;
      case "close-versions-prev":
      case "close-versions-next":
        versions.set(offset(data.offset));
        return;
      case "changes-prev":
      case "changes-next":
        changes.set(offset(data.offset));
        return;
    }
    if (/^edit-rate-\d+$/.test(name) && typeof data.day === "string") {
      run({ type: "edit-rate", currency: currency(), day: data.day });
    } else if (/^close-group-\d+$/.test(name)) {
      const key = group(data.group);
      if (key) {
        batch(() => {
          selectedGroup.set(key);
          versions.set(0);
        });
      }
    }
  }
  return actionOwner(props, native.error, action, () => (
    <Stack gap={20}>
      <Sections security={security} section={section()} />
      <If when={section() === "rates"}>
        <QueryView
          query={rateQuery}
          render={(data) => (
            <RatesPage
              data={data()}
              requested={period()}
              requestedCurrency={currency()}
              pending={rateQuery.previous()}
            />
          )}
        />
      </If>
      <If when={section() === "closes" && selectedGroup() === null}>
        <QueryView
          query={closeQuery}
          render={(data) => <ClosesPage data={data()} pending={closeQuery.previous()} />}
        />
      </If>
      <If when={section() === "closes" && selectedGroup() !== null}>
        <QueryView
          query={versionQuery}
          render={(data) => <VersionsPage data={data()} pending={versionQuery.previous()} />}
        />
      </If>
      <If when={section() === "changes"}>
        <QueryView
          query={changeQuery}
          render={(data) => <ChangesPage data={data()} pending={changeQuery.previous()} />}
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
            params: { security: "", currency: "", section: "rates" },
          });
        }
      },
      () => <Entry />,
    );
  }
  if (props.scope.type !== "feature") {
    return <Caption text="此估值维护页面不可用。" />;
  }
  return props.scope.route === "historical-rate" ? (
    <Historical scope={props.scope} active={props.active} contributions={props.contributions} />
  ) : props.scope.route === "valuation" ? (
    <Maintenance scope={props.scope} active={props.active} contributions={props.contributions} />
  ) : (
    <Caption text="此估值维护页面不可用。" />
  );
}
