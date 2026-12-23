import {
  ActionRow,
  ASSET_PERIODS,
  AssetActions,
  Caption,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { narrowReadout, ReadoutSlot } from "naviwealth-sdk/charts/readout";
import type { Inspection } from "naviwealth-sdk/charts/trend";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  DesignIcon,
  DesignText,
  DisclosureChevron,
  Hairline,
  palette,
  pressed,
  reflowOnChange,
  seriesSelection,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, signal, View } from "nsh";
import { Button, Menu, MenuItem } from "nsh/base";
import {
  Comparison,
  type HeroHistory,
  type HeroPeriod,
  HistoryOverview,
  observedHistory,
  type PeriodComparison,
  periodStart,
} from "./history";
import { tr } from "./i18n";
import { useMovement } from "./movement";

type Portfolio = NaviExtension.PortfolioSummary;

export type HeroProps = {
  events?: NaviExtension.AssetHistoryBreakdownResult["events"];
  data: Portfolio;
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

/** The full history opens on the range being read here. */
function historyRange(period: HeroPeriod, today: string): NaviExtension.Command {
  const from = periodStart(period, today);
  return from === null
    ? { type: "open-asset-tool", tool: "asset-history-all" }
    : { type: "open-page", route: "history", params: { from, to: today } };
}

function knownBalance(data: Portfolio): boolean {
  return (
    data.has_values &&
    [data.cash_subtotal, data.holdings_subtotal, data.debt_subtotal].some(
      (subtotal) => subtotal.minor !== null,
    )
  );
}

/** The range's change, and today's own beside it, on one line. */
function Changes(props: {
  today: NaviExtension.AssetHistoryBreakdownResult | null;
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
        alignItems: narrowReadout() ? "flex-start" : "baseline",
        columnGap: 12,
      }}
    >
      {props.period}
      <If when={today()}>
        {(value) => (
          <View
            testID="asset-today-change"
            style={{ flexDirection: "row", alignItems: "baseline", gap: 6 }}
          >
            <DesignText variant="subhead" tone="muted">
              {tr("今日")}
            </DesignText>
            <DesignText numeric variant="subhead" tone={movement(value())}>
              {displayAmount(value(), "CNY", true)}
            </DesignText>
          </View>
        )}
      </If>
    </View>
  );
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
  const settle = reflowOnChange(() => String(hasTrend() || props.historyLoading));
  const inspection = seriesSelection<Inspection | null>(() => props.history?.period, null);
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
  const p = palette();
  const unit = signal<"CNY" | "USD" | "HKD">("CNY");
  const rate = computed(() => {
    const code = unit();
    return code === "CNY" ? undefined : data().display_rates?.[code];
  });
  const amount = computed(() => {
    const quote = rate();
    if (!quote) {
      return data().net_minor;
    }
    const base = BigInt(data().net_minor);
    const divisor = BigInt(quote.rate_scaled);
    const scaled = ((base < 0n ? -base : base) * 1000000n + divisor / 2n) / divisor;
    return String(base < 0n ? -scaled : scaled);
  });
  return (
    <Section>
      <View ref={settle}>
        <View
          style={{
            gap: 8,
            backgroundImage: `linear-gradient(to bottom,${p().accent.slice(0, 7)}0a,${p().accent.slice(0, 7)}00)`,
            marginHorizontal: -16,
            paddingHorizontal: 16,
            paddingTop: 8,
          }}
        >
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
                <View style={{ flex: 1, minWidth: 0 }}>
                  <DesignText fit variant="label" tone="muted">
                    {past() && !rate()
                      ? tr("历史估算净资产")
                      : partial()
                        ? tr("可折算净资产")
                        : tr("净资产")}
                  </DesignText>
                </View>
                <View style={{ flexDirection: "row", gap: 12, alignItems: "center" }}>
                  <If when={!past() && Object.keys(data().display_rates ?? {}).length > 0}>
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
                            {rate() ? unit() : "CNY"}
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
                            onSelect={() => unit.set(code)}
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
                            <If when={(rate() ? unit() : "CNY") === code}>
                              <DesignIcon icon="check" size={18} tone="accent" />
                            </If>
                          </MenuItem>
                        </If>
                      ))}
                    </Menu>
                  </If>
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
                          : historyRange(props.history?.period ?? props.period, data().day),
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
              </View>
              <View
                sharedBounds={past() || !rate() || unit() === "CNY" ? "asset:net-worth" : undefined}
              >
                <ReadoutSlot variant="display">
                  <MoneyMetric
                    minor={past() ? (past()?.minor ?? null) : amount()}
                    currency={past() || !rate() ? data().currency : unit()}
                    scale="display"
                    testID="asset-net-worth"
                  />
                </ReadoutSlot>
              </View>
              <If when={rate()}>
                {(quote) => (
                  <ReadoutSlot variant="subhead" lines={narrowReadout() ? 2 : 1}>
                    <DesignText fit={!narrowReadout()} variant="subhead" tone="muted">
                      {past()
                        ? `${tr("历史估算净资产")} · ${data().currency}`
                        : tr("按 %{day} 汇率折算 · 走势与变动以人民币计", { day: quote().day })}
                    </DesignText>
                  </ReadoutSlot>
                )}
              </If>
              <ReadoutSlot variant="subhead" lines={narrowReadout() && hasTrend() ? 2 : 1}>
                {past() ? (
                  <View
                    style={{
                      flexDirection: narrowReadout() ? "column" : "row",
                      alignItems: narrowReadout() ? "flex-start" : "baseline",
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
                  <Changes today={props.todayChange} period={change()} />
                )}
              </ReadoutSlot>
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
              events={props.events}
              inspection={inspection}
            />
          </If>
          {data().has_values && !known() && (
            <ActionRow
              sharedTitle="asset:history"
              label={tr("查看净资产历史")}
              id="hero-full-history"
              run={historyRange(props.period, data().day)}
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
        </View>
      </View>
    </Section>
  );
}
