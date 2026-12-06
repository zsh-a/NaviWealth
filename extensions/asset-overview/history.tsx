import { formatNativeAmount } from "../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { ToolButton } from "./portfolio";

type History = NaviExtension.PortfolioHistory;
export const HISTORY_PAGE_SIZE = 14;

function historyStatus(point: NaviExtension.PortfolioHistoryPoint): string {
  if (point.status === "complete") {
    return "估算";
  }
  if (point.status === "missing-fx") {
    return `缺少 ${point.missing_currencies.join("、")} 汇率`;
  }
  return "无法估值";
}

export function HistoryPage({
  data,
  detailOffset,
  canReadPortfolio,
}: {
  data: History;
  detailOffset: number;
  canReadPortfolio: boolean;
}): JSX.Element {
  const complete = data.points.filter(
    (point) => point.status === "complete" && point.net_minor !== null,
  );
  const latest = complete[complete.length - 1];
  // Only geometry may convert to numbers. An unsafe observed amount
  // suppresses the entire chart rather than looking like a missing quote.
  const chartSafe = complete.every((point) => {
    const minor = Number(point.net_minor);
    return Number.isSafeInteger(minor) && Math.abs(minor / 100) <= 1_000_000_000_000;
  });
  const points = data.points.map((point) => ({
    day: point.day,
    value:
      point.status === "complete" && point.net_minor !== null
        ? Number(point.net_minor) / 100
        : null,
  }));
  const detail = [...data.points].reverse().slice(detailOffset, detailOffset + HISTORY_PAGE_SIZE);
  const missing = [...new Set(data.points.flatMap((point) => point.missing_currencies))];
  const missingCount = data.points.filter((point) => point.status === "missing-fx").length;
  const unavailableCount = data.points.filter((point) => point.status === "unavailable").length;
  return (
    <stack>
      <card title="资产估算历史">
        <text text={`${data.from} — ${data.to}`} />
        <button label="近 7 天" action="history-week" />
        <button label="近 30 天" action="history-month" />
        <button label="近 90 天" action="history-quarter" />
        {latest && latest.net_minor !== null ? (
          <metric
            value={formatNativeAmount(latest.net_minor, data.currency)}
            caption={`最近完整估值 · ${latest.day}`}
          />
        ) : (
          <text text="所选区间没有可用的完整估值。" />
        )}
        {latest && chartSafe && points.length >= 2 ? (
          <sparkline label="估算净资产" unit="CNY" points={points} />
        ) : latest && !chartSafe ? (
          <text text="金额超出图表安全精度，以下保留精确金额。" />
        ) : null}
        {missing.length > 0 && <text text={`部分日期缺少 ${missing.join("、")} 汇率。`} />}
        {(missingCount > 0 || unavailableCount > 0) && (
          <text text={`${missingCount} 日缺少汇率 · ${unavailableCount} 日无法估值。`} />
        )}
        <text text="缺少汇率或无法估值的日期留空，不填零。依据账本、已有日期报价及汇率估算；无报价持仓按成本，不是已保存的净值快照。" />
      </card>
      <card title="每日估值">
        <list
          items={detail.map((point) => ({
            title: point.day,
            sub: historyStatus(point),
            value:
              point.net_minor === null ? "—" : formatNativeAmount(point.net_minor, data.currency),
          }))}
        />
        <text
          text={`第 ${detailOffset + 1}–${detailOffset + detail.length} 日 / 共 ${data.points.length} 日`}
        />
        {detailOffset > 0 && (
          <button
            label="较新估值"
            action="history-newer"
            payload={{ offset: Math.max(0, detailOffset - HISTORY_PAGE_SIZE) }}
          />
        )}
        {detailOffset + detail.length < data.points.length && (
          <button
            label="较早估值"
            action="history-older"
            payload={{ offset: detailOffset + HISTORY_PAGE_SIZE }}
          />
        )}
      </card>
      {canReadPortfolio && (
        <card title="净值快照与明细">
          <ToolButton tool="asset-history" label="原生资产变化" />
          <ToolButton tool="asset-snapshots" label="净值快照" />
        </card>
      )}
    </stack>
  );
}

export function HistoryDenied(): JSX.Element {
  return <text text="允许读取资产估算历史后，即可查看日期估值。权限可在扩展详情中更改。" />;
}
