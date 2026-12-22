import { displayAmount } from "naviwealth-sdk/assets/money";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ActionRow,
  ASSET_PERIODS,
  AssetActions,
  Caption,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  DesignIcon,
  DesignText,
  DisclosureChevron,
  FocusBand,
  Hairline,
  pressed,
  Reveal,
  reflowOnChange,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, signal, View } from "nsh";
import { Button } from "nsh/base";
import { AllocationOverview } from "./allocation";
import {
  Comparison,
  type HeroHistory,
  type HeroPeriod,
  HistoryOverview,
  observedHistory,
  type PeriodComparison,
} from "./history";
import { tr } from "./i18n";

type Portfolio = NaviExtension.PortfolioSummary;

export type HeroProps = {
  data: Portfolio;
  scope: NaviExtension.Scope;
  active: boolean;
  /** The displayed range, which trails `period` while a new one is read. */
  history: HeroHistory | undefined;
  period: HeroPeriod;
  changePeriod: (period: HeroPeriod) => void;
  canHistory: boolean;
  canComplete: boolean;
  historyLoading: boolean;
  historyError: string | null;
  historyRetry: () => void;
  todayChange: NaviExtension.AssetHistoryBreakdownResult | null;
};

function knownBalance(data: Portfolio): boolean {
  return (
    data.has_values &&
    [data.cash_subtotal, data.holdings_subtotal, data.debt_subtotal].some(
      (subtotal) => subtotal.minor !== null,
    )
  );
}

/** One change stands under the total: the selected range's. Today's own change
 * and its sources open beneath it, and lead only while no range is known. */
function TodayChange(props: {
  result: NaviExtension.AssetHistoryBreakdownResult | null;
  period: JSX.Element;
}) {
  const expanded = signal(false);
  return () => {
    const result = props.result;
    const c = result?.contributions;
    if (result?.status !== "complete" || result.change_minor === null || !c) {
      return props.period;
    }
    const sum = (...values: string[]) => values.reduce((total, v) => total + BigInt(v), 0n);
    const change = BigInt(result.change_minor);
    const parts = [
      [tr("行情"), sum(c.investment_minor, c.exchange_minor)],
      [tr("收支"), sum(c.income_minor, c.spending_minor)],
      [tr("其他"), sum(c.openings_minor, c.adjustments_minor)],
    ].filter(([, value]) => value !== 0n) as [string, bigint][];
    if (change === 0n && !parts.length) {
      return props.period;
    }
    const tone = (value: bigint) => (value > 0n ? "gain" : value < 0n ? "loss" : "muted");
    const today = parts.length === 1 ? tr("今日 · %{source}", { source: parts[0][0] }) : tr("今日");
    const rows: [string, bigint][] = [
      ...(props.period ? ([[today, change]] as [string, bigint][]) : []),
      ...(parts.length > 1 ? parts : []),
    ];
    const lead = props.period ?? (
      <View style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 6 }}>
        <DesignText variant="subhead" tone="muted">
          {today}
        </DesignText>
        <DesignText numeric variant="subhead" tone={tone(change)}>
          {displayAmount(change.toString(), "CNY", true)}
        </DesignText>
      </View>
    );
    return (
      <View testID="asset-today-change">
        <Reveal
          open={rows.length > 0 && expanded()}
          gap={4}
          content={
            <Stack gap={6}>
              {rows.map(([label, value]) => (
                <View
                  style={{
                    flexDirection: "row",
                    justifyContent: "space-between",
                    flexWrap: "wrap",
                    gap: 6,
                  }}
                >
                  <Caption text={label} />
                  <DesignText numeric variant="subhead" tone={tone(value)}>
                    {displayAmount(value.toString(), "CNY", true)}
                  </DesignText>
                </View>
              ))}
            </Stack>
          }
        >
          <Button
            testID="extension-action-today-change"
            accessibilityState={{ expanded: rows.length > 0 && expanded() }}
            disabled={!rows.length}
            onPress={() => expanded.set(!expanded())}
            activeStyle={pressed("row")}
            style={{
              flexDirection: "row",
              alignItems: "center",
              gap: 6,
              minHeight: rows.length ? 40 : 0,
              backgroundColor: "transparent",
            }}
          >
            <View style={{ flexShrink: 1 }}>{lead}</View>
            {rows.length > 0 && <DisclosureChevron expanded={expanded()} size={13} />}
          </Button>
        </Reveal>
      </View>
    );
  };
}

export function PortfolioTotals(props: HeroProps): JSX.Element {
  const data = () => props.data;
  const partial = computed(() => data().missing_currencies.length > 0);
  const known = computed(() => knownBalance(data()));
  const unverified = computed(() =>
    [data().accounts, data().debts].some((page) =>
      page.items.some(
        (row) =>
          row.balance_minor !== null && !row.checked_day && (row.currency === "CNY" || row.fx_day),
      ),
    ),
  );
  const points = computed(() => observedHistory(props.history));
  const hasTrend = () => points().filter((point) => point.minor !== null).length >= 2;
  // Keep the gesture surface under the finger when a multi-line breakdown
  // gives way to a single date. Never measure the replacement as the baseline.
  const changeHeight = signal(0);
  const settle = reflowOnChange(() => String(hasTrend() || props.historyLoading));
  const inspection = signal<Inspection | null>(null);
  const past = computed(() => {
    const point = inspection();
    return point && point.key === props.history?.period && point.day !== data().day && hasTrend()
      ? points().find((row) => row.day === point.day)
      : undefined;
  });
  const comparison = computed<PeriodComparison | null>(() => {
    if (props.canHistory) {
      const start = points()[0];
      const end = past() ?? points().at(-1);
      return start?.minor == null || end?.minor == null || start.day === end.day
        ? null
        : {
            value: (BigInt(end.minor) - BigInt(start.minor)).toString(),
            from: start.day,
            baseline: start.minor,
            day: end.day,
            currency: data().currency,
            // Name the range only when it is fully observed and still current.
            label:
              !past() && props.history?.period !== "all" && start.day === props.history?.from
                ? ASSET_PERIODS.find((item) => item.value === props.history?.period)?.label
                : undefined,
          };
    }
    const row = data().comparison;
    return row
      ? {
          value: row.change_minor,
          from: row.from,
          baseline: row.start_minor,
          day: data().day,
          currency: data().currency,
        }
      : null;
  });
  const change = () => {
    const value = comparison();
    return value ? <Comparison {...value} /> : null;
  };
  const action = AssetActions();
  return (
    <Section>
      <View ref={settle}>
        <FocusBand gap={8}>
          {known() ? (
            <Stack gap={2}>
              <View
                style={{
                  flexDirection: "row",
                  justifyContent: "space-between",
                  alignItems: "center",
                  flexWrap: "wrap",
                  gap: 4,
                  // The link keeps its 48 pt target inside the card's inset.
                  marginTop: -12,
                }}
              >
                <DesignText variant="label" tone="muted">
                  {past() ? tr("历史估算净资产") : partial() ? tr("可折算净资产") : tr("净资产")}
                </DesignText>
                <Button
                  testID="extension-action-hero-full-history"
                  accessibilityLabel={tr("查看净资产历史")}
                  onPress={() =>
                    action(
                      past()
                        ? {
                            type: "open-page",
                            route: "history-at",
                            params: { day: past()?.day ?? "" },
                          }
                        : { type: "open-asset-tool", tool: "asset-history" },
                    )
                  }
                  activeStyle={pressed("row")}
                  style={{
                    minHeight: 48,
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 3,
                    backgroundColor: "transparent",
                  }}
                >
                  <View sharedBounds="asset:history">
                    <DesignText variant="subhead" tone="accent">
                      {tr("历史")}
                    </DesignText>
                  </View>
                  <DesignIcon icon="chevron" size={15} tone="muted" />
                </Button>
              </View>
              <MoneyMetric
                minor={past() ? (past()?.minor ?? null) : data().net_minor}
                currency={data().currency}
                scale="display"
                testID="asset-net-worth"
              />
              <View
                style={{
                  minHeight:
                    hasTrend() || props.historyLoading
                      ? Math.max(20 * fontScale(), past() ? changeHeight() : 0)
                      : 0,
                  justifyContent: "center",
                }}
              >
                {past() ? (
                  <View
                    style={{
                      flexDirection: "row",
                      flexWrap: "wrap",
                      alignItems: "baseline",
                      columnGap: 12,
                    }}
                  >
                    <DesignText
                      testID="trend-date"
                      accessibilityLabel={past()?.day}
                      tone="accent"
                      variant="subhead"
                    >
                      {civilDate(past()?.day ?? data().day, undefined, true, true)}
                      {past()?.minor === null ? tr(" · 当日缺少估值") : ""}
                    </DesignText>
                    {change() ?? (
                      <Caption text={past()?.minor === null ? tr("无法比较") : tr("区间起点")} />
                    )}
                  </View>
                ) : (
                  <View onLayout={(event) => changeHeight.set(event.bounds.size.height)}>
                    <TodayChange result={props.todayChange} period={change()} />
                  </View>
                )}
              </View>
            </Stack>
          ) : (
            <View testID="asset-net-worth">
              <DesignText variant="headline">
                {data().has_values ? tr("暂无可折算的资产或负债金额。") : tr("未设置起始余额")}
              </DesignText>
            </View>
          )}
          <If when={props.canHistory && known()}>
            <HistoryOverview
              points={points()}
              period={props.history?.period ?? props.period}
              complete={data().watchlist !== undefined && props.canComplete}
              requested={props.period}
              changePeriod={props.changePeriod}
              loading={props.historyLoading}
              error={props.historyError}
              retry={props.historyRetry}
              available={hasTrend()}
              inspection={inspection}
            />
          </If>
          {data().has_values && !known() && (
            <ActionRow
              sharedTitle="asset:history"
              label={tr("查看净资产历史")}
              id="hero-full-history"
              run={{ type: "open-asset-tool", tool: "asset-history" }}
            />
          )}
          {past() && (
            <Stack gap={8} testID="asset-current">
              <Hairline />
              <View
                style={{
                  flexDirection: "row",
                  flexWrap: "wrap",
                  alignItems: "baseline",
                  justifyContent: "space-between",
                  gap: 6,
                }}
              >
                <DesignText variant="headline">{tr("当前资产")}</DesignText>
                <Caption text={civilDate(data().day, undefined, true)} />
              </View>
            </Stack>
          )}
          {!past() && unverified() && (
            <Caption text={tr("合计含未核对账户的账面变动。核对余额后估算更准确。")} />
          )}
          {partial() && (
            <Caption
              text={tr("缺少 %{v} 汇率，相关金额按原币展示，暂不计入合计。", {
                v: data().missing_currencies.join(tr("、")),
              })}
            />
          )}
          {data().missing_currencies.length > 0 && (
            <Stack gap={0}>
              {data()
                .missing_currencies.filter((c) => c === "USD" || c === "HKD")
                .map((currency, i) => (
                  <Stack gap={0}>
                    {i > 0 && <Hairline />}
                    <ActionRow
                      label={tr("查看 %{currency} 汇率", { currency })}
                      id={`missing-rate-${currency.toLowerCase()}`}
                      run={{ type: "open-missing-portfolio-rate", currency }}
                    />
                  </Stack>
                ))}
            </Stack>
          )}
        </FocusBand>
      </View>
      <View style={{ gap: 4, paddingTop: 6 }}>
        {known() && data().debts.total > 0 && <PortfolioBalance data={data()} />}
        <AllocationOverview
          scope={props.scope}
          active={props.active}
          allocation={data().allocation}
        />
      </View>
    </Section>
  );
}

/** Both sides of the total on one quiet line, above how the assets are split. */
function PortfolioBalance(props: { data: Portfolio }): JSX.Element {
  return () => {
    const { data } = props;
    const partial = data.missing_currencies.length > 0;
    const assetsKnown =
      data.cash_subtotal.minor !== null ||
      data.holdings_subtotal.minor !== null ||
      (data.cash_subtotal.missing_currencies.length === 0 &&
        data.holdings_subtotal.missing_currencies.length === 0);
    const debtKnown =
      data.debt_subtotal.minor !== null || data.debt_subtotal.missing_currencies.length === 0;
    const balances = [
      {
        label: partial ? tr("可折算资产合计") : tr("资产合计"),
        amount: assetsKnown ? displayAmount(data.assets_minor, data.currency) : "—",
      },
      {
        label: partial ? tr("可折算负债合计") : tr("负债合计"),
        amount: debtKnown ? displayAmount(data.debt_minor, data.currency) : "—",
      },
    ];
    return (
      <View style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 20, rowGap: 4 }}>
        {balances.map((row) => (
          <View style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 6 }}>
            <DesignText variant="caption" tone="muted">
              {row.label}
            </DesignText>
            <DesignText numeric variant="callout">
              {row.amount}
            </DesignText>
          </View>
        ))}
      </View>
    );
  };
}
