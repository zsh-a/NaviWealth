import { batch, signal, Text } from "nsh";
import type { JSX } from "nsh";
import { useQuery } from "../../runtime";
import { actionOwner, clamp, object, offset, QueryView, useCommand } from "../page-tools";
import type { AssetPageProps } from "../page-tools";
import { Entry, PAGE_SIZE, PERIODS, type Period } from "./common";
import { HistoryPage } from "./history";
import { DetailPage } from "./detail";
const EXT = "recorded-net-worth";
export function RecordedNetWorthPage(props: AssetPageProps): JSX.Element {
  const native = useCommand(EXT, props);
  if (props.scope.type === "page")
    return actionOwner(
      props,
      native.error,
      (name) => {
        if (name === "open-snapshots")
          native.run({ type: "open-page", route: "snapshots", params: {} });
      },
      () => <Entry />,
    );
  if (props.scope.type !== "feature" || props.scope.route !== "snapshots")
    return <Text>此净值页面不可用。</Text>;
  const period = signal<Period>("month"),
    at = signal(0),
    gaps = signal(0),
    selected = signal<string | null>(null),
    balances = signal(0),
    holdings = signal(0);
  const query = useQuery<NaviExtension.SnapshotHistoryResult>(
    EXT,
    () => props.scope,
    () => ({
      type: "snapshot-history",
      period: period(),
      page: { offset: at(), limit: PAGE_SIZE },
      gaps: { offset: gaps(), limit: PAGE_SIZE },
    }),
    () => props.active !== false && selected() === null,
  );
  const detail = useQuery<NaviExtension.SnapshotDetailResult>(
    EXT,
    () => props.scope,
    () =>
      selected() === null
        ? null
        : {
            type: "snapshot-detail",
            id: selected()!,
            balances: { offset: balances(), limit: PAGE_SIZE },
            holdings: { offset: holdings(), limit: PAGE_SIZE },
          },
    () => props.active !== false,
  );
  clamp(query.data, (data) => data.page, at);
  clamp(query.data, (data) => data.gaps, gaps);
  clamp(detail.data, (data) => data.balances, balances);
  clamp(detail.data, (data) => data.holdings, holdings);
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    switch (name) {
      case "snapshot-period": {
        const next = PERIODS.find((item) => item.value === payload)?.value;
        if (next)
          batch(() => {
            period.set(next);
            at.set(0);
            gaps.set(0);
            selected.set(null);
          });
        return;
      }
      case "snapshots-prev":
      case "snapshots-next":
        at.set(offset(data.offset));
        return;
      case "gaps-prev":
      case "gaps-next":
        gaps.set(offset(data.offset));
        return;
      case "snapshot-back":
        selected.set(null);
        return;
      case "balances-prev":
      case "balances-next":
        balances.set(offset(data.offset));
        return;
      case "holdings-prev":
      case "holdings-next":
        holdings.set(offset(data.offset));
        return;
    }
    if (/^snapshot-\d+$/.test(name) && typeof data.id === "string")
      batch(() => {
        selected.set(data.id as string);
        balances.set(0);
        holdings.set(0);
      });
  }
  return actionOwner(props, native.error, action, () => (
    <>
      <If when={selected() === null}>
        <QueryView
          query={query}
          render={(data: NaviExtension.SnapshotHistoryResult) => <HistoryPage data={data} />}
        />
      </If>
      <If when={selected() !== null}>
        <QueryView
          query={detail}
          render={(data: NaviExtension.SnapshotDetailResult) => <DetailPage data={data} />}
        />
      </If>
    </>
  ));
}
