import { formatMillionths, formatNativeAmount } from "naviwealth-sdk/assets/money";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ActionRow,
  Caption,
  Facts,
  formatObservedTime,
  formatValuationSource,
  InfoRow,
  KeyValueGrid,
  MoneyMetric,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, FocusBand, Hairline } from "naviwealth-sdk/ui";
import { type JSX, type Signal, View } from "nsh";
import type { AssetPages } from "./continuous";
import { HistoryPlot } from "./history";
import { tr } from "./i18n";

export type SnapshotPeriod = NaviExtension.HoldingPeriod;

function missingLabel(currencies: string[]): string {
  return tr("缺少汇率：%{v}", { v: currencies.join(tr("、")) });
}

function SnapshotGapDays(props: {
  list: AssetPages<NaviExtension.SnapshotGap>;
  page: NaviExtension.Page<NaviExtension.SnapshotGap>;
}): JSX.Element {
  return (
    <If when={props.page.total > 0}>
      <Section title={tr("缺少汇率的日期")}>
        <ContinuousList
          items={props.list.total() === undefined ? props.page.items : props.list.items()}
          keyExtractor={(gap) => gap.day}
          resource={props.list}
          autoLoad={false}
          testID="gaps"
        >
          {(gap, index) => (
            <Stack gap={0}>
              {index() > 0 && <Hairline />}
              <Facts
                items={[
                  {
                    title: civilDate(gap().day, undefined, false, true),
                    value: missingLabel(gap().missing_currencies),
                  },
                ]}
              />
            </Stack>
          )}
        </ContinuousList>
      </Section>
    </If>
  );
}

function SnapshotList(props: { list: AssetPages<NaviExtension.SnapshotSummary> }): JSX.Element {
  return (
    <Section title={tr("快照记录")}>
      <ContinuousList
        items={props.list.items()}
        keyExtractor={(row) => row.id}
        resource={props.list}
        testID="snapshots"
        empty={<Caption text={tr("本期间暂无快照。")} />}
      >
        {(row, index) => (
          <>
            <If when={index() > 0}>
              <Hairline />
            </If>
            <ActionRow
              label={civilDate(row().day, undefined, false, true)}
              subtitle={tr("留存于 %{v}", { v: formatObservedTime(row().captured_at) })}
              value={formatNativeAmount(row().net_minor, "CNY")}
              valueDetail={
                row().missing_currencies.length > 0
                  ? tr("已知金额 · %{v}", { v: missingLabel(row().missing_currencies) })
                  : undefined
              }
              valueDetailTone={row().missing_currencies.length > 0 ? "caution" : undefined}
              id={`snapshot-${index()}`}
              run={{ type: "open-page", route: "snapshot", params: { id: row().id } }}
              disabled={props.list.previous()}
              accessibilityLabel={tr("留存于 %{captured_at} · %{v} %{v1}", {
                captured_at: row().captured_at,
                v: row().missing_currencies.length > 0 ? tr("已知金额") : tr("净值"),
                v1: formatNativeAmount(row().net_minor, "CNY"),
              })}
            />
          </>
        )}
      </ContinuousList>
    </Section>
  );
}

export function SnapshotHistoryView(props: {
  data: NaviExtension.SnapshotHistoryResult;
  requested: SnapshotPeriod;
  changePeriod: (value: SnapshotPeriod) => void;
  inspection: Signal<Inspection | null>;
  snapshots: AssetPages<NaviExtension.SnapshotSummary>;
  gaps: AssetPages<NaviExtension.SnapshotGap>;
}): JSX.Element {
  return (
    <Stack testID="native-snapshot-history" gap={20}>
      <If
        when={props.data.period === "all" && props.data.page.total < 2}
        else={
          <>
            <HistoryPlot
              changePeriod={(value) => {
                if (value !== "day" && value !== "comparison") {
                  props.changePeriod(value);
                }
              }}
              data={props.data}
              inspection={props.inspection}
              requested={props.requested}
              resource={props.snapshots}
            />
            <SnapshotGapDays page={props.data.gaps} list={props.gaps} />
            <Hairline />
            <SnapshotList list={props.snapshots} />
          </>
        }
      >
        {() => {
          const row = props.data.page.items[0];
          if (!row) {
            return <Caption text={tr("尚无留存快照。")} />;
          }
          const partial = row.missing_currencies.length > 0;
          return (
            <FocusBand>
              <Caption text={civilDate(row.day, undefined, false, true)} />
              <MoneyMetric
                minor={row.net_minor}
                currency="CNY"
                scale="display"
                label={partial ? tr("已知金额") : tr("净值")}
                caption={tr("留存于 %{v}", { v: formatObservedTime(row.captured_at) })}
              />
              {partial && (
                <StatusBanner tone="caution" title={missingLabel(row.missing_currencies)} />
              )}
              <ActionRow
                label={tr("查看快照明细")}
                id="snapshot-0"
                run={{ type: "open-page", route: "snapshot", params: { id: row.id } }}
                disabled={props.snapshots.previous()}
              />
            </FocusBand>
          );
        }}
      </If>
    </Stack>
  );
}

function SnapshotHoldingRow(props: { row: NaviExtension.SnapshotHolding }): JSX.Element {
  const row = () => props.row;
  const price = () => {
    const scaled = row().price_scaled;
    return scaled === null
      ? tr("按成本计值")
      : `${row().currency} ${formatMillionths(scaled, true)}`;
  };
  return (
    <Stack gap={0}>
      <InfoRow
        label={row().name}
        subtitle={tr("数量 %{v} · %{v1}（%{v2}%{v3}）", {
          v: formatMillionths(row().quantity_scaled, true),
          v1: price(),
          v2: formatValuationSource(row().source),
          v3: row().price_day === null ? "" : ` · ${row().price_day}`,
        })}
        value={formatNativeAmount(row().value_minor, row().currency)}
      />
      <Facts
        items={[
          {
            title: tr("成本"),
            value: formatNativeAmount(row().cost_minor, row().currency),
          },
        ]}
      />
    </Stack>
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

function SnapshotHoldings(props: { list: AssetPages<NaviExtension.SnapshotHolding> }): JSX.Element {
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
              <SnapshotHoldingRow row={row()} />
            </View>
          </Stack>
        )}
      </ContinuousList>
    </Section>
  );
}

function SnapshotRates(props: { rates: NaviExtension.SnapshotDetailResult["rates"] }): JSX.Element {
  return () => {
    const { rates } = props;
    return (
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
                  subtitle={`${rate.day} · ${formatValuationSource(rate.source)}`}
                  value={formatMillionths(rate.rate_scaled)}
                />
              </Stack>
            ))}
          </Stack>
        )}
      </Section>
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
      <FocusBand>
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
      </FocusBand>
      <Hairline />
      <SnapshotBalances list={props.balances} />
      <Hairline />
      <SnapshotHoldings list={props.holdings} />
      <Hairline />
      <SnapshotRates rates={props.data.rates} />
    </Stack>
  );
}
