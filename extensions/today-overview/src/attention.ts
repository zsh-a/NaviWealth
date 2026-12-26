import { receiptInstruction } from "naviwealth-sdk/journal";
import type { Summary } from "./format";
import { tr } from "./i18n";

type Pending = Pick<
  Summary,
  | "pending_count"
  | "pending_names"
  | "receipt_count"
  | "receipt_action"
  | "statement_pending"
  | "review_ready"
>;

/** Unfinished work, most urgent first. Receipts wait behind an open statement. */
export function pendingTasks(s: Pending) {
  const receipts = tr("待核对 · %{n} 张凭证", { n: s.receipt_count });
  const single = s.pending_count === 1;
  const draft = single
    ? tr("核对草稿")
    : tr("AI 草稿 · %{pending_count} 条", { pending_count: s.pending_count });
  return [
    s.statement_pending
      ? {
          target: "statement-file" as const,
          label: s.receipt_count > 0 ? tr("请先完成账单核对") : tr("核对账单"),
          subtitle: s.receipt_count > 0 ? receipts : undefined,
        }
      : s.receipt_count > 0 && {
          target: "statement-import" as const,
          label: receipts,
          subtitle: receiptInstruction(s.receipt_action) ?? undefined,
        },
    s.pending_count > 0 && {
      target: single ? ("review-draft" as const) : ("records" as const),
      label: draft,
      subtitle: s.pending_names.join(tr("、")) || undefined,
    },
    s.review_ready &&
      (s.statement_pending || s.receipt_count > 0 || s.pending_count > 0) && {
        target: "review" as const,
        label: tr("上周解读待生成"),
        subtitle: undefined,
      },
  ].filter((task) => !!task);
}
