import { Caption, HistoryDisclosure, InfoRow, Stack } from "naviwealth-sdk/assets/ui";
import { ReadoutSlot } from "naviwealth-sdk/charts/readout";
import { type Inspection, InteractiveTrend } from "naviwealth-sdk/charts/trend";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount, percentTenths } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignText,
  FocusBand,
  Heatmap,
  SelectRow,
  seriesSelection,
} from "naviwealth-sdk/ui";
import { computed, type JSX, signal, View } from "nsh";
import { Contribution, magnitude, peak } from "./contribution-row";
import { interval } from "./history";
import { tr } from "./i18n";
import { useMovement } from "./movement";

function ComparisonPlot(props: { data: Performance }) {
  const selected = signal(0);
  const picking = signal(false);
  const index = () => (props.data.comparisons[selected()] ? selected() : 0);
  const benchmark = () => props.data.comparisons[index()];
  const key = computed(() =>
    JSON.stringify([props.data.series[0][0], props.data.series.at(-1)?.[0], benchmark()?.[0]]),
  );
  const cursor = seriesSelection<Inspection | null>(key, null);
  const reading = computed(
    () =>
      props.data.series.find(([day]) => day === cursor()?.day) ??
      props.data.series[props.data.series.length - 1],
  );
  const movement = useMovement();
  return (
    <Stack gap={4}>
      <ReadoutSlot variant="callout">
        <View style={{ flexDirection: "row", alignItems: "baseline", gap: 10 }}>
          <DesignText fit variant="subhead" tone="muted">
            {cursor() ? civilDate(reading()[0]) : tr("时间加权收益率")}
          </DesignText>
          <DesignText numeric variant="callout" tone={movement(reading()[1][0])}>
            {percentTenths(reading()[1][0])}
          </DesignText>
        </View>
      </ReadoutSlot>
      <InteractiveTrend
        label={tr("组合与同期单价涨跌")}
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
      <If when={benchmark()}>
        {(item) => (
          <InfoRow
            label={item()[0]}
            value={percentTenths(reading()[1][index() + 1])}
            valueTone={movement(reading()[1][index() + 1])}
          />
        )}
      </If>
      <If when={props.data.comparisons.length > 1}>
        <Action
          id="compare-picker"
          variant="inline"
          size="compact"
          label={picking() ? tr("收起") : tr("对比标的")}
          run={() => picking.set(!picking())}
        />
      </If>
      <If when={picking() && props.data.comparisons.length > 1}>
        <Each of={props.data.comparisons} key="index">
          {(item, i) => (
            <SelectRow
              id={`compare-${i()}`}
              title={item()[0]}
              value={percentTenths(item()[1])}
              selected={index() === i()}
              onPress={() => {
                selected.set(i());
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

function ProfitRows(props: { rows: [string, string][]; total: string }) {
  const rows = computed(() => {
    const values = props.rows.slice().sort((a, b) => {
      const diff = magnitude(b[1]) - magnitude(a[1]);
      return diff > 0n ? 1 : diff < 0n ? -1 : 0;
    });
    const remainder = values.reduce((n, [, v]) => n - BigInt(v), BigInt(props.total));
    if (remainder !== 0n) {
      values.push([tr("其余标的合计"), String(remainder)]);
    }
    return values;
  });
  const scale = computed(() => peak(rows().map((r) => r[1])));
  return (
    <Stack gap={0}>
      <Each of={rows()} key={(r, i) => `${i}:${r[0]}`}>
        {(row) => <Contribution label={row()[0]} minor={row()[1]} peak={scale()} />}
      </Each>
    </Stack>
  );
}

function ProfitCalendar(props: { data: Performance; from: string; to: string }) {
  const selected = seriesSelection<string>(() => `${props.from}:${props.to}`, "");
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
          label: displayAmount(row.profit_minor, "CNY", true),
        });
      }
    }
    return result.reverse();
  });
  return (
    <Stack gap={8}>
      <If when={current()}>
        {(row) => (
          <Stack gap={2} testID="profit-selected">
            <InfoRow
              label={civilDate(row().day)}
              value={displayAmount(row().profit_minor, "CNY", true)}
              valueTone={tone(row().profit_minor)}
            />
          </Stack>
        )}
      </If>
      <Heatmap
        actionPrefix="profit"
        label={points().length ? interval(points()[0].day, props.to) : tr("盈亏日历")}
        unit=""
        points={points()}
        max={100}
        selected={current()?.day}
        onDay={selected.set}
      />
      <View style={{ flexDirection: "row", gap: 16 }}>
        <DesignText tone={tone(1n)} variant="subhead">
          {tr("盈利 %{n} 天", {
            n: props.data.daily.filter((r) => BigInt(r.profit_minor) > 0n).length,
          })}
        </DesignText>
        <DesignText tone={tone(-1n)} variant="subhead">
          {tr("亏损 %{n} 天", {
            n: props.data.daily.filter((r) => BigInt(r.profit_minor) < 0n).length,
          })}
        </DesignText>
      </View>
      <If when={current()}>
        {(row) => (
          <If
            when={row().leaders.length === 1 && row().leaders[0][1] === row().profit_minor}
            else={<ProfitRows total={row().profit_minor} rows={row().leaders} />}
          >
            <Caption text={row().leaders[0]?.[0] ?? ""} />
          </If>
        )}
      </If>
    </Stack>
  );
}

export function PerformanceDetails(props: {
  data: Performance;
  from: string;
  to: string;
  range?: () => JSX.Element;
}) {
  const open = signal<"impact" | "days" | "metrics" | null>(null);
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
      <FocusBand gap={6}>
        <DesignText tone="muted" variant="subhead">
          {tr("区间盈亏（含汇率）")}
        </DesignText>
        <DesignText fit numeric variant="display" tone={movement(props.data.profit_minor)}>
          {displayAmount(props.data.profit_minor, "CNY", true)}
        </DesignText>
        <If
          when={props.data.series.length > 0}
          else={
            <InfoRow label={tr("时间加权收益率")} value={percentTenths(props.data.twr_tenths)} />
          }
        >
          <ComparisonPlot data={props.data} />
        </If>
        {props.range?.()}
      </FocusBand>
      <Stack gap={0}>
        <HistoryDisclosure
          id="returns-impact"
          title={tr("持仓贡献")}
          expanded={open() === "impact"}
          toggle={() => toggle("impact")}
        >
          <If when={open() === "impact"}>
            <Stack gap={6}>
              <If
                when={props.data.contributors.length > 0}
                else={<Caption text={tr("区间内没有盈亏变动")} />}
              >
                <ProfitRows total={props.data.profit_minor} rows={props.data.contributors} />
              </If>
              <If when={props.data.largest.length > 0}>
                <DesignText variant="headline">{tr("期末集中度")}</DesignText>
                <Each of={props.data.largest} key={(r, i) => `${i}:${r[0]}`}>
                  {(row) => <InfoRow label={row()[0]} value={share(row()[1])} />}
                </Each>
              </If>
            </Stack>
          </If>
        </HistoryDisclosure>
        <If when={props.data.daily.length > 0}>
          <HistoryDisclosure
            id="returns-days"
            title={tr("盈亏日历")}
            expanded={open() === "days"}
            toggle={() => toggle("days")}
          >
            <If when={open() === "days"}>
              <ProfitCalendar data={props.data} from={props.from} to={props.to} />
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
            value={displayAmount(props.data.net_flow_minor, "CNY", true)}
          />
          <InfoRow label={tr("最大回撤")} value={percentTenths(props.data.drawdown_tenths)} />
          <InfoRow
            label={tr("资金加权年化收益率")}
            value={props.data.xirr_tenths === null ? "—" : percentTenths(props.data.xirr_tenths)}
            valueTone={movement(props.data.xirr_tenths)}
          />
          <Caption text={interval(props.from, props.to)} />
          <If when={props.data.xirr_tenths !== null && props.from > shiftDay(props.to, -365)}>
            <Caption text={tr("区间不足一年，年化收益率可能放大短期波动。")} />
          </If>
          <If when={props.data.comparisons.length > 0}>
            <Caption text={tr("同期单价涨跌 · 折合人民币，未复权")} />
          </If>
          <If when={props.data.largest.length > 0}>
            <Caption text={tr("按期末证券市值计算，列出占比最高的三项。")} />
          </If>
          <If when={props.data.daily.length > 0}>
            <Caption text={tr("展示区间末尾最多 62 天。空白日无持仓报价、相关汇率更新或交易。")} />
          </If>
        </HistoryDisclosure>
      </Stack>
    </Stack>
  );
}
