import type { NativeData } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { activeSubscriptions, monthlyTotalMinor } from "./model";

function yuan(minor: bigint): string {
  return `¥${minor / 100n}.${(minor % 100n).toString().padStart(2, "0")}`;
}

function label(name: string): string {
  const clean = name.replace(/\p{Cc}/gu, " ").trim();
  const chars = [...clean];
  return chars.length > 24 ? `${chars.slice(0, 24).join("")}…` : clean;
}

/** Bounded read-only view of the same inferred charges as the subscription page. */
export function assistantTool(input: { id: string; data: NativeData }): NaviExtension.ToolOutput {
  const { id, data } = input;
  if (id !== "monthly-charges" || !data.permissions.includes("assistant-tools")) {
    throw new Error("Unknown or unavailable subscription tool");
  }
  if (!data.permissions.includes("read-finance") || !data.transactions) {
    return { text: "需要授权读取近期人民币交易。未查询订阅。" };
  }
  const items = activeSubscriptions(data);
  const total = monthlyTotalMinor(items);
  const facts: NaviExtension.Fact[] = [
    { id: "subscription-count", label: "识别的月度订阅数", value: items.length, unit: "count" },
  ];
  if (total <= BigInt(Number.MAX_SAFE_INTEGER)) {
    facts.push({
      id: "monthly",
      label: "预计每月订阅合计",
      value: Number(total),
      unit: "cny_minor",
    });
  }
  const upcoming = items.filter((item) => item.next >= data.today);
  upcoming.sort((a, b) => a.next.localeCompare(b.next));
  const listed = upcoming.slice(0, 4);
  const details = listed.map(
    (item) => `${label(item.name)} ${yuan(BigInt(item.minor))}，预计 ${item.next} 续费`,
  );
  return {
    text: [
      `按近90日人民币实际扣款识别：${items.length} 暂定月度订阅，预计每月 ${yuan(total)}。未验证取消或续费状态。`,
      `预计未过期续费 ${upcoming.length} 项，列出 ${listed.length} 项：`,
      ...details,
    ].join("\n"),
    facts,
  };
}
