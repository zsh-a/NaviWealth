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
import { signal } from "nsh";
import { change, chartValue, money, Pager, PERIODS, pointStatus } from "./common";

type History = NaviExtension.AssetHistoryResult;
function Trend(props: { data: History; comparison: boolean }): JSX.Element {
  const inspected = signal<{ period: History["period"]; day: string } | null>(null);
  return () => {
    const { data, comparison } = props;
    const options = comparison
      ? [...PERIODS, { value: "comparison", label: "本次对比" }]
      : [...PERIODS];
    const complete = data.trend.map(({ day, net_minor }) => ({
      day,
      value: chartValue(net_minor),
      amount: net_minor === null ? null : money(net_minor),
    }));
    const safe = complete.every((point) => point.value !== null);
    const selectedDay = () => {
      const selection = inspected();
      return selection?.period === data.period &&
        complete.some((point) => point.day === selection.day)
        ? selection.day
        : data.latest?.day;
    };
    // Full-range samples include actual complete valuations only.
    const hasGaps = data.complete_days !== data.points.total;
    return (
      <Card title="资产估算历史">
        <Choice controlKey="history-period" label="期间" value={data.period} options={options} />
        <Caption text={`${data.from} — ${data.to}`} />
        {data.latest !== null ? (
          <Metric
            value={money(data.latest.net_minor)}
            caption={`${data.latest.day} · ${data.latest.net_minor === null ? pointStatus(data.latest) : "期末估算净资产"}`}
          />
        ) : (
          <Caption text="本区间没有账本历史。" />
        )}
        {data.latest !== null &&
          (data.change_minor === null || data.baseline === null ? (
            <Caption text="期初或期末估值不完整，无法计算变化。" />
          ) : (
            <Caption text={`较 ${data.baseline.day}：${change(data.change_minor)}`} />
          ))}
        {complete.length >= 2 && safe && (
          <InteractiveTrend
            label="资产估算趋势"
            points={complete}
            selectionKey={data.period}
            onSelectionChange={(day) => inspected.set({ period: data.period, day })}
            sparse={true}
            connect_observed={true}
          />
        )}
        {!safe && <Caption text="金额超出图表的安全精度，所有原始金额见每日记录。" />}
        <Caption text={`${data.complete_days} / ${data.points.total} 日完整估值`} />
        {data.complete_days > data.trend.length && (
          <Caption
            text={`趋势抽取 ${data.trend.length} 个代表日期（含首末）；下方每日估值完整分页。`}
          />
        )}
        {hasGaps && (
          <Caption text="趋势仅连接完整估值日期，缺失日期不参与；完整的缺失区间与每日估值见下方。" />
        )}
        {data.latest !== null && (
          <ActionButton
            label="查看区间变化来源"
            action="history-breakdown"
            payload={{ end: selectedDay() ?? data.latest.day }}
          />
        )}
        {data.first_record !== null && data.period !== "week" && data.period !== "month" && (
          <ActionButton label="请求此区间历史行情" action="history-refresh" />
        )}
      </Card>
    );
  };
}

function Daily(props: { data: History }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Card title="每日估值">
        {data.points.items.map((row, index) => (
          <Stack>
            <Caption text={`${row.day} · ${pointStatus(row)}`} />
            <ActionButton
              label={`查看 ${row.day} 变化来源`}
              action={`history-day-${index}`}
              payload={{ end: row.day }}
            />
          </Stack>
        ))}
        <Pager page={data.points} prefix="history-points" noun="日估值" />
      </Card>
    );
  };
}

function Gaps(props: { data: History }): JSX.Element | null {
  return () => {
    const { data } = props;
    const page = data.gaps;
    if (page.total === 0) {
      return null;
    }
    return (
      <Card title="估值缺失区间">
        {page.items.map((gap, index) => (
          <Stack>
            <Caption
              text={`${gap.kind === "missing-fx" ? `缺少 ${gap.currency} 汇率` : "无法估值"} · ${gap.from}${gap.from === gap.to ? "" : ` — ${gap.to}`}`}
            />
            {gap.currency !== null && (
              <ActionButton
                label="查看该区间汇率"
                action={`history-gap-${index}`}
                payload={{ currency: gap.currency, from: gap.from, to: gap.to }}
              />
            )}
          </Stack>
        ))}
        <Pager page={page} prefix="history-gaps" noun="缺失区间" />
      </Card>
    );
  };
}

export function HistoryPage(props: { data: History; comparison: boolean }): JSX.Element {
  return () => {
    const { data, comparison } = props;
    return (
      <Stack>
        <Trend data={data} comparison={comparison} />
        <Gaps data={data} />
        <Daily data={data} />
        <Card title="估值依据">
          <Caption text="根据所选日期前的账本、持仓、价格及汇率重新计算。没有行情的持仓按成本估值。该结果不是历史留存快照。" />
          <ActionButton label="查看净值快照" action="history-snapshots" />
        </Card>
      </Stack>
    );
  };
}

export function BreakdownPage(props: {
  data: NaviExtension.AssetHistoryBreakdownResult;
}): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack>
        <Card title="资产变化来源">
          <Caption text={`${data.from} — ${data.to}`} />
          <Caption text={`${money(data.start_minor)} → ${money(data.end_minor)}`} />
          {data.change_minor !== null && (
            <Metric value={change(data.change_minor)} caption="净资产变化" />
          )}
          {data.status === "opening" && <Caption text="起始估值" />}
          {data.status === "missing-fx" && (
            <Caption text={`缺少汇率：${data.missing_currencies.join("、")}`} />
          )}
          {data.status === "unavailable" && <Caption text="区间估值不完整" />}
          {data.contributions !== null && (
            <Facts
              items={[
                { title: "收入", value: change(data.contributions.income_minor) },
                { title: "支出", value: change(data.contributions.spending_minor) },
                { title: "投资收益", value: change(data.contributions.investment_minor) },
                { title: "期初录入", value: change(data.contributions.openings_minor) },
                { title: "余额调整", value: change(data.contributions.adjustments_minor) },
                { title: "汇率", value: change(data.contributions.exchange_minor) },
              ]}
            />
          )}
        </Card>
        {data.details.total > 0 && (
          <Card title="变化明细">
            {data.details.items.map((row, index) => (
              <Stack>
                <Caption
                  text={`${row.name}${row.day === null ? "" : ` · ${row.day}`} · ${change(row.minor)}`}
                />
                {row.id !== null && (
                  <ActionButton
                    label={`查看 ${row.name}`}
                    action={`breakdown-row-${index}`}
                    payload={{ kind: row.kind, id: row.id, day: row.day }}
                  />
                )}
              </Stack>
            ))}
            <Pager page={data.details} prefix="breakdown" noun="项明细" />
          </Card>
        )}
        <ActionButton label="返回资产估算历史" action="breakdown-back" />
      </Stack>
    );
  };
}
