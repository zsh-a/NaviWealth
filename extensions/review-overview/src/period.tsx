// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { span } from "./format";
import {
  CURRENCY_KEY,
  MAX_BACK,
  PERIOD_KEY,
  periodKey,
  periodLabel,
  periodOptions,
} from "./selection";

export function Period({
  summary,
}: {
  summary: Pick<NaviExtension.ReviewSummary, "selection" | "current">;
}): JSX.Element {
  const selection = summary.selection;
  return (
    <card title="回顾期间">
      <control
        control={{
          key: PERIOD_KEY,
          binding: "state",
          label: "期间",
          value: periodKey(selection),
          spec: { type: "chips", options: periodOptions(selection) },
        }}
      />
      <text
        text={`${periodLabel(selection)} · ${span(summary.current)}${selection.back === 0 ? " · 进行中" : ""}`}
      />
      {selection.back < MAX_BACK && <button label="较早一期" action="older" />}
      {selection.back > 0 && <button label="较近一期" action="newer" />}
      <control
        control={{
          key: CURRENCY_KEY,
          binding: "state",
          label: "金额币种",
          value: selection.currency,
          spec: {
            type: "chips",
            options: [
              { value: "CNY", label: "CNY" },
              { value: "HKD", label: "HKD" },
              { value: "USD", label: "USD" },
            ],
          },
        }}
      />
    </card>
  );
}
