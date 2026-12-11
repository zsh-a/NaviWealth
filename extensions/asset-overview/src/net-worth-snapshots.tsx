import { formatMillionths, formatNativeAmount, minorParts } from "naviwealth-sdk/assets/money";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Choice,
  Facts,
  formatObservedTime,
  formatValuationSource,
  InfoRow,
  InlineBack,
  InteractiveTrend,
  KeyValueGrid,
  MoneyMetric,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, View } from "nsh";
import type { ListRef } from "nsh/types";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";

export type SnapshotPeriod = NaviExtension.HoldingPeriod;
export const SNAPSHOT_PERIODS = ASSET_PERIODS;

function missingLabel(currencies: string[]): string {
  return tr("缺少汇率：%{v}", { v: currencies.join(tr("、")) });
}

/** Only chart geometry converts to numbers; the original cents remain exact. */
function chartValue(minor: string): number | null {
  const exact = BigInt(minor);
  const limit = 100_000_000_000_000n;
  if (exact < -limit || exact > limit) {
    return null;
  }
  const value = Number(exact) / 100;
  return BigInt(Math.round(value * 100)) === exact ? value : null;
}

function changeLabel(minor: string): string {
  const { sign, decimal } = minorParts(minor);
  return `CNY ${BigInt(minor) > 0n ? "+" : sign}${decimal}`;
}

function SnapshotTrend(props: {
  data: NaviExtension.SnapshotHistoryResult;
  requested: SnapshotPeriod;
  pending: boolean;
}): JSX.Element {
  const completeDays = () => props.data.days - props.data.gaps.total;
  const points = computed(() =>
    props.data.trend.map(({ day, net_minor }) => ({
      day,
      value: chartValue(net_minor),
      amount: formatNativeAmount(net_minor, "CNY"),
    })),
  );
  const safe = computed(() => points().every((point) => point.value !== null));
  return (
    <Section>
      <View style={{ minHeight: 60 }}>
        {() =>
          props.data.latest === null ? (
            <Caption
              text={props.data.days === 0 ? tr("本期间尚无留存快照。") : tr("本期间尚无完整观测。")}
            />
          ) : (
            <MoneyMetric
              minor={props.data.latest.net_minor}
              currency="CNY"
              scale="display"
              caption={tr("最新完整观测 · %{day}", { day: props.data.latest.day })}
            />
          )
        }
      </View>
      <View style={{ minHeight: 20 }}>
        <Caption
          text={
            props.data.latest === null
              ? "—"
              : props.data.baseline === null
                ? tr("期初观测缺少汇率，不计算期间变动。")
                : props.data.change_minor === null
                  ? tr("完整金额保留，期间变动超出可计算范围。")
                  : tr("较 %{day}：%{v}", {
                      day: props.data.baseline.day,
                      v: changeLabel(props.data.change_minor),
                    })
          }
        />
      </View>
      <InteractiveTrend
        label={tr("完整留存净值")}
        points={safe() && points().length >= 2 ? points() : []}
        status={
          !safe()
            ? tr("金额超出图表的安全精度，原始数值见下方完整记录。")
            : points().length < 2
              ? tr("完整留存不足，暂无法绘制趋势。")
              : null
        }
        selectionKey={props.data.period}
        compact={true}
        sparse={true}
        connect_observed={true}
      />
      <Choice
        controlKey="snapshot-period"
        label={tr("期间")}
        value={props.requested}
        options={SNAPSHOT_PERIODS}
      />
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          justifyContent: "space-between",
          alignItems: "baseline",
          gap: 6,
        }}
      >
        <Caption text={`${props.data.from} — ${props.data.to}`} />
        <Caption
          text={tr("%{days} 日留存（%{v} 日完整%{v1}）%{v2}", {
            days: props.data.days,
            v: completeDays(),
            v1:
              props.data.gaps.total > 0
                ? tr(" · %{total} 日缺汇率", { total: props.data.gaps.total })
                : "",
            v2: props.pending ? tr(" · 上次结果") : "",
          })}
        />
      </View>
      <If when={completeDays() > props.data.trend.length}>
        <Caption
          text={tr("图表取 %{length} 个完整代表日期（含首末）。", {
            length: props.data.trend.length,
          })}
        />
      </If>
    </Section>
  );
}

function SnapshotGapDays(props: {
  list: AssetPages<NaviExtension.SnapshotGap>;
  total: number;
  pending: boolean;
}): JSX.Element {
  return (
    <If when={props.total > 0}>
      <Section title={tr("缺少汇率的日期")}>
        {props.pending ? (
          <Caption text={tr("正在读取所选期间…")} />
        ) : (
          <ContinuousList
            items={props.list.items()}
            keyExtractor={(gap) => gap.day}
            resource={props.list}
            autoLoad={false}
            testID="gaps"
          >
            {(gap, index) => (
              <Stack gap={0}>
                {index() > 0 && <Hairline />}
                <Facts
                  items={[{ title: gap().day, value: missingLabel(gap().missing_currencies) }]}
                />
              </Stack>
            )}
          </ContinuousList>
        )}
      </Section>
    </If>
  );
}

function SnapshotList(props: {
  list: AssetPages<NaviExtension.SnapshotSummary>;
  listRef: (node: ListRef) => void;
  pending: boolean;
}): JSX.Element {
  return (
    <Section title={tr("快照记录")}>
      {props.pending ? (
        <Caption text={tr("正在读取所选期间…")} />
      ) : (
        <ContinuousList
          items={props.list.items()}
          keyExtractor={(row) => row.id}
          resource={props.list}
          testID="snapshots"
          ref={props.listRef}
          empty={<Caption text={tr("本期间暂无快照。")} />}
        >
          {(row, index) => (
            <>
              <If when={index() > 0}>
                <Hairline />
              </If>
              <ActionRow
                label={row().day}
                subtitle={tr("留存于 %{v}", { v: formatObservedTime(row().captured_at) })}
                value={formatNativeAmount(row().net_minor, "CNY")}
                valueDetail={
                  row().missing_currencies.length > 0
                    ? tr("已知金额 · %{v}", { v: missingLabel(row().missing_currencies) })
                    : undefined
                }
                valueDetailTone={row().missing_currencies.length > 0 ? "caution" : undefined}
                action={`snapshot-${index()}`}
                payload={{ id: row().id }}
                disabled={props.pending}
                accessibilityLabel={tr("留存于 %{captured_at} · %{v} %{v1}", {
                  captured_at: row().captured_at,
                  v: row().missing_currencies.length > 0 ? tr("已知金额") : tr("净值"),
                  v1: formatNativeAmount(row().net_minor, "CNY"),
                })}
              />
            </>
          )}
        </ContinuousList>
      )}
    </Section>
  );
}

export function SnapshotHistoryView(props: {
  data: NaviExtension.SnapshotHistoryResult;
  requested: SnapshotPeriod;
  pending: boolean;
  snapshots: AssetPages<NaviExtension.SnapshotSummary>;
  gaps: AssetPages<NaviExtension.SnapshotGap>;
  listRef: (node: ListRef) => void;
}): JSX.Element {
  return (
    <Stack testID="native-snapshot-history" gap={20}>
      <SnapshotTrend data={props.data} requested={props.requested} pending={props.pending} />
      <SnapshotGapDays total={props.data.gaps.total} list={props.gaps} pending={props.pending} />
      <Hairline />
      <SnapshotList list={props.snapshots} listRef={props.listRef} pending={props.pending} />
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
      <InlineBack label={tr("返回留存快照")} action="snapshot-back" />
      <Section title={tr("快照明细")}>
        <Caption text={tr("%{day} · 留存快照", { day: props.data.summary.day })} />
        <MoneyMetric
          minor={props.data.summary.net_minor}
          currency="CNY"
          label={partial() ? tr("已知金额") : tr("完整留存净值")}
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
        <Caption text={tr("原始余额、估值和来源不随当前账本变动。")} />
      </Section>
      <Hairline />
      <SnapshotBalances list={props.balances} />
      <Hairline />
      <SnapshotHoldings list={props.holdings} />
      <Hairline />
      <SnapshotRates rates={props.data.rates} />
    </Stack>
  );
}
