import {
  ActionRow,
  Caption,
  Choice,
  Facts,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, effect, signal, untracked, View } from "nsh";
import { change, chartValue, money, Pager, PERIODS, type Period, pointStatus } from "./common";

type History = NaviExtension.AssetHistoryResult;
function Trend(props: {
  data: History;
  comparison: boolean;
  requested: Period;
  pending: boolean;
}): JSX.Element {
  const inspected = signal<{ period: History["period"]; day: string } | null>(null);
  const displayedPeriod = computed(() => props.data.period);
  let priorPeriod = untracked(displayedPeriod);
  effect(() => {
    const period = displayedPeriod();
    if (period !== priorPeriod) {
      priorPeriod = period;
      inspected.set(null);
    }
  });
  const options = props.comparison
    ? [...PERIODS, { value: "comparison", label: "本次对比", shortLabel: "本期" }]
    : PERIODS;
  const complete = computed(() =>
    props.data.trend.map(({ day, net_minor }) => ({
      day,
      value: chartValue(net_minor),
      amount: net_minor === null ? null : money(net_minor),
    })),
  );
  const safe = computed(() => complete().every((point) => point.value !== null));
  const chartPoints = computed(() => (safe() && complete().length >= 2 ? complete() : []));
  const selectedDay = () => {
    const selection = inspected();
    return priorPeriod === displayedPeriod() &&
      selection?.period === displayedPeriod() &&
      complete().some((point) => point.day === selection.day)
      ? selection.day
      : props.data.latest?.day;
  };
  const chartStatus = () =>
    !safe()
      ? "金额超出图表的安全精度，原始金额见每日记录。"
      : complete().length < 2
        ? "完整估值不足，暂无法绘制趋势。"
        : null;
  return (
    <Section>
      <View style={{ minHeight: 60 }}>
        {() =>
          props.data.latest !== null ? (
            <MoneyMetric
              minor={props.data.latest.net_minor}
              currency="CNY"
              scale="display"
              caption={`${props.data.latest.day} · ${props.data.latest.net_minor === null ? pointStatus(props.data.latest) : "期末估算净资产"}`}
            />
          ) : (
            <Caption text="本区间没有账本历史。" />
          )
        }
      </View>
      <View style={{ minHeight: 20 }}>
        <Caption
          text={
            props.data.latest === null
              ? "—"
              : props.data.change_minor === null || props.data.baseline === null
                ? "期初或期末估值不完整，无法计算变化。"
                : `较 ${props.data.baseline.day}：${change(props.data.change_minor)}`
          }
        />
      </View>
      <Choice controlKey="history-period" label="期间" value={props.requested} options={options} />
      <Caption
        text={`${props.data.from} — ${props.data.to}${props.pending ? " · 上次结果" : ""}`}
      />
      <InteractiveTrend
        label="资产估算趋势"
        points={chartPoints()}
        status={chartStatus()}
        selectionKey={props.data.period}
        onSelectionChange={(day) => inspected.set({ period: props.data.period, day })}
        sparse={true}
        connect_observed={true}
      />
      <Caption text={`${props.data.complete_days} / ${props.data.points.total} 日完整估值`} />
      <If when={props.data.complete_days > props.data.trend.length}>
        <Caption text={`图表取 ${props.data.trend.length} 个代表日期（含首末）。`} />
      </If>
      <If when={props.data.complete_days !== props.data.points.total}>
        <Caption text="趋势仅连接完整估值日期。" />
      </If>
      <If when={props.data.latest !== null}>
        <ActionRow
          label="查看区间变化来源"
          subtitle={selectedDay()}
          action="history-breakdown"
          payload={{ end: selectedDay() ?? "" }}
          disabled={props.pending}
        />
      </If>
      <If
        when={
          props.data.first_record !== null &&
          props.data.period !== "week" &&
          props.data.period !== "month"
        }
      >
        <ActionRow label="请求此区间历史行情" action="history-refresh" disabled={props.pending} />
      </If>
    </Section>
  );
}

function Daily(props: { data: History; pending: boolean }): JSX.Element {
  return (
    <Section title="每日估值">
      <Stack gap={0}>
        {props.data.points.items.map((row, index) => (
          <>
            <If when={index > 0}>
              <Hairline />
            </If>
            <ActionRow
              label={row.day}
              value={row.net_minor === null ? undefined : pointStatus(row)}
              subtitle={row.net_minor === null ? pointStatus(row) : undefined}
              action={`history-day-${index}`}
              accessibilityLabel={`查看 ${row.day} 变化来源 · ${pointStatus(row)}`}
              payload={{ end: row.day }}
              disabled={props.pending}
            />
          </>
        ))}
      </Stack>
      <Pager
        page={props.data.points}
        prefix="history-points"
        noun="日估值"
        disabled={props.pending}
      />
    </Section>
  );
}

function Gaps(props: { data: History; pending: boolean }): JSX.Element {
  return (
    <If when={props.data.gaps.total > 0}>
      <Section title="估值缺失区间">
        <Stack gap={0}>
          {props.data.gaps.items.map((gap, index) => (
            <>
              <If when={index > 0}>
                <Hairline />
              </If>
              {gap.currency !== null ? (
                <ActionRow
                  label={`缺少 ${gap.currency} 汇率`}
                  subtitle={`${gap.from}${gap.from === gap.to ? "" : ` — ${gap.to}`}`}
                  action={`history-gap-${index}`}
                  payload={{ currency: gap.currency, from: gap.from, to: gap.to }}
                  disabled={props.pending}
                />
              ) : (
                <Stack gap={4}>
                  <DesignText variant="body" tone="caution">
                    无法估值
                  </DesignText>
                  <Caption text={`${gap.from}${gap.from === gap.to ? "" : ` — ${gap.to}`}`} />
                </Stack>
              )}
            </>
          ))}
        </Stack>
        <Pager
          page={props.data.gaps}
          prefix="history-gaps"
          noun="缺失区间"
          disabled={props.pending}
        />
      </Section>
    </If>
  );
}

export function HistoryPage(props: {
  data: History;
  comparison: boolean;
  requested: Period;
  pending: boolean;
}): JSX.Element {
  return (
    <Stack testID="native-asset-history" gap={20}>
      <Trend
        data={props.data}
        comparison={props.comparison}
        requested={props.requested}
        pending={props.pending}
      />
      <Gaps data={props.data} pending={props.pending} />
      <Daily data={props.data} pending={props.pending} />
      <Section title="估值依据">
        <Caption text="按历史账本、持仓、价格和汇率重算；无行情时按成本估值。" />
        <ActionRow
          label="查看净值快照"
          subtitle="实际留存记录，不随估算变化"
          action="history-snapshots"
        />
      </Section>
    </Stack>
  );
}

export function BreakdownPage(props: {
  data: NaviExtension.AssetHistoryBreakdownResult;
  pending: boolean;
}): JSX.Element {
  const contributions = () => {
    const value = props.data.contributions;
    return value === null
      ? []
      : [
          { title: "收入", value: change(value.income_minor) },
          { title: "支出", value: change(value.spending_minor) },
          { title: "投资收益", value: change(value.investment_minor) },
          { title: "期初录入", value: change(value.openings_minor) },
          { title: "余额调整", value: change(value.adjustments_minor) },
          { title: "汇率", value: change(value.exchange_minor) },
        ];
  };
  return (
    <Stack gap={20}>
      <Section title="资产变化来源">
        <ActionRow label="返回资产估算历史" action="breakdown-back" />
        <Caption text={`${props.data.from} — ${props.data.to}`} />
        <Caption text={`${money(props.data.start_minor)} → ${money(props.data.end_minor)}`} />
        <If when={props.data.change_minor !== null}>
          <MoneyMetric
            minor={props.data.change_minor}
            currency="CNY"
            signed={true}
            caption="净资产变化"
          />
        </If>
        <If when={props.data.status === "opening"}>
          <Caption text="起始估值" />
        </If>
        <If when={props.data.status === "missing-fx"}>
          <Caption text={`缺少汇率：${props.data.missing_currencies.join("、")}`} />
        </If>
        <If when={props.data.status === "unavailable"}>
          <Caption text="区间估值不完整" />
        </If>
        <If when={props.data.contributions !== null}>
          <Facts items={contributions()} />
        </If>
      </Section>
      <If when={props.data.details.total > 0}>
        <Section title="变化明细">
          <Stack gap={0}>
            {props.data.details.items.map((row, index) => (
              <>
                <If when={index > 0}>
                  <Hairline />
                </If>
                {row.id !== null ? (
                  <ActionRow
                    label={row.name}
                    subtitle={row.day ?? undefined}
                    value={change(row.minor)}
                    action={`breakdown-row-${index}`}
                    payload={{ kind: row.kind, id: row.id, day: row.day }}
                    disabled={props.pending}
                  />
                ) : (
                  <Facts
                    items={[
                      { title: row.name, sub: row.day ?? undefined, value: change(row.minor) },
                    ]}
                  />
                )}
              </>
            ))}
          </Stack>
          <Pager
            page={props.data.details}
            prefix="breakdown"
            noun="项明细"
            disabled={props.pending}
          />
        </Section>
      </If>
    </Stack>
  );
}
