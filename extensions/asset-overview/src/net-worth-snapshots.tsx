import { formatMillionths, formatNativeAmount } from "naviwealth-sdk/assets/money";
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
import { type JSX, View } from "nsh";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";

function missingLabel(currencies: string[]): string {
  return tr("缺少汇率：%{v}", { v: currencies.join(tr("、")) });
}

/** What was recorded on a day, untouched by later corrections. */
export function SnapshotList(props: {
  list: AssetPages<NaviExtension.SnapshotSummary>;
}): JSX.Element {
  return (
    <ContinuousList
      items={props.list.items()}
      keyExtractor={(row) => row.id}
      resource={props.list}
      autoLoad={false}
      testID="snapshots"
    >
      {(row, index) => (
        <Stack gap={0}>
          <If when={index() > 0}>
            <Hairline />
          </If>
          <SnapshotRow row={row()} id={`snapshot-${index()}`} disabled={props.list.previous()} />
        </Stack>
      )}
    </ContinuousList>
  );
}

export function SnapshotRow(props: {
  row: NaviExtension.SnapshotSummary;
  id: string;
  label?: string;
  disabled?: boolean;
}): JSX.Element {
  return () => {
    const { row } = props;
    const partial = row.missing_currencies.length > 0;
    return (
      <ActionRow
        label={props.label ?? civilDate(row.day, undefined, false, true)}
        subtitle={
          partial ? `${tr("已知金额")} · ${missingLabel(row.missing_currencies)}` : undefined
        }
        value={formatNativeAmount(row.net_minor, "CNY")}
        id={props.id}
        run={{ type: "open-page", route: "snapshot", params: { id: row.id } }}
        disabled={props.disabled}
        accessibilityLabel={tr("留存于 %{captured_at} · %{v} %{v1}", {
          captured_at: row.captured_at,
          v: partial ? tr("已知金额") : tr("净值"),
          v1: formatNativeAmount(row.net_minor, "CNY"),
        })}
      />
    );
  };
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
