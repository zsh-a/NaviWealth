// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { money } from "./format";

export function Budget({ summary }: { summary: NaviExtension.ReviewSummary }): JSX.Element {
  const finance = summary.finance;
  if (!finance || finance.budget_minor === null) {
    return (
      <card title="月预算">
        <text text="尚未设置月预算。" />
        <button label="设置月预算" action="open-budget" />
      </card>
    );
  }
  const budget = BigInt(finance.budget_minor);
  const spent = BigInt(finance.spending.current_minor);
  const diff = budget - spent;
  const positive = spent < 0n ? 0n : spent;
  const pct = (positive * 100n + budget / 2n) / budget;
  const scaled = (positive * 10_000n + budget / 2n) / budget;
  // The only number conversion is the normalized 0–10,000 geometry.
  const geometry = diff < 0n ? 10_001 : Number(scaled > 10_000n ? 10_000n : scaled);
  const currentMonth = summary.selection.back === 0;
  const year = Number(summary.current.from.slice(0, 4));
  const month = Number(summary.current.from.slice(5, 7));
  const days = new Date(Date.UTC(year, month, 0)).getUTCDate();
  const elapsed = Number(summary.current.to.slice(8, 10));
  const pace = (budget * BigInt(elapsed) + BigInt(Math.floor(days / 2))) / BigInt(days);
  const marker = currentMonth
    ? {
        value: Number((BigInt(elapsed) * 10_000n + BigInt(Math.floor(days / 2))) / BigInt(days)),
        label: `第 ${elapsed}/${days} 天 · 日历节奏参考 ${money(pace.toString(), "CNY")}`,
      }
    : undefined;
  return (
    <card title="月预算">
      <metric value={money(finance.budget_minor, "CNY")} />
      <progress
        label="预算使用"
        display={`${pct}%`}
        value={geometry}
        max={10000}
        over={diff < 0n}
        marker={marker}
      />
      <text
        text={`${diff < 0n ? "已超预算" : "预算剩余"} ${money((diff < 0n ? -diff : diff).toString(), "CNY")}`}
      />
      <button label="修改月预算" action="open-budget" />
    </card>
  );
}
