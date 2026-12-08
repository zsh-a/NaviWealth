import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import {
  actionOwner,
  clamp,
  object,
  offset,
  QueryView,
  useCommand,
} from "naviwealth-sdk/assets/page-tools";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { batch, signal, Text, untracked } from "nsh";
import { Entry, PAGE_SIZE, PERIODS, type Period } from "./common";
import { BreakdownPage, HistoryPage } from "./history";

const EXT = "asset-history";
export function Page(props: AssetPageProps): JSX.Element {
  // The shell keys instances by immutable scope; only active can change here.
  const scope = untracked(() => props.scope);
  const native = useCommand(EXT, props);
  if (scope.type === "page") {
    return actionOwner(
      props,
      native.error,
      (name) => {
        if (name === "open-history") {
          native.run({ type: "open-page", route: "history", params: { from: "", to: "" } });
        }
      },
      () => <Entry />,
    );
  }
  if (scope.type !== "feature" || scope.route !== "history") {
    return <Text>此资产历史页面不可用。</Text>;
  }
  const comparison = scope.params.from !== "" && scope.params.to !== "";
  const period = signal<Period>(comparison ? "comparison" : "all");
  const points = signal(0),
    gaps = signal(0),
    at = signal(0),
    end = signal<string | null>(null);
  const query = useQuery<NaviExtension.AssetHistoryResult>(
    EXT,
    () => props.scope,
    () => ({
      type: "asset-history",
      period: period(),
      page: { offset: points(), limit: PAGE_SIZE },
      gaps: { offset: gaps(), limit: PAGE_SIZE },
    }),
    () => props.active !== false && end() === null,
    () => "history",
  );
  const detail = useQuery<NaviExtension.AssetHistoryBreakdownResult>(
    EXT,
    () => props.scope,
    () => {
      const selectedEnd = end();
      return selectedEnd === null
        ? null
        : {
            type: "asset-history-breakdown",
            period: period(),
            end: selectedEnd,
            page: { offset: at(), limit: PAGE_SIZE },
          };
    },
    () => props.active !== false,
    () => JSON.stringify([period(), end()]),
  );
  clamp(query.data, (data) => data.points, points);
  clamp(query.data, (data) => data.gaps, gaps);
  clamp(detail.data, (data) => data.details, at);
  function run(target: NaviExtension.AssetHistoryAction) {
    native.run({ type: "asset-history-action", target });
  }
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    // The period control is independent of the displayed result; every row,
    // pager and range command must match the current completed request.
    if (
      name !== "history-period" &&
      name !== "history-snapshots" &&
      name !== "breakdown-back" &&
      !(end() === null ? query.data() : detail.data())
    ) {
      return;
    }
    switch (name) {
      case "history-period": {
        const next =
          PERIODS.find((item) => item.value === payload)?.value ??
          (comparison && payload === "comparison" ? "comparison" : undefined);
        if (next) {
          batch(() => {
            period.set(next);
            points.set(0);
            gaps.set(0);
            end.set(null);
            at.set(0);
          });
        }
        return;
      }
      case "history-refresh":
        run({ type: "refresh", period: period() });
        return;
      case "history-snapshots":
        run({ type: "snapshots" });
        return;
      case "history-points-prev":
      case "history-points-next":
        points.set(offset(data.offset));
        return;
      case "history-gaps-prev":
      case "history-gaps-next":
        gaps.set(offset(data.offset));
        return;
      case "breakdown-back":
        end.set(null);
        return;
      case "breakdown-prev":
      case "breakdown-next":
        at.set(offset(data.offset));
        return;
    }
    if (
      (name === "history-breakdown" || /^history-day-\d+$/.test(name)) &&
      typeof data.end === "string"
    ) {
      batch(() => {
        end.set(data.end as string);
        at.set(0);
      });
    } else if (
      /^history-gap-\d+$/.test(name) &&
      typeof data.currency === "string" &&
      typeof data.from === "string" &&
      typeof data.to === "string"
    ) {
      run({
        type: "historical-rate",
        period: period(),
        currency: data.currency,
        from: data.from,
        to: data.to,
      });
    } else if (/^breakdown-row-\d+$/.test(name) && typeof data.id === "string") {
      const selectedEnd = end();
      if (selectedEnd === null) {
        return;
      }
      if (data.kind === "holding") {
        run({ type: "open-holding", period: period(), end: selectedEnd, id: data.id });
      } else if (typeof data.day === "string") {
        run({
          type: "open-transaction",
          period: period(),
          end: selectedEnd,
          id: data.id,
          day: data.day,
        });
      }
    }
  }
  return actionOwner(props, native.error, action, () => (
    <>
      <If when={end() === null}>
        <QueryView
          query={query}
          render={(data) => (
            <HistoryPage
              data={data()}
              comparison={comparison}
              requested={period()}
              pending={query.previous()}
            />
          )}
        />
      </If>
      <If when={end() !== null}>
        <QueryView
          query={detail}
          render={(data) => <BreakdownPage data={data()} pending={detail.previous()} />}
        />
      </If>
    </>
  ));
}
