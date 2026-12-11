import type { NativeData } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";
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
    return { text: tr("需要授权读取近期人民币交易。未查询订阅。") };
  }
  const items = activeSubscriptions(data);
  const total = monthlyTotalMinor(items);
  const facts: NaviExtension.Fact[] = [
    { id: "subscription-count", label: tr("识别的月度订阅数"), value: items.length, unit: "count" },
  ];
  if (total <= BigInt(Number.MAX_SAFE_INTEGER)) {
    facts.push({
      id: "monthly",
      label: tr("预计每月订阅合计"),
      value: Number(total),
      unit: "cny_minor",
    });
  }
  const upcoming = items.filter((item) => item.next >= data.today);
  upcoming.sort((a, b) => a.next.localeCompare(b.next));
  const listed = upcoming.slice(0, 4);
  const details = listed.map((item) =>
    tr("%{v} %{v1}，预计 %{next} 续费", {
      v: label(item.name),
      v1: yuan(BigInt(item.minor)),
      next: item.next,
    }),
  );
  return {
    text: [
      tr(
        "按近90日人民币实际扣款识别：%{length} 暂定月度订阅，预计每月 %{v}。未验证取消或续费状态。",
        { length: items.length, v: yuan(total) },
      ),
      tr("预计未过期续费 %{length} 项，列出 %{length1} 项：", {
        length: upcoming.length,
        length1: listed.length,
      }),
      ...details,
    ].join("\n"),
    facts,
  };
}
