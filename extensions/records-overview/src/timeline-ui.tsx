import { RecordPhoto } from "naviwealth/native";
import { displayAmount } from "naviwealth-sdk/assets/money";
import { draftStatus, recordValue } from "naviwealth-sdk/format";
import { JournalRow, PendingWork } from "naviwealth-sdk/journal";
import type { InfiniteQueryResource } from "naviwealth-sdk/queries";
import type { PageScope } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignText,
  glassStyle,
  palette,
  pressed,
  QueryContent,
  reflowOnChange,
  selectionHaptic,
} from "naviwealth-sdk/ui";
import { fontScale, View } from "nsh";
import { Button } from "nsh/base";
import { tr } from "./i18n";
import { dateLabel } from "./presentation";
import { ID, type Kind } from "./queries";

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
          justifyContent: "flex-end",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
        }}
      >
        {row.actions.includes("discard") && (
          <Action
            size="compact"
            label={tr("放弃")}
            accessibilityLabel={tr("放弃草稿")}
            id={`record-discard-${props.index}`}
            run={() => props.run("discard")}
          />
        )}
        {row.actions.includes("review") && (
          <Action
            variant="tonal"
            size="compact"
            label={tr("查看草稿")}
            id={`record-review-${props.index}`}
            run={() => props.run("review")}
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
  const drafts = props.resource;
  const receipts = () => drafts.pages()[0]?.receipt_count ?? 0;
  const statement = () => drafts.pages()[0]?.statement_pending ?? false;
  const utility = (type: "review-receipts" | "statement-import") =>
    props.run({ type: "record-utility", target: { type } });
  return (
    <QueryContent
      query={drafts}
      render={() => (
        <PendingWork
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
      )}
    />
  );
}

/** Daily energy is an estimate: whole kilocalories, grouped like money. */
function groupedKcal(kcal: number) {
  return Math.round(kcal)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

export function DateBand(props: {
  day: NaviExtension.RecordDay;
  focused?: boolean;
  kind: Kind;
  filtered: boolean;
  current?: string;
}) {
  const label = () => dateLabel(props.day.day, props.current);
  const totals = () =>
    [
      ...(props.kind === "transaction" || props.kind === "all" ? props.day.spending : []).map(
        (item) => tr("净支出 %{v}", { v: displayAmount(item.minor, item.currency) }),
      ),
      (props.kind === "all" || props.kind === "meal") && props.day.kcal !== null
        ? tr("饮食 %{v} kcal", { v: groupedKcal(props.day.kcal) })
        : null,
      (props.kind === "body" ||
        props.kind === "weight" ||
        (props.kind === "all" && !props.day.spending.length && props.day.kcal === null)) &&
      props.day.weight_kg !== null
        ? tr("体重 %{weight_kg} kg", { weight_kg: props.day.weight_kg })
        : null,
      (props.kind === "body" || props.kind === "garmin") && props.day.garmin
        ? tr("有 Garmin 记录")
        : null,
    ].filter((value): value is string => value !== null);
  const p = palette();
  // A search may hide other rows; its full-day totals must stay identified.
  const single = () => props.day.records === 1 && !props.filtered;
  const inline = () => !single() && !props.filtered && totals().length === 1;
  return (
    <View
      testID={`extension-timeline-day-${props.day.day}`}
      style={{
        ...(props.focused ? glassStyle(p(), "date") : {}),
        paddingHorizontal: p().gutter,
      }}
    >
      <View
        style={{
          borderTopWidth: props.focused ? 0 : 0.5,
          borderColor: p().lineStrong,
          paddingTop: props.focused ? 4 : 14,
          paddingBottom: 6,
          gap: 4,
        }}
      >
        <View
          style={{
            flexDirection: "row",
            alignItems: "baseline",
            justifyContent: "space-between",
            flexWrap: "wrap",
            gap: 4,
          }}
        >
          {props.focused ? (
            !props.filtered &&
            inline() && (
              <DesignText variant="caption" tone="muted">
                {tr("%{records} 条记录", { records: props.day.records })}
              </DesignText>
            )
          ) : (
            <View
              style={{
                flexDirection: "row",
                alignItems: "baseline",
                flexShrink: 0,
                maxWidth: "100%",
                flexWrap: fontScale() > 1.3 ? "wrap" : "nowrap",
                gap: 8,
              }}
            >
              <DesignText variant="headline">{label().date}</DesignText>
              <DesignText variant="caption" tone={label().relative ? "accent" : "muted"}>
                {label().relative ?? label().weekday}
              </DesignText>
            </View>
          )}
          {!single() && (props.filtered || totals().length <= 1) && (
            <DesignText variant="caption" tone="muted" numeric>
              {inline()
                ? totals()[0]
                : props.filtered
                  ? tr("匹配 %{records} 条 · 全日汇总", { records: props.day.records })
                  : tr("%{records} 条记录", { records: props.day.records })}
            </DesignText>
          )}
        </View>
        {!single() && !inline() && totals().length > 0 && (
          <View
            style={{
              flexDirection: fontScale() > 1.3 ? "column" : "row",
              flexWrap: "wrap",
              gap: 8,
              minWidth: 0,
            }}
          >
            {totals().map((value) => (
              <View style={{ maxWidth: "100%", flexShrink: 1 }}>
                <DesignText variant="caption" tone="muted">
                  {value}
                </DesignText>
              </View>
            ))}
          </View>
        )}
      </View>
    </View>
  );
}

export function TimelineRow(props: {
  row: NaviExtension.RecordRow;
  scope: PageScope;
  index: number;
  last: boolean;
  expanded: boolean;
  toggle: (open: boolean) => void;
  run: (action: "open" | "edit" | "delete") => void;
}) {
  const p = palette();
  const allows = (action: "edit" | "delete") => props.row.actions.includes(action);
  const editable = () => allows("edit") || allows("delete");
  function toggle(open: boolean) {
    if (open !== props.expanded) {
      selectionHaptic();
      props.toggle(open);
    }
  }
  const settle = reflowOnChange(() => String(props.expanded));
  let origin = 0;
  // Android may dispatch the child press after the parent claimed a swipe
  // or the row handled a hold. Only a fresh tap should open the record.
  let handled = false;
  return (
    <View
      ref={settle}
      onTouchStartCapture={(e) => {
        origin = e.pageX;
        handled = false;
      }}
      onMoveShouldSetResponder={(_, g) =>
        editable() &&
        g.numberActiveTouches === 1 &&
        (props.expanded ? g.dx > 12 : g.dx < -12) &&
        Math.abs(g.dx) > 1.8 * Math.abs(g.dy)
      }
      onResponderGrant={() => {
        handled = true;
        return true;
      }}
      onResponderRelease={(e) => {
        const dx = e.pageX - origin;
        if (Math.abs(dx) >= 44) {
          toggle(dx < 0);
        }
      }}
      style={{
        paddingHorizontal: p().gutter,
        paddingBottom: props.last ? 12 : 0,
      }}
    >
      <JournalRow
        row={props.row}
        id={`record-${props.index}`}
        last={props.last}
        expanded={editable() ? props.expanded : undefined}
        actionsHint={editable() ? tr("长按或左滑显示操作") : undefined}
        onActions={
          editable()
            ? () => {
                if (handled) {
                  return;
                }
                handled = true;
                toggle(!props.expanded);
              }
            : undefined
        }
        run={() => {
          if (handled) {
            return;
          }
          if (props.expanded) {
            toggle(false);
          } else {
            props.run("open");
          }
        }}
      >
        <If when={props.row.summary.type === "meal" && props.row.summary.has_photo}>
          <RecordPhoto
            extension={ID}
            scope={JSON.stringify(props.scope)}
            record={JSON.stringify(props.row.record)}
            height={124}
          />
        </If>
      </JournalRow>
      {props.expanded && (
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "flex-end",
            gap: 12,
            paddingBottom: 4,
          }}
        >
          <Action label={tr("收起")} variant="quiet" run={() => toggle(false)} />
          {allows("edit") && (
            <Action
              id="record-edit"
              label={tr("编辑")}
              variant="tonal"
              size="compact"
              run={() => props.run("edit")}
            />
          )}
          {allows("delete") && (
            <Button
              testID="extension-action-record-delete"
              onPress={() => props.run("delete")}
              style={{
                minWidth: 52,
                minHeight: 48,
                alignItems: "center",
                justifyContent: "center",
                backgroundColor: "transparent",
              }}
              activeStyle={pressed("row")}
            >
              <DesignText variant="subhead" tone="danger">
                {tr("删除")}
              </DesignText>
            </Button>
          )}
        </View>
      )}
    </View>
  );
}
