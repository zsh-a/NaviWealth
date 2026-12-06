// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { change, chartValue, money, Pager, PERIODS, pointStatus } from "./common";

type History = NaviExtension.AssetHistoryResult;
function Trend({ data, comparison }: { data: History; comparison: boolean }): JSX.Element {
  const options = comparison
    ? [...PERIODS, { value: "comparison", label: "本次对比" }]
    : [...PERIODS];
  const complete = data.trend.map(({ day, net_minor }) => ({ day, value: chartValue(net_minor) }));
  const safe = complete.every((point) => point.value !== null);
  // Full-range samples include actual complete valuations only.
  const hasGaps = data.complete_days !== data.points.total;
  return (
    <card title="资产估算历史">
      <control
        control={{
          key: "history-period",
          binding: "state",
          label: "期间",
          value: data.period,
          spec: { type: "chips", options },
        }}
      />
      <text text={`${data.from} — ${data.to}`} />
      {data.latest !== null ? (
        <metric
          value={money(data.latest.net_minor)}
          caption={`${data.latest.day} · ${data.latest.net_minor === null ? pointStatus(data.latest) : "期末估算净资产"}`}
        />
      ) : (
        <text text="本区间没有账本历史。" />
      )}
      {data.latest !== null &&
        (data.change_minor === null || data.baseline === null ? (
          <text text="期初或期末估值不完整，无法计算变化。" />
        ) : (
          <text text={`较 ${data.baseline.day}：${change(data.change_minor)}`} />
        ))}
      {complete.length >= 2 && safe && (
        <sparkline
          label="资产估算趋势"
          unit="CNY"
          points={complete}
          sparse={true}
          connect_observed={true}
          inspect={true}
        />
      )}
      {!safe && <text text="金额超出图表的安全精度，所有原始金额见每日记录。" />}
      <text text={`${data.complete_days} / ${data.points.total} 日完整估值`} />
      {data.complete_days > data.trend.length && (
        <text text={`趋势抽取 ${data.trend.length} 个代表日期（含首末）；下方每日估值完整分页。`} />
      )}
      {hasGaps && (
        <text text="趋势仅连接完整估值日期，缺失日期不参与；完整的缺失区间与每日估值见下方。" />
      )}
      {data.latest !== null && (
        <button
          label="查看区间变化来源"
          action="history-breakdown"
          payload={{ end: data.latest.day }}
        />
      )}
      {data.first_record !== null && data.period !== "week" && data.period !== "month" && (
        <button label="请求此区间历史行情" action="history-refresh" />
      )}
    </card>
  );
}

function Daily({ data }: { data: History }): JSX.Element {
  return (
    <card title="每日估值">
      {data.points.items.map((row, index) => (
        <stack>
          <text text={`${row.day} · ${pointStatus(row)}`} />
          <button
            label={`查看 ${row.day} 变化来源`}
            action={`history-day-${index}`}
            payload={{ end: row.day }}
          />
        </stack>
      ))}
      <Pager page={data.points} prefix="history-points" noun="日估值" />
    </card>
  );
}

function Gaps({ data }: { data: History }): JSX.Element | null {
  const page = data.gaps;
  if (page.total === 0) {
    return null;
  }
  return (
    <card title="估值缺失区间">
      {page.items.map((gap, index) => (
        <stack>
          <text
            text={`${gap.kind === "missing-fx" ? `缺少 ${gap.currency} 汇率` : "无法估值"} · ${gap.from}${gap.from === gap.to ? "" : ` — ${gap.to}`}`}
          />
          {gap.currency !== null && (
            <button
              label="查看该区间汇率"
              action={`history-gap-${index}`}
              payload={{ currency: gap.currency, from: gap.from, to: gap.to }}
            />
          )}
        </stack>
      ))}
      <Pager page={page} prefix="history-gaps" noun="缺失区间" />
    </card>
  );
}

export function HistoryPage({
  data,
  comparison,
}: {
  data: History;
  comparison: boolean;
}): JSX.Element {
  return (
    <stack>
      <Trend data={data} comparison={comparison} />
      <Gaps data={data} />
      <Daily data={data} />
      <card title="估值依据">
        <text text="根据所选日期前的账本、持仓、价格及汇率重新计算。没有行情的持仓按成本估值。该结果不是历史留存快照。" />
        <button label="查看净值快照" action="history-snapshots" />
        <button label="打开原生资产变化" action="history-native" />
      </card>
    </stack>
  );
}

export function BreakdownPage({
  data,
}: {
  data: NaviExtension.AssetHistoryBreakdownResult;
}): JSX.Element {
  return (
    <stack>
      <card title="资产变化来源">
        <text text={`${data.from} — ${data.to}`} />
        <text text={`${money(data.start_minor)} → ${money(data.end_minor)}`} />
        {data.change_minor !== null && (
          <metric value={change(data.change_minor)} caption="净资产变化" />
        )}
        {data.status === "opening" && <text text="起始估值" />}
        {data.status === "missing-fx" && (
          <text text={`缺少汇率：${data.missing_currencies.join("、")}`} />
        )}
        {data.status === "unavailable" && <text text="区间估值不完整" />}
        {data.contributions !== null && (
          <list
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
      </card>
      {data.details.total > 0 && (
        <card title="变化明细">
          {data.details.items.map((row, index) => (
            <stack>
              <text
                text={`${row.name}${row.day === null ? "" : ` · ${row.day}`} · ${change(row.minor)}`}
              />
              {row.id !== null && (
                <button
                  label={`查看 ${row.name}`}
                  action={`breakdown-row-${index}`}
                  payload={{ kind: row.kind, id: row.id, day: row.day }}
                />
              )}
            </stack>
          ))}
          <Pager page={data.details} prefix="breakdown" noun="项明细" />
        </card>
      )}
      <button label="返回资产估算历史" action="breakdown-back" />
    </stack>
  );
}
