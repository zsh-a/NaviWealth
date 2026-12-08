import {
  ActionButton,
  Caption,
  Card,
  Choice,
  Facts,
  InteractiveTrend,
  Metric,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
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
    ? [...PERIODS, { value: "comparison", label: "本次对比" }]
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
    <Card title="资产估算历史">
      <Choice controlKey="history-period" label="期间" value={props.requested} options={options} />
      <Caption
        text={`${props.data.from} — ${props.data.to}${props.pending ? " · 上次结果" : ""}`}
      />
      <View style={{ minHeight: 60 }}>
        {() =>
          props.data.latest !== null ? (
            <Metric
              value={money(props.data.latest.net_minor)}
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
        <Caption
          text={`趋势抽取 ${props.data.trend.length} 个代表日期（含首末）；下方每日估值完整分页。`}
        />
      </If>
      <If when={props.data.complete_days !== props.data.points.total}>
        <Caption text="趋势仅连接完整估值日期，缺失日期不参与；完整的缺失区间与每日估值见下方。" />
      </If>
      <If when={props.data.latest !== null}>
        <ActionButton
          label="查看区间变化来源"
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
        <ActionButton
          label="请求此区间历史行情"
          action="history-refresh"
          disabled={props.pending}
        />
      </If>
    </Card>
  );
}

function Daily(props: { data: History; pending: boolean }): JSX.Element {
  return (
    <Card title="每日估值">
      {props.data.points.items.map((row, index) => (
        <Stack>
          <Caption text={`${row.day} · ${pointStatus(row)}`} />
          <ActionButton
            label={`查看 ${row.day} 变化来源`}
            action={`history-day-${index}`}
            payload={{ end: row.day }}
            disabled={props.pending}
          />
        </Stack>
      ))}
      <Pager
        page={props.data.points}
        prefix="history-points"
        noun="日估值"
        disabled={props.pending}
      />
    </Card>
  );
}

function Gaps(props: { data: History; pending: boolean }): JSX.Element {
  return (
    <If when={props.data.gaps.total > 0}>
      <Card title="估值缺失区间">
        {props.data.gaps.items.map((gap, index) => (
          <Stack>
            <Caption
              text={`${gap.kind === "missing-fx" ? `缺少 ${gap.currency} 汇率` : "无法估值"} · ${gap.from}${gap.from === gap.to ? "" : ` — ${gap.to}`}`}
            />
            {gap.currency !== null && (
              <ActionButton
                label="查看该区间汇率"
                action={`history-gap-${index}`}
                payload={{ currency: gap.currency, from: gap.from, to: gap.to }}
                disabled={props.pending}
              />
            )}
          </Stack>
        ))}
        <Pager
          page={props.data.gaps}
          prefix="history-gaps"
          noun="缺失区间"
          disabled={props.pending}
        />
      </Card>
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
    <Stack testID="native-asset-history">
      <Trend
        data={props.data}
        comparison={props.comparison}
        requested={props.requested}
        pending={props.pending}
      />
      <Gaps data={props.data} pending={props.pending} />
      <Daily data={props.data} pending={props.pending} />
      <Card title="估值依据">
        <Caption text="根据所选日期前的账本、持仓、价格及汇率重新计算。没有行情的持仓按成本估值。该结果不是历史留存快照。" />
        <ActionButton label="查看净值快照" action="history-snapshots" />
      </Card>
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
    <Stack>
      <Card title="资产变化来源">
        <Caption text={`${props.data.from} — ${props.data.to}`} />
        <Caption text={`${money(props.data.start_minor)} → ${money(props.data.end_minor)}`} />
        <If when={props.data.change_minor !== null}>
          <Metric
            value={props.data.change_minor === null ? "—" : change(props.data.change_minor)}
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
      </Card>
      <If when={props.data.details.total > 0}>
        <Card title="变化明细">
          {props.data.details.items.map((row, index) => (
            <Stack>
              <Caption
                text={`${row.name}${row.day === null ? "" : ` · ${row.day}`} · ${change(row.minor)}`}
              />
              {row.id !== null && (
                <ActionButton
                  label={`查看 ${row.name}`}
                  action={`breakdown-row-${index}`}
                  payload={{ kind: row.kind, id: row.id, day: row.day }}
                  disabled={props.pending}
                />
              )}
            </Stack>
          ))}
          <Pager
            page={props.data.details}
            prefix="breakdown"
            noun="项明细"
            disabled={props.pending}
          />
        </Card>
      </If>
      <ActionButton label="返回资产估算历史" action="breakdown-back" />
    </Stack>
  );
}
