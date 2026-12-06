// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { offset, type State } from "./filters";
import { ACTION_LABELS, draftStatus, recordRef, shortened } from "./records";

export const DRAFT_PAGE_SIZE = 4;
const STAGE = "draft-stage";
const DRAFT_OFFSET = "draft-offset";
type DraftItem = {
  record: NaviExtension.RecordRef;
  title: string;
  status: NaviExtension.DraftRecordStatus;
  count: number;
  review: boolean;
};
export type DraftPage = NaviExtension.Page<DraftItem>;
function object(value: unknown): value is Record<string, NaviExtension.Json> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function draftItem(value: NaviExtension.Json): DraftItem {
  if (!object(value)) {
    throw new Error("Invalid staged draft");
  }
  const record = recordRef(value.record);
  const { title, status, count, review } = value;
  if (
    record?.kind !== "draft" ||
    typeof title !== "string" ||
    typeof count !== "number" ||
    typeof review !== "boolean" ||
    (status !== "ready" && status !== "editing" && status !== "analyzing" && status !== "failed")
  ) {
    throw new Error("Invalid staged draft metadata");
  }
  return { record, title, status, count, review };
}
export function stagedDrafts(state: State): DraftPage {
  const value = state[STAGE];
  if (
    !object(value) ||
    typeof value.offset !== "number" ||
    value.limit !== DRAFT_PAGE_SIZE ||
    typeof value.total !== "number" ||
    !Array.isArray(value.items)
  ) {
    throw new Error("Missing pending draft page");
  }
  return {
    offset: value.offset,
    limit: value.limit,
    total: value.total,
    items: value.items.map(draftItem),
  };
}
export function withoutDrafts(state: State): NaviExtension.State {
  const next = { ...state };
  delete next[STAGE];
  return next;
}
export function requestDrafts(
  state: State,
  at = offset(state[DRAFT_OFFSET]),
): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "pending",
      query: { type: "pending-drafts", page: { offset: at, limit: DRAFT_PAGE_SIZE } },
    },
    state: { ...withoutDrafts(state), [DRAFT_OFFSET]: at },
  };
}
export function draftOffset(state: State): number {
  return offset(state[DRAFT_OFFSET]);
}
export function stageDrafts(
  state: State,
  page: NaviExtension.Page<NaviExtension.RecordRow>,
): NaviExtension.State {
  const items = page.items.map((row): DraftItem => {
    if (row.summary.type !== "draft" || row.record.kind !== "draft") {
      throw new Error("Unexpected pending draft projection");
    }
    return {
      record: row.record,
      title: row.title,
      status: row.summary.status,
      count: row.summary.record_count,
      review: row.actions.includes("review"),
    };
  });
  return {
    ...state,
    [STAGE]: { offset: page.offset, limit: page.limit, total: page.total, items },
  };
}
export function DraftPanel({ page }: { page: DraftPage }): JSX.Element {
  return (
    <card title="待审核草稿">
      <text text={`共 ${page.total} 条待审核草稿`} />
      {page.total === 0 ? (
        <text text="没有待审核草稿。" />
      ) : (
        <text text="草稿尚未写入正式记录，独立于日期与筛选条件。" />
      )}
      {page.items.map((row, index) => (
        <stack>
          <text text={shortened(row.title, 160) || "待审核草稿"} />
          <text text={`${row.record.day} · ${draftStatus(row.status)} · ${row.count} 条拟议记录`} />
          {row.review && (
            <button
              label={ACTION_LABELS.review}
              action={`record-review-${index}`}
              payload={{ record: row.record, action: "review" }}
            />
          )}
        </stack>
      ))}
      {page.offset > 0 && (
        <button
          label="上一页草稿"
          action="drafts-prev"
          payload={{ offset: Math.max(0, page.offset - page.limit) }}
        />
      )}
      {page.offset + page.items.length < page.total && (
        <button
          label="下一页草稿"
          action="drafts-next"
          payload={{ offset: page.offset + page.limit }}
        />
      )}
    </card>
  );
}
