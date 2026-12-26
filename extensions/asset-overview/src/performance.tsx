import { ActionRow, Caption, HistoryDisclosure, InfoRow, Stack } from "naviwealth-sdk/assets/ui";
import { ReadoutSlot } from "naviwealth-sdk/charts/readout";
import { type Inspection, InteractiveTrend } from "naviwealth-sdk/charts/trend";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount, percentTenths } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignText,
  DisclosureChevron,
  Heatmap,
  palette,
  pressed,
  SelectRow,
  selectionHaptic,
  seriesSelection,
} from "naviwealth-sdk/ui";
import { computed, createMotion, effect, fontScale, type JSX, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { Contribution, magnitude, peak } from "./contribution-row";
import { interval } from "./history";
import { tr } from "./i18n";
import { useMovement } from "./movement";
import type { AnalysisState } from "./net-worth-changes";

function ComparisonPlot(props: { data: Performance; state: AnalysisState }) {
  const selected = props.state.benchmark;
  const picking = signal(false);
  const p = palette();
  const index = () =>
    Math.max(
      0,
      props.data.comparisons.findIndex(([, , id]) => id === selected()),
    );
  const benchmark = () => props.data.comparisons[index()];
  const key = computed(() =>
    JSON.stringify([props.data.series[0][0], props.data.series.at(-1)?.[0], benchmark()?.[2]]),
  );
  const cursor = seriesSelection<Inspection | null>(key, null);
  const reading = computed(
    () =>
      props.data.series.find(([day]) => day === cursor()?.day) ??
      props.data.series[props.data.series.length - 1],
  );
  const movement = useMovement();
  // Reserve the longest readout before scrubbing, never wrap in response to a quote.
  const inline = computed(() => {
    if (!benchmark()) {
      return false;
    }
    const available = windowSize().width / fontScale() - 40;
    const name = Array.from(benchmark()[0]).reduce(
      (n, c) => n + (c.charCodeAt(0) > 127 ? 14 : 8),
      0,
    );
    const digits = props.data.series.reduce(
      (n, [, row]) => Math.max(n, row[0].length, row[index() + 1].length),
      0,
    );
    return available >= 180 + name + digits * 16 + (props.data.comparisons.length > 1 ? 24 : 0);
  });
  function legend(compare: boolean) {
    const value = () => reading()[1][compare ? index() + 1 : 0];
    const label = () =>
      compare ? benchmark()?.[0] : cursor() ? civilDate(reading()[0]) : tr("组合");
    return (
      <ReadoutSlot variant="callout">
        <View style={{ flexDirection: "row", alignItems: "center", gap: 5 }}>
          <View style={{ flexDirection: "row", gap: 3 }}>
            {compare ? (
              [0, 1, 2].map(() => (
                <View style={{ width: 5, height: 2, backgroundColor: p().caution }} />
              ))
            ) : (
              <View style={{ width: 21, height: 2, backgroundColor: p().accent }} />
            )}
          </View>
          <View style={{ flex: 1, minWidth: 0 }}>
            <DesignText
              fit
              variant="subhead"
              accessibilityLabel={compare || cursor() ? label() : tr("时间加权收益率")}
            >
              {label()}
            </DesignText>
          </View>
          <DesignText numeric variant="callout" tone={movement(value())}>
            {percentTenths(value())}
          </DesignText>
          <If when={compare && props.data.comparisons.length > 1}>
            <DisclosureChevron expanded={picking()} />
          </If>
        </View>
      </ReadoutSlot>
    );
  }
  return (
    <Stack gap={4}>
      <View
        style={{
          flexDirection: inline() ? "row" : "column",
          alignItems: inline() ? "center" : "stretch",
          gap: inline() ? 18 : 4,
        }}
      >
        <View style={{ width: inline() ? ("43%" as const) : undefined }}>{legend(false)}</View>
        <If when={benchmark()}>
          <View style={{ flex: inline() ? 1 : undefined, minWidth: 0 }}>
            <If when={props.data.comparisons.length > 1} else={legend(true)}>
              <Button
                testID="extension-action-compare-picker"
                accessibilityLabel={tr("对比标的")}
                accessibilityState={{ expanded: picking() }}
                activeStyle={pressed("row")}
                style={{ minHeight: 44, justifyContent: "center", backgroundColor: "transparent" }}
                onPress={() => picking.set(!picking())}
              >
                {legend(true)}
              </Button>
            </If>
          </View>
        </If>
      </View>
      <View style={{ marginHorizontal: -6 }}>
        <InteractiveTrend
          label={benchmark() ? tr("组合与同期单价涨跌") : tr("时间加权收益率")}
          sparse
          compact
          height={168}
          connect_observed
          selectionKey={key()}
          headline={cursor}
          points={props.data.series.map(([day, row]) => ({
            day,
            value: Number(row[0]),
            comparison: benchmark() ? Number(row[index() + 1]) : undefined,
            amount:
              percentTenths(row[0]) + (benchmark() ? ` / ${percentTenths(row[index() + 1])}` : ""),
          }))}
        />
      </View>
      <If when={picking() && props.data.comparisons.length > 1}>
        <Each of={props.data.comparisons} key="index">
          {(item, i) => (
            <SelectRow
              id={`compare-${i()}`}
              title={item()[0]}
              value={percentTenths(item()[1])}
              selected={index() === i()}
              onPress={() => {
                if (i() !== index()) {
                  selectionHaptic();
                }
                props.state.compare(item()[2]);
                picking.set(false);
              }}
            />
          )}
        </Each>
      </If>
    </Stack>
  );
}

type Performance = NonNullable<NaviExtension.AssetHistoryBreakdownResult["performance"]>;

function ProfitRows(props: {
  openHolding: (id: string) => void;
  currency: string;
  rows: Performance["contributors"];
  total: string;
}) {
  const rows = computed(() => {
    const values = props.rows.slice().sort((a, b) => {
      const diff = magnitude(b[1]) - magnitude(a[1]);
      return diff > 0n ? 1 : diff < 0n ? -1 : 0;
    });
    const remainder = values.reduce((n, [, v]) => n - BigInt(v), BigInt(props.total));
    if (remainder !== 0n) {
      values.push([tr("其余标的合计"), String(remainder), ""]);
    }
    return values;
  });
  const scale = computed(() => peak(rows().map((r) => r[1])));
  return (
    <Stack gap={0}>
      <Each of={rows()} key={(r, i) => `${i}:${r[0]}`}>
        {(row) => (
          <Contribution
            run={row()[2] ? () => props.openHolding(row()[2]) : undefined}
            id={`performance-holding-${row()[2]}`}
            currency={props.currency}
            label={row()[0]}
            minor={row()[1]}
            peak={scale()}
          />
        )}
      </Each>
    </Stack>
  );
}

function calendarSummary(data: Performance) {
  let wins = 0,
    losses = 0;
  for (const row of data.daily) {
    const amount = BigInt(row.profit_minor);
    if (amount > 0n) {
      wins++;
    }
    if (amount < 0n) {
      losses++;
    }
  }
  return tr("%{wins} 盈 · %{losses} 亏", { wins, losses });
}

function ProfitCalendar(props: {
  openHolding: (id: string) => void;
  openDay: (day: string) => void;
  currency: string;
  state: AnalysisState;
  data: Performance;
  from: string;
  to: string;
}) {
  const selected = props.state.day;
  const days = computed(() => new Map(props.data.daily.map((row) => [row.day, row] as const)));
  const current = () => days().get(selected()) ?? props.data.daily.at(-1);
  const tone = useMovement();
  const points = computed(() => {
    let peak = 1n;
    for (const { profit_minor: amount } of props.data.daily) {
      const v = magnitude(amount);
      if (v > peak) {
        peak = v;
      }
    }
    const result = [];
    for (let i = 0; i < 62; i++) {
      const day = shiftDay(props.to, -i);
      if (day <= props.from) {
        break;
      }
      const row = days().get(day);
      if (!row) {
        result.push({ day, value: null });
      } else {
        const amount = BigInt(row.profit_minor);
        result.push({
          day,
          value: amount === 0n ? 0 : 25 + Number((magnitude(row.profit_minor) * 75n) / peak),
          tone: tone(amount),
          label: displayAmount(row.profit_minor, props.currency, true),
        });
      }
    }
    return result.reverse();
  });
  return (
    <Stack gap={8}>
      <If when={current()}>
        {(row) => (
          <View
            testID="profit-selected"
            style={{
              flexDirection: "row",
              alignItems: "baseline",
              gap: 10,
              flexWrap: "wrap",
              justifyContent: "space-between",
            }}
          >
            <DesignText variant="headline">{civilDate(row().day)}</DesignText>
            <DesignText numeric variant="title" tone={tone(row().profit_minor)}>
              {displayAmount(row().profit_minor, props.currency, true)}
            </DesignText>
          </View>
        )}
      </If>
      <Heatmap
        rolling
        actionPrefix="profit"
        label={
          props.from < shiftDay(props.to, -62)
            ? interval(points()[0].day, props.to)
            : calendarSummary(props.data)
        }
        unit=""
        points={points()}
        max={100}
        selected={current()?.day}
        onDay={selected.set}
      />
      <If when={current()}>
        {(row) => (
          <Stack gap={0}>
            <If
              when={row().leaders.length === 1 && row().leaders[0][1] === row().profit_minor}
              else={
                <ProfitRows
                  openHolding={props.openHolding}
                  currency={props.currency}
                  total={row().profit_minor}
                  rows={row().leaders}
                />
              }
            >
              <ActionRow
                id="profit-leader"
                label={row().leaders[0]?.[0] ?? ""}
                run={() => props.openHolding(row().leaders[0][2])}
              />
            </If>
            <If when={row().traded}>
              <ActionRow
                label={tr("当日交易")}
                id="profit-trades"
                run={() => props.openDay(row().day)}
              />
            </If>
          </Stack>
        )}
      </If>
    </Stack>
  );
}

export function PerformanceDetails(props: {
  openHolding: (id: string) => void;
  openDay: (day: string) => void;
  currency: string;
  historical?: string;
  reset?: () => void;
  state: AnalysisState;
  data: Performance;
  from: string;
  to: string;
  range?: () => JSX.Element;
}) {
  const open = props.state.panel;
  const change = createMotion();
  const amount = computed(() => props.data.profit_minor);
  let previous = amount();
  effect(() => {
    if (amount() !== previous) {
      previous = amount();
      void change.play("fadeIn", { duration: 160 });
    }
  });
  const leader = computed(() => {
    const rows = props.data.contributors;
    const first = rows.reduce<Performance["contributors"][number] | undefined>(
      (best, row) => (!best || magnitude(row[1]) > magnitude(best[1]) ? row : best),
      undefined,
    );
    if (!first || open() === "impact") {
      return undefined;
    }
    const name = first[0];
    if (name.length > 16) {
      return undefined;
    }
    const summary = `${name}  ${displayAmount(first[1], props.currency, true)}`;
    return (rows.length === 1 && first[1] === props.data.profit_minor) ||
      summary.length > 23 ||
      windowSize().width / fontScale() < 360
      ? name
      : summary;
  });
  const help = signal(false);
  const toggle = (key: "impact" | "days" | "metrics") => open.set(open() === key ? null : key);
  const movement = useMovement();
  const share = (minor: string) =>
    percentTenths(
      String(
        (BigInt(minor) * 1000n + BigInt(props.data.closing_minor) / 2n) /
          BigInt(props.data.closing_minor),
      ),
    ).replace(/^\+/, "");
  return (
    <Stack gap={8}>
      <Stack gap={8}>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            minHeight: 48,
            marginVertical: -10,
            gap: 8,
          }}
        >
          <View style={{ flex: 1, minWidth: 0 }}>
            <DesignText tone="muted" variant="subhead" fit>
              {props.historical
                ? tr("截至 %{day}", { day: civilDate(props.historical, undefined, false, true) })
                : tr("区间盈亏（含汇率）")}
            </DesignText>
          </View>
          <If when={props.historical}>
            <Action
              id="performance-latest"
              label={tr("回到最新")}
              variant="inline"
              size="compact"
              run={() => props.reset?.()}
            />
          </If>
        </View>
        <View style={change.style}>
          <DesignText fit numeric variant="display" tone={movement(props.data.profit_minor)}>
            {displayAmount(props.data.profit_minor, props.currency, true)}
          </DesignText>
        </View>
        <If
          when={props.data.series.length > 0}
          else={
            <InfoRow label={tr("时间加权收益率")} value={percentTenths(props.data.twr_tenths)} />
          }
        >
          <ComparisonPlot state={props.state} data={props.data} />
        </If>
        {props.range?.()}
      </Stack>
      <Stack gap={0}>
        <HistoryDisclosure
          id="returns-impact"
          title={tr("持仓贡献")}
          value={leader()}
          expanded={open() === "impact"}
          toggle={() => toggle("impact")}
        >
          <If when={open() === "impact"}>
            <Stack gap={6}>
              <If
                when={props.data.contributors.length > 0}
                else={<Caption text={tr("区间内没有盈亏变动")} />}
              >
                <ProfitRows
                  openHolding={props.openHolding}
                  currency={props.currency}
                  total={props.data.profit_minor}
                  rows={props.data.contributors}
                />
              </If>
            </Stack>
          </If>
        </HistoryDisclosure>
        <If when={props.data.daily.length > 0}>
          <HistoryDisclosure
            id="returns-days"
            title={tr("盈亏日历")}
            value={open() === "days" ? undefined : calendarSummary(props.data)}
            expanded={open() === "days"}
            toggle={() => toggle("days")}
          >
            <If when={open() === "days"}>
              <ProfitCalendar
                openHolding={props.openHolding}
                openDay={props.openDay}
                currency={props.currency}
                state={props.state}
                data={props.data}
                from={props.from}
                to={props.to}
              />
            </If>
          </HistoryDisclosure>
        </If>
        <HistoryDisclosure
          id="performance-details"
          title={tr("更多指标")}
          expanded={open() === "metrics"}
          toggle={() => toggle("metrics")}
        >
          <InfoRow
            label={tr("净投入")}
            value={displayAmount(props.data.net_flow_minor, props.currency, true)}
          />
          <InfoRow label={tr("最大回撤")} value={percentTenths(props.data.drawdown_tenths)} />
          <InfoRow
            label={tr("资金加权年化收益率")}
            value={props.data.xirr_tenths === null ? "—" : percentTenths(props.data.xirr_tenths)}
            valueTone={movement(props.data.xirr_tenths)}
          />

          <If when={props.data.xirr_tenths !== null && props.from > shiftDay(props.to, -365)}>
            <Caption text={tr("区间不足一年，年化收益率可能放大短期波动。")} />
          </If>
          <If when={props.data.largest.length > 1}>
            <DesignText variant="headline">{tr("期末集中度")}</DesignText>
            <Each of={props.data.largest} key={(r, i) => `${i}:${r[0]}`}>
              {(row) => (
                <ActionRow
                  id={`largest-${row()[2]}`}
                  label={row()[0]}
                  value={share(row()[1])}
                  run={() => props.openHolding(row()[2])}
                />
              )}
            </Each>
          </If>
          <HistoryDisclosure
            id="performance-help"
            title={tr("计算说明")}
            expanded={help()}
            toggle={() => help.set(!help())}
          >
            <Caption text={interval(props.from, props.to)} />
            <Caption text={tr("组合曲线为时间加权收益率，区间盈亏包含汇率影响。")} />
            <If when={props.data.comparisons.length > 0}>
              <Caption text={tr("同期单价涨跌 · %{unit}，未复权", { unit: props.currency })} />
            </If>
            <If when={props.data.largest.length > 1}>
              <Caption text={tr("按期末证券市值计算，列出占比最高的三项。")} />
            </If>
            <If when={props.data.daily.length > 0}>
              <Caption
                text={tr("展示区间末尾最多 62 天。空白日无持仓报价、相关汇率更新或交易。")}
              />
            </If>
          </HistoryDisclosure>
        </HistoryDisclosure>
      </Stack>
    </Stack>
  );
}
