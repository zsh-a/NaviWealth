import {
  ActionRow,
  assetDate,
  Caption,
  formatObservedTime,
  formatValuationSource,
  HistoryDisclosure,
  InfoRow,
  KeyValueGrid,
  MoneyMetric,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { narrowReadout } from "naviwealth-sdk/charts/readout";
import { civilDate } from "naviwealth-sdk/format";
import {
  displayAmount,
  displayPrice,
  formatMillionths,
  formatNativeAmount,
} from "naviwealth-sdk/money";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, ContinuousList, Hairline, QueryContent, TaskSheet } from "naviwealth-sdk/ui";
import { type JSX, signal, View } from "nsh";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";

function missingLabel(currencies: string[]): string {
  return tr("缺少汇率：%{v}", { v: currencies.join(tr("、")) });
}

/** What was recorded on a day, untouched by later corrections. */
export function SnapshotRow(props: {
  row: NaviExtension.SnapshotSummary;
  id: string;
  label: string;
  /** The day's estimate, which leads when the list compares days. */
  value?: string;
  disabled?: boolean;
}): JSX.Element {
  return () => {
    const { row } = props;
    const partial = row.missing_currencies.length > 0;
    const amount = formatNativeAmount(row.net_minor, "CNY");
    return (
      <ActionRow
        label={props.label}
        subtitle={
          [
            props.value === undefined ? "" : tr("快照 %{v}", { v: amount }),
            partial ? `${tr("已知金额")} · ${missingLabel(row.missing_currencies)}` : "",
          ]
            .filter(Boolean)
            .join(" · ") || undefined
        }
        value={props.value ?? amount}
        id={props.id}
        run={{ type: "open-page", route: "snapshot", params: { id: row.id } }}
        disabled={props.disabled}
        accessibilityLabel={tr("留存于 %{captured_at} · %{v} %{v1}", {
          captured_at: row.captured_at,
          v: partial ? tr("已知金额") : tr("净值"),
          v1: amount,
        })}
      />
    );
  };
}

type Capture = NaviExtension.SnapshotSummary;
type Change = NaviExtension.SnapshotDelta;
const fields = {
  balance: tr("余额"),
  debt: tr("负债"),
  value: tr("市值"),
  quantity: tr("数量"),
  price: tr("价格"),
  cost: tr("成本"),
  rate: tr("汇率"),
};
function reading(row: Change, raw: string | null) {
  if (raw === null) {
    return "—";
  }
  switch (row.field) {
    case "quantity":
    case "rate":
      return formatMillionths(raw, row.field === "quantity");
    case "price":
      return displayPrice(raw, row.currency);
    default:
      return formatNativeAmount(raw, row.currency);
  }
}

function SnapshotComparison(props: { scope: NaviExtension.Scope; pair: Capture[] }) {
  const changes = useInfiniteQuery<NaviExtension.SnapshotDiffResult, Change>(
    "asset-overview",
    () => props.scope,
    (page) => ({ type: "snapshot-diff", before: props.pair[0].id, after: props.pair[1].id, page }),
    () => true,
    12,
    (result) => result.page,
  );
  return (
    <QueryContent
      query={changes}
      render={(data) => {
        const { before, after } = data();
        const partial = [...new Set([...before.missing_currencies, ...after.missing_currencies])];
        return (
          <Stack gap={8}>
            <KeyValueGrid
              items={[before, after].map((row) => ({
                label:
                  before.day === after.day
                    ? formatObservedTime(row.captured_at)
                    : assetDate(row.day),
                value: formatNativeAmount(row.net_minor, "CNY"),
              }))}
            />
            {partial.length ? (
              <StatusBanner tone="caution" title={tr("已知金额")} detail={missingLabel(partial)} />
            ) : (
              <InfoRow
                label={tr("净值变动")}
                value={displayAmount(
                  (BigInt(after.net_minor) - BigInt(before.net_minor)).toString(),
                  "CNY",
                  true,
                )}
              />
            )}
            <ContinuousList
              items={changes.items()}
              keyExtractor={(_, i) => String(i)}
              resource={changes}
              testID="snapshot-changes"
              empty={<Caption text={tr("两份快照的金额、持仓和汇率一致")} />}
            >
              {(item) => (
                <InfoRow
                  label={`${item().name} · ${fields[item().field]}`}
                  subtitle={reading(item(), item().before)}
                  value={reading(item(), item().after)}
                />
              )}
            </ContinuousList>
          </Stack>
        );
      }}
    />
  );
}

export function CompareSnapshots(props: {
  scope: NaviExtension.Scope;
  snapshots: AssetPages<Capture>;
}) {
  const selected = signal<Capture[] | null>(null);
  const close = () => selected.set(null);
  const pick = (item: Capture) => {
    const first = selected()?.[0];
    if (first?.id === item.id) {
      selected.set([]);
      return;
    }
    // Timestamps are UTC; compare the fractional part without the trailing Z.
    const key = (row: Capture) => row.day + row.captured_at.slice(0, -1);
    if (!first) {
      selected.set([item]);
      return;
    }
    const earlier =
      key(first) === key(item) ? BigInt(first.id) < BigInt(item.id) : key(first) < key(item);
    selected.set(earlier ? [first, item] : [item, first]);
  };
  return (
    <>
      <ActionRow id="compare-snapshots" label={tr("对比快照")} run={() => selected.set([])} />
      <TaskSheet
        mode="detail"
        id="compare-archive"
        open={!!selected()}
        close={close}
        title={tr("对比快照")}
        closeLabel={tr("关闭")}
      >
        <If when={selected()}>
          {(rows) => (
            <If
              when={rows().length === 2}
              else={
                <Stack gap={8}>
                  <Caption text={rows().length ? tr("选择另一份快照") : tr("选择两份快照")} />
                  <ContinuousList
                    items={props.snapshots.items()}
                    keyExtractor={(row) => row.id}
                    resource={props.snapshots}
                    testID="compare-options"
                  >
                    {(row, i) => (
                      <ActionRow
                        id={`compare-choice-${i()}`}
                        label={assetDate(row().day)}
                        subtitle={formatObservedTime(row().captured_at)}
                        value={
                          rows()[0]?.id === row().id
                            ? tr("已选")
                            : formatNativeAmount(row().net_minor, "CNY")
                        }
                        run={() => pick(row())}
                      />
                    )}
                  </ContinuousList>
                </Stack>
              }
            >
              <Stack gap={8}>
                <SnapshotComparison scope={props.scope} pair={rows()} />
                <Action
                  id="compare-reset"
                  variant="inline"
                  label={tr("重新选择")}
                  run={() => selected.set([])}
                />
              </Stack>
            </If>
          )}
        </If>
      </TaskSheet>
    </>
  );
}

function SnapshotHoldingRow(props: {
  row: NaviExtension.SnapshotHolding;
  day: string;
}): JSX.Element {
  const expanded = signal(false);
  const row = () => props.row;
  const quoteDate = () => {
    const date = row().price_day;
    return date
      ? civilDate(date, undefined, false, date.slice(0, 4) !== props.day.slice(0, 4))
      : undefined;
  };
  const quote = () => {
    const item = row();
    const units = formatMillionths(item.quantity_scaled, true);
    if (item.price_scaled === null) {
      return `${units} · ${tr("按成本计值")}`;
    }
    const value = `${units} × ${displayPrice(item.price_scaled, item.currency)}`;
    if (!item.price_day || item.price_day >= props.day) {
      return value;
    }
    const separator = narrowReadout() ? "\n" : " · ";
    return `${value}${separator}${quoteDate()}`;
  };
  return (
    <HistoryDisclosure
      title={row().name}
      id={`snapshot-position-${row().id}`}
      subtitle={quote()}
      value={displayAmount(row().value_minor, row().currency)}
      expanded={expanded()}
      toggle={() => expanded.set(!expanded())}
    >
      <InfoRow label={tr("成本")} value={formatNativeAmount(row().cost_minor, row().currency)} />
      <InfoRow
        label={tr("估值来源")}
        value={
          row().source === "share-adjusted" ? tr("份额折算") : formatValuationSource(row().source)
        }
        subtitle={row().price_day === props.day ? quoteDate() : undefined}
      />
    </HistoryDisclosure>
  );
}

function SnapshotBalances(props: { list: AssetPages<NaviExtension.SnapshotBalance> }): JSX.Element {
  return (
    <Section title={tr("账户")}>
      <ContinuousList
        items={props.list.items()}
        keyExtractor={(row) => JSON.stringify([row.kind, row.currency, row.name])}
        resource={props.list}
        autoLoad={false}
        testID="balances"
        empty={<Caption text={tr("本次未留存账户余额。")} />}
      >
        {(row, index) => (
          <Stack gap={0}>
            {index() > 0 && <Hairline />}
            <InfoRow
              label={row().name}
              subtitle={`${row().kind === "cash" ? tr("资金账户") : tr("负债")} · ${row().currency}`}
              value={formatNativeAmount(row().native_minor, row().currency)}
            />
          </Stack>
        )}
      </ContinuousList>
    </Section>
  );
}

function SnapshotHoldings(props: {
  day: string;
  list: AssetPages<NaviExtension.SnapshotHolding>;
}): JSX.Element {
  return (
    <Section title={tr("持仓")}>
      <ContinuousList
        items={props.list.items()}
        keyExtractor={(row) => row.id}
        resource={props.list}
        autoLoad={false}
        testID="holdings"
        empty={<Caption text={tr("本次未留存持仓。")} />}
      >
        {(row, index) => (
          <Stack gap={0}>
            {index() > 0 && <Hairline />}
            <View style={{ paddingVertical: 8 }}>
              <SnapshotHoldingRow day={props.day} row={row()} />
            </View>
          </Stack>
        )}
      </ContinuousList>
    </Section>
  );
}

function SnapshotRates(props: { rates: NaviExtension.SnapshotDetailResult["rates"] }): JSX.Element {
  return () => {
    const rates = props.rates.filter((rate) => rate.currency !== "CNY");
    if (props.rates.length && !rates.length) {
      return null;
    }
    return (
      <>
        {" "}
        <Hairline />
        <Section title={tr("折算汇率")}>
          {rates.length === 0 ? (
            <Caption text={tr("本次未留存折算汇率。")} />
          ) : (
            <Stack gap={0}>
              {rates.map((rate, index) => (
                <Stack gap={0}>
                  {index > 0 && <Hairline />}
                  <InfoRow
                    label={`${rate.currency} → CNY`}
                    subtitle={`${assetDate(rate.day)} · ${formatValuationSource(rate.source)}`}
                    value={formatMillionths(rate.rate_scaled)}
                  />
                </Stack>
              ))}
            </Stack>
          )}
        </Section>
      </>
    );
  };
}

export function SnapshotDetailView(props: {
  data: NaviExtension.SnapshotDetailResult;
  balances: AssetPages<NaviExtension.SnapshotBalance>;
  holdings: AssetPages<NaviExtension.SnapshotHolding>;
}): JSX.Element {
  const partial = () => props.data.summary.missing_currencies.length > 0;
  return (
    <Stack gap={16}>
      <Stack gap={8}>
        <Caption text={civilDate(props.data.summary.day, undefined, false, true)} />
        <MoneyMetric
          minor={props.data.summary.net_minor}
          currency="CNY"
          label={partial() ? tr("已知金额") : tr("净值")}
          caption={tr("留存于 %{v}", { v: formatObservedTime(props.data.summary.captured_at) })}
          scale="display"
        />
        <KeyValueGrid
          items={[
            {
              label: partial() ? tr("已知资产") : tr("资产"),
              value: formatNativeAmount(props.data.assets_minor, "CNY"),
            },
            {
              label: partial() ? tr("已知负债") : tr("负债"),
              value: formatNativeAmount(props.data.debt_minor, "CNY"),
            },
          ]}
        />
        <If when={partial()}>
          <StatusBanner
            tone="caution"
            title={missingLabel(props.data.summary.missing_currencies)}
          />
        </If>
      </Stack>
      <Hairline />
      <SnapshotBalances list={props.balances} />
      <Hairline />
      <SnapshotHoldings day={props.data.summary.day} list={props.holdings} />
      <SnapshotRates rates={props.data.rates} />
    </Stack>
  );
}
