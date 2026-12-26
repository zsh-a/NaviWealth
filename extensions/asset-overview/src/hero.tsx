import { ActionRow, AssetActions, Caption, MoneyMetric, Stack } from "naviwealth-sdk/assets/ui";
import { narrowReadout, ReadoutSlot } from "naviwealth-sdk/charts/readout";
import type { Inspection } from "naviwealth-sdk/charts/trend";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount } from "naviwealth-sdk/money";
import { useQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  DesignIcon,
  DesignText,
  DisclosureChevron,
  Hairline,
  palette,
  pressed,
  QueryContent,
  reflowOnChange,
  TaskSheet,
} from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, signal, View } from "nsh";
import { Button, Menu, MenuItem } from "nsh/base";
import { BalanceSheet } from "./balance-sheet";
import { Contribution, peak } from "./contribution-row";
import {
  Comparison,
  type HeroHistory,
  type HeroPeriod,
  HistoryOverview,
  type HistoryPoint,
  interval,
  type PeriodComparison,
} from "./history";
import { tr } from "./i18n";
import { useMovement } from "./movement";
import { changeParts } from "./net-worth-changes";

type Portfolio = NaviExtension.PortfolioSummary;

export type HeroProps = {
  data: Portfolio;
  inspection: Signal<Inspection | null>;
  scope: NaviExtension.Scope;
  active: boolean;
  checkValuation: () => void;
  points: HistoryPoint[];
  changeCurrency: (unit: NaviExtension.CurrencyCode) => void;
  /** The displayed range, which trails `period` while a new one is read. */
  history: HeroHistory | undefined;
  period: HeroPeriod;
  changePeriod: (period: HeroPeriod) => void;
  canHistory: boolean;
  canReadFullHistory: boolean;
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

function ChangeSummary(props: {
  overview?: NaviExtension.Command;
  data: NaviExtension.AssetHistoryBreakdownResult;
  close: () => void;
}) {
  const action = AssetActions();
  const rows = computed(() =>
    changeParts(props.data.contributions).filter(([, value]) => value && value !== "0"),
  );
  const max = computed(() => peak(rows().map(([, value]) => value ?? "0")));
  return (
    <Stack gap={4}>
      <DesignText variant="subhead" tone="muted">
        {interval(props.data.from, props.data.to)}
      </DesignText>
      <MoneyMetric
        minor={props.data.change_minor}
        currency={props.data.currency}
        signed
        scale="lead"
        testID="change-amount"
      />
      <If when={!props.data.contributions}>
        <Caption
          text={
            props.data.missing_currencies.length
              ? tr("缺少汇率：%{v}", { v: props.data.missing_currencies.join(tr("、")) })
              : tr("区间估值不完整")
          }
        />
      </If>
      <If when={!!props.data.contributions && !rows().length}>
        <Caption text={tr("区间无变化")} />
      </If>
      <Each of={rows()} key={(item) => item[0]}>
        {(part) => (
          <Contribution
            label={part()[0]}
            minor={part()[1] ?? "0"}
            currency={props.data.currency}
            peak={max()}
            neutral={part()[2] === "opening" || part()[2] === "adjustment"}
          />
        )}
      </Each>
      <ActionRow
        label={tr("查看资产分析")}
        id="change-analysis"
        run={() => {
          const { from, to } = props.data;
          const destination = props.overview ?? {
            type: "open-page" as const,
            route: "history",
            params: { from, to },
          };
          props.close();
          action(destination);
        }}
      />
    </Stack>
  );
}

/** The range's change and today's change open the same dated breakdown. */
function Changes(props: {
  currency: string;
  today: NaviExtension.AssetHistoryBreakdownResult | null;
  showToday: () => void;
  period: JSX.Element;
}) {
  const movement = useMovement();
  const today = () => {
    const result = props.today;
    return result?.status === "complete" && result.change_minor && result.change_minor !== "0"
      ? result.change_minor
      : null;
  };
  return (
    <View
      style={{
        flexDirection: narrowReadout() ? "column" : "row",
        alignItems: narrowReadout() ? "flex-start" : "center",
        columnGap: 12,
      }}
    >
      {props.period}
      <If when={today()}>
        {(value) => (
          <Button
            testID="asset-today-change"
            activeStyle={pressed("row")}
            onPress={props.showToday}
            style={{
              flexDirection: "row",
              minHeight: 44,
              backgroundColor: "transparent",
              alignItems: "center",
              gap: 5,
            }}
          >
            <DesignText variant="subhead" tone="muted">
              {tr("今日")}
            </DesignText>
            <DesignText numeric variant="subhead" tone={movement(value())}>
              {displayAmount(value(), props.currency, true)}
            </DesignText>
            <DesignIcon icon="chevron" size={12} tone="muted" />
          </Button>
        )}
      </If>
    </View>
  );
}

export function PortfolioTotals(props: HeroProps): JSX.Element {
  const data = () => props.data;
  const partial = computed(() => data().missing_currencies.length > 0);
  const known = computed(() => knownBalance(data()));
  const unverified = () =>
    data().unchecked_count > 0 || data().cost_count > 0 || !!data().stale_rates?.length;
  const canCheck = () => !past() && (unverified() || partial() || data().earlier_count > 0);
  const points = () => props.points;
  const byDay = computed(() => new Map(points().map((row) => [row.day, row] as const)));
  const hasTrend = computed(() => points().some((point, i) => i > 0 && point.minor !== null));
  const settle = reflowOnChange(() => String(hasTrend() || props.historyLoading));
  const inspection = props.inspection;
  const past = computed(() => {
    const point = inspection();
    return point && point.key === props.history?.period && point.day !== data().day && hasTrend()
      ? byDay().get(point.day)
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
  const sheet = signal<"range" | "day" | null>(null);
  const close = () => sheet.set(null);
  const range = useQuery<NaviExtension.AssetHistoryBreakdownResult>(
    "asset-overview",
    () => props.scope,
    () => {
      const current = comparison();
      return sheet() === "range" && current && props.canReadFullHistory
        ? {
            type: "asset-history-breakdown",
            currency: data().currency,
            period: props.history?.period ?? "month",
            end: current.day,
            page: { offset: 0, limit: 1 },
          }
        : null;
    },
    () => props.active,
  );
  const analysis = (): NaviExtension.Command => {
    const end = past();
    const period = props.history?.period ?? props.period;
    // A preset stays a preset even when its dates equal another one
    // (for example, year-to-date and the last 30 days on January 30).
    return period === "all" && !end
      ? { type: "open-asset-tool", tool: "asset-history-all" }
      : { type: "open-page", route: "history-at", params: { day: end?.day ?? data().day, period } };
  };
  const change = () => {
    const value = comparison();
    if (!value) {
      return null;
    }
    const compact = !past() && hasTrend() && value.from === props.history?.from;
    if (!props.canReadFullHistory) {
      return <Comparison {...value} compact={compact} />;
    }
    return (
      <Button
        testID="extension-action-hero-comparison"
        activeStyle={pressed("row")}
        onPress={() => sheet.set("range")}
        style={{
          minHeight: 44,
          flexShrink: 1,
          minWidth: 0,
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          backgroundColor: "transparent",
        }}
      >
        <Comparison {...value} compact={compact} />
        <DesignIcon icon="chevron" size={12} tone="muted" />
      </Button>
    );
  };
  const action = AssetActions();
  const p = palette();
  const unit = () => data().currency;
  return (
    <View ref={settle}>
      <Stack gap={4}>
        {known() ? (
          <Stack gap={2}>
            <View
              style={{
                flexDirection: "row",
                justifyContent: "space-between",
                alignItems: "center",
                gap: 4,
                marginTop: -8,
              }}
            >
              <Button
                testID="asset-checks"
                onPress={props.checkValuation}
                disabled={!canCheck()}
                accessibilityLabel={canCheck() ? tr("估值核对") : undefined}
                activeStyle={pressed("row")}
                style={{
                  flex: 1,
                  minWidth: 0,
                  minHeight: 44,
                  backgroundColor: "transparent",
                  flexDirection: "row",
                  alignItems: "center",
                  gap: 3,
                }}
              >
                <DesignText fit variant="subhead" tone="body">
                  {past()
                    ? tr("历史估算净资产")
                    : partial()
                      ? tr("可折算净资产")
                      : unverified()
                        ? tr("估算净资产")
                        : tr("净资产")}
                </DesignText>
                <If when={canCheck()}>
                  <DesignIcon icon="chevron" size={14} tone="muted" />
                </If>
              </Button>
              <View style={{ flexDirection: "row", gap: 12, alignItems: "center" }}>
                <If when={unit() !== "CNY" || Object.keys(data().display_rates ?? {}).length > 0}>
                  <Menu
                    accessibilityLabel={tr("切换净资产显示币种")}
                    presentation="popover"
                    align="end"
                    offset={4}
                    margin={12}
                    popupStyle={{
                      minWidth: 152,
                      padding: 6,
                      borderRadius: 18,
                      backgroundColor: p().surface,
                      boxShadow: "0 8px 28px rgba(0,0,0,0.18)",
                    }}
                    trigger={
                      <View
                        testID="asset-display-unit"
                        style={{
                          minHeight: p().touch,
                          minWidth: p().touch,
                          flexDirection: "row",
                          gap: 4,
                          alignItems: "center",
                        }}
                      >
                        <DesignText variant="subhead" tone="body">
                          {unit()}
                        </DesignText>
                        <DisclosureChevron expanded={false} size={12} />
                      </View>
                    }
                  >
                    {(["CNY", "USD", "HKD"] as const).map((code) => (
                      <If when={code === "CNY" || data().display_rates?.[code]}>
                        <MenuItem
                          testID={`asset-unit-${code}`}
                          accessibilityLabel={code}
                          onSelect={() => props.changeCurrency(code)}
                          activeStyle={pressed("row")}
                          style={{
                            minHeight: p().touch,
                            paddingHorizontal: 12,
                            flexDirection: "row",
                            alignItems: "center",
                            justifyContent: "space-between",
                          }}
                        >
                          <DesignText variant="body">{code}</DesignText>
                          <If when={unit() === code}>
                            <DesignIcon icon="check" size={18} tone="accent" />
                          </If>
                        </MenuItem>
                      </If>
                    ))}
                  </Menu>
                </If>
                <Button
                  testID="extension-action-hero-full-history"
                  accessibilityLabel={tr("查看资产分析")}
                  onPress={() => action(analysis())}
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
                      {tr("分析")}
                    </DesignText>
                  </View>
                  <DesignIcon icon="chevron" size={15} tone="muted" />
                </Button>
              </View>
            </View>
            <View sharedBounds="asset:net-worth">
              <ReadoutSlot variant="display">
                <MoneyMetric
                  minor={past() ? (past()?.minor ?? null) : data().net_minor}
                  currency={unit()}
                  scale="display"
                  testID="asset-net-worth"
                />
              </ReadoutSlot>
            </View>
            <View
              style={{
                minHeight:
                  narrowReadout() &&
                  hasTrend() &&
                  props.todayChange?.change_minor &&
                  props.todayChange.change_minor !== "0"
                    ? 88
                    : 44,
                justifyContent: "center",
              }}
            >
              {past() ? (
                <View
                  style={{
                    flexDirection: narrowReadout() ? "column" : "row",
                    alignItems: narrowReadout() ? "flex-start" : "center",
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
                <Changes
                  currency={unit()}
                  today={props.todayChange}
                  showToday={() => sheet.set("day")}
                  period={change()}
                />
              )}
            </View>
          </Stack>
        ) : (
          <View testID="asset-net-worth">
            <DesignText variant="headline">
              {data().has_values ? tr("暂无可折算的资产或负债金额。") : tr("未设置起始余额")}
            </DesignText>
            <If when={unit() !== "CNY"}>
              <ActionRow
                label={tr("切换为人民币")}
                id="unit-reset"
                run={() => props.changeCurrency("CNY")}
              />
            </If>
          </View>
        )}
        <If when={props.canHistory && known()}>
          <HistoryOverview
            currency={unit()}
            points={points()}
            period={props.history?.period ?? props.period}
            canReadFullHistory={props.canReadFullHistory}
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
            label={tr("查看资产分析")}
            id="hero-full-history"
            run={analysis()}
          />
        )}
        <If when={data().has_values && (data().debt_minor !== "0" || data().debts.total > 0)}>
          <BalanceSheet data={data()} historical={!!past()} />
        </If>
        {partial() && (
          <Caption
            text={tr("缺少 %{v} 汇率，未计入合计", {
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
                    run={
                      unit() === currency
                        ? { type: "open-asset-tool", tool: "exchange-rates" }
                        : { type: "open-missing-portfolio-rate", currency }
                    }
                  />
                </Stack>
              ))}
          </Stack>
        )}
      </Stack>
      <TaskSheet
        id="change-summary"
        mode="compact"
        title={sheet() === "day" ? tr("今日变动") : tr("区间变动")}
        closeLabel={tr("关闭")}
        open={!!sheet() && props.active}
        close={close}
      >
        <If
          when={sheet() === "day" ? props.todayChange : null}
          else={
            <QueryContent
              query={range}
              render={(result) => (
                <ChangeSummary data={result()} overview={analysis()} close={close} />
              )}
            />
          }
        >
          {(result) => <ChangeSummary data={result()} close={close} />}
        </If>
      </TaskSheet>
    </View>
  );
}
