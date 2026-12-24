import { draftStatus, recordValue } from "naviwealth-sdk/format";
import { PendingWork } from "naviwealth-sdk/journal";
import type { InfiniteQueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  ContinuousList,
  DesignText,
  palette,
  QueryContent,
} from "naviwealth-sdk/ui";
import { signal, View } from "nsh";
import { tr } from "./i18n";
import { dateLabel } from "./presentation";

function DraftRow(props: {
  row: NaviExtension.RecordRow;
  index: number;
  run: (action: NaviExtension.RecordAction) => void;
}) {
  const row = props.row;
  const summary = row.summary;
  return (
    <View style={{ gap: 2, paddingVertical: 6 }}>
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          justifyContent: "space-between",
          alignItems: "baseline",
          gap: 6,
        }}
      >
        <DesignText variant="headline">{row.title || tr("AI 草稿")}</DesignText>
        <DesignText
          variant="subhead"
          tone={summary.type === "draft" && summary.status === "failed" ? "danger" : "caution"}
        >
          {draftStatus(summary)}
        </DesignText>
      </View>
      <DesignText variant="caption" tone="muted">
        {[
          row.time?.slice(0, 5),
          dateLabel(row.record.day).date,
          summary.type === "draft" && summary.record_count > 0 ? recordValue(row) : null,
        ]
          .filter(Boolean)
          .join(" · ")}
      </DesignText>
      <View
        style={{
          flexDirection: "row",
          justifyContent: "space-between",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
        }}
      >
        {row.actions.includes("review") && (
          <Action
            variant="link"
            size="compact"
            label={tr("查看草稿")}
            id={`record-review-${props.index}`}
            run={() => props.run("review")}
          />
        )}
        {row.actions.includes("discard") && (
          <Action
            variant="quiet"
            size="compact"
            label={tr("放弃")}
            accessibilityLabel={tr("放弃草稿")}
            id={`record-discard-${props.index}`}
            run={() => props.run("discard")}
          />
        )}
      </View>
    </View>
  );
}

export function Drafts(props: {
  resource: InfiniteQueryResource<NaviExtension.PendingDraftsResult, NaviExtension.RecordRow>;
  run: (c: NaviExtension.Command) => void;
}) {
  const p = palette();
  const expanded = signal(false);
  const drafts = props.resource;
  const receipts = () => drafts.pages()[0]?.receipt_count ?? 0;
  const statement = () => drafts.pages()[0]?.statement_pending ?? false;
  const count = () => (drafts.total() ?? 0) + receipts() + Number(statement());
  const utility = (type: "review-receipts" | "statement-import") =>
    props.run({ type: "record-utility", target: { type } });
  return (
    <QueryContent
      query={drafts}
      render={() => (
        <View>
          <If when={count() > 1 && !!drafts.total()}>
            <ActionRow
              label={tr("待处理 · %{n} 项", { n: count() })}
              id="pending-summary"
              run={() => expanded.set(!expanded())}
              value={expanded() ? tr("收起") : undefined}
            />
          </If>
          <If when={!drafts.total() || count() <= 1 || expanded()}>
            <PendingWork
              summarized={count() > 1 && !!drafts.total()}
              drafts={drafts.total() ?? 0}
              receipts={receipts()}
              receiptAction={drafts.pages()[0]?.receipt_action ?? null}
              statement={statement()}
              resume={() => utility("statement-import")}
              review={() => utility("review-receipts")}
            >
              {(drafts.total() ?? 0) > 0 && (statement() || receipts() > 0) && (
                <DesignText variant="caption" tone="muted">
                  {tr("AI 草稿 · %{v} 条", { v: drafts.total() })}
                </DesignText>
              )}
              <ContinuousList
                items={drafts.items()}
                keyExtractor={(row) => row.record.id}
                resource={drafts}
                testID="drafts"
                moreLabel={tr("查看更多草稿")}
                estimatedItemSize={100}
              >
                {(row, index) => () => (
                  <View style={{ gap: 0 }}>
                    {index() > 0 && <View style={{ height: 0.5, backgroundColor: p().line }} />}
                    <DraftRow
                      row={row()}
                      index={index()}
                      run={(action) =>
                        props.run({ type: "record-action", record: row().record, action })
                      }
                    />
                  </View>
                )}
              </ContinuousList>
            </PendingWork>
          </If>
        </View>
      )}
    />
  );
}
