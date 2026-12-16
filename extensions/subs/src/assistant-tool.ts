import type { NativeData } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";
import { snapshot, yuan } from "./model";

export function readFacts(data: NativeData): NaviExtension.Fact[] {
  if (!data.permissions.includes("publish-facts")) {
    return [];
  }
  const { active, monthly, annual } = snapshot(data);
  if (!active.length) {
    return [];
  }
  return costFacts(monthly, annual);
}

function costFacts(monthly: bigint, annual: bigint) {
  const facts: NaviExtension.Fact[] = [];
  if (monthly <= BigInt(Number.MAX_SAFE_INTEGER)) {
    facts.push({
      id: "monthly",
      label: tr("月均固定支出"),
      value: Number(monthly),
      unit: "cny_minor",
    });
  }
  if (annual <= BigInt(Number.MAX_SAFE_INTEGER)) {
    facts.push({
      id: "annual",
      label: tr("年度固定支出"),
      value: Number(annual),
      unit: "cny_minor",
    });
  }
  return facts;
}

export function assistantTool(input: { id: string; data: NativeData }): NaviExtension.ToolOutput {
  const { id, data } = input;
  if (id !== "monthly-charges" || !data.permissions.includes("assistant-tools")) {
    throw new Error("Unknown or unavailable fixed expense tool");
  }
  if (!data.permissions.includes("read-finance") || !data.transactions) {
    return { text: tr("需要授权读取近期人民币交易。未查询固定支出。") };
  }
  const { active, monthly, annual, pending } = snapshot(data);
  const facts: NaviExtension.Fact[] = [
    { id: "plan-count", label: tr("已确认计划"), value: active.length, unit: "count" },
    ...costFacts(monthly, annual),
  ];
  return {
    facts,
    text: [
      tr("已确认 %{n} 项，月均 %{month}，全年 %{year}。以下为预计扣款，不代表实际入账。", {
        n: active.length,
        month: yuan(monthly),
        year: yuan(annual),
      }),
      ...active.slice(0, 5).map((b) => [b.due, b.name.slice(0, 40), yuan(b.minor)].join(" · ")),
      tr("待确认 %{n} 项，未计入合计。", { n: pending.length }),
      ...pending.slice(0, 3).map((b) => [b.name.slice(0, 40), yuan(b.minor)].join(" · ")),
    ].join("\n"),
  };
}
