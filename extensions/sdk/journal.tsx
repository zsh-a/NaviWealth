import type { JSX } from "nsh";
import { View } from "nsh";
import { tr } from "./copy";
import type { NaviExtension } from "./index";
import { ActionRow, DesignIcon, DesignText, glassStyle, palette } from "./ui";

export { JournalRow, useJournalActions } from "./journal/row";

/** What the next queued receipt needs before it can be saved. */
export function receiptInstruction(action: NaviExtension.ReceiptAction | null) {
  switch (action) {
    case "account":
      return tr("选择付款账户");
    case "category":
      return tr("核对商户分类");
    case "duplicate":
      return tr("核对疑似重复");
    case "details":
      return tr("核对交易详情");
    default:
      return null;
  }
}

/** A single receipt queue is one tap target. Mixed work shares a count and
 * retains its source-specific destinations; drafts never enter saved totals. */
export function PendingWork(props: {
  drafts: number;
  summarized?: boolean;
  receipts: number;
  receiptAction: NaviExtension.ReceiptAction | null;
  statement: boolean;
  review: () => void;
  resume: () => void;
  children?: JSX.Element;
}) {
  const p = palette();
  const total = () => props.drafts + props.receipts + Number(props.statement);
  const title = () => tr("待处理 · %{n} 项", { n: total() });
  const onlyReceipts = () => props.receipts > 0 && props.receipts === total();
  const receipts = () => tr("待核对 · %{n} 张凭证", { n: props.receipts });
  const instruction = () => receiptInstruction(props.receiptAction) ?? undefined;
  return (
    <If when={total() > 0}>
      <View
        style={{
          ...glassStyle(p(), "pending"),
          marginHorizontal: -8,
          paddingHorizontal: 12,
          paddingVertical: onlyReceipts() ? 6 : 12,
          gap: 4,
          borderRadius: 16,
        }}
      >
        {!onlyReceipts() && !props.summarized && (
          <View style={{ flexDirection: "row", alignItems: "center", gap: 7 }}>
            <View style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: p().caution }} />
            <DesignText variant="headline">{title()}</DesignText>
          </View>
        )}
        {props.statement && (
          <ActionRow
            label={props.receipts > 0 ? tr("请先完成账单核对") : tr("核对账单")}
            subtitle={props.receipts > 0 ? receipts() : tr("继续未完成的导入")}
            id="resume-statement"
            run={props.resume}
          />
        )}
        {!props.statement && props.receipts > 0 && (
          <ActionRow
            leading={onlyReceipts() && <DesignIcon icon="import" size={20} tone="caution" />}
            label={receipts()}
            accessibilityLabel={[receipts(), instruction() ?? tr("核对后入账")].join(" · ")}
            subtitle={instruction()}
            id="review-receipts"
            run={props.review}
          />
        )}
        {props.children}
      </View>
    </If>
  );
}
