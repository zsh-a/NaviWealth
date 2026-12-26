import type { NativeData } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import { tr, yuan } from "./i18n";
import { amountOn, snapshot } from "./model";

export function readFacts(data: NativeData): NaviExtension.Fact[] {
  if (!data.permissions.includes("publish-facts")) {
    return [];
  }
  const { expenses, monthly, annual, reserved, paidToday } = snapshot(data);
  const facts = expenses.length ? costFacts(monthly, annual) : [];
  if (
    data.scope.type === "today" &&
    (reserved > 0n || paidToday > 0n) &&
    reserved <= BigInt(Number.MAX_SAFE_INTEGER) &&
    paidToday <= BigInt(Number.MAX_SAFE_INTEGER)
  ) {
    facts.push(
      {
        id: "budget-reserve",
        label: tr("本月待扣预留"),
        value: Number(reserved),
        unit: "cny_minor",
      },
      {
        id: "budget-paid-today",
        label: tr("今日已扣预留"),
        value: Number(paidToday),
        unit: "cny_minor",
      },
    );
  }
  return facts;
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
  const { expenses: active, monthly, annual, pending } = snapshot(data);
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
      ...active.slice(0, 5).map((b) => [b.due, b.name.slice(0, 40), yuan(amountOn(b))].join(" · ")),
      tr("待确认 %{n} 项，未计入合计。", { n: pending.length }),
      ...pending.slice(0, 3).map((b) => [b.name.slice(0, 40), yuan(b.minor)].join(" · ")),
    ].join("\n"),
  };
}
