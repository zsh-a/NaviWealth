import { RecordPhoto } from "naviwealth/native";
import { displayAmount } from "naviwealth-sdk/assets/money";
import {
  draftStatus,
  kindNames,
  recordDisplayValues,
  recordSubtitle,
  recordValue,
} from "naviwealth-sdk/format";
import type { InfiniteQueryResource, PageScope } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  ContinuousList,
  DesignText,
  InfiniteContent,
  palette,
  Surface,
} from "naviwealth-sdk/ui";
import { fontScale, View } from "nsh";
import { Button } from "nsh/base";
import { dateLabel } from "./presentation";
import { ID } from "./queries";

function DraftRow(props: {
  row: NaviExtension.RecordRow;
  index: number;
  run: (action: NaviExtension.RecordAction) => void;
}) {
  const row = props.row;
  const summary = row.summary;
  return (
    <View style={{ gap: 2, paddingVertical: 6 }}>
      <DesignText variant="headline">{row.title || "待审核草稿"}</DesignText>
      <DesignText variant="caption" tone="muted">
        {[
          row.time?.slice(0, 5),
          dateLabel(row.record.day).date,
          draftStatus(summary),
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
            label="放弃"
            accessibilityLabel="放弃草稿"
            id={`record-discard-${props.index}`}
            run={() => props.run("discard")}
          />
        )}
        {row.actions.includes("review") && (
          <Action
            primary
            label="检查草稿"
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
  const total = () => (drafts.total() ?? 0) + receipts() + (statement() ? 1 : 0);
  const utility = (type: "review-receipts" | "statement-import") =>
    props.run({ type: "record-utility", target: { type } });
  return (
    <InfiniteContent
      query={drafts}
      render={() => (
        <If when={total() > 0}>
          <Surface padding={16} gap={8} radius={18}>
            <View style={{ flexDirection: "row", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
              <View
                style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: p().caution }}
              />
              <View style={{ flexGrow: 1 }}>
                <DesignText variant="headline">待确认 · {total()} 项</DesignText>
              </View>
            </View>
            {statement() && (
              <ActionRow
                label="账单审核"
                subtitle="继续未完成的导入"
                id="resume-statement"
                run={() => utility("statement-import")}
              />
            )}
            {receipts() > 0 && (
              <ActionRow
                label={`支付凭证 · ${receipts()} 笔`}
                subtitle={statement() ? "先完成当前账单审核" : "核对后入账"}
                id="review-receipts"
                run={() => utility("review-receipts")}
              />
            )}
            {(drafts.total() ?? 0) > 0 && (
              <DesignText variant="caption" tone="muted">
                AI 草稿 · {drafts.total()} 条
              </DesignText>
            )}
            <ContinuousList
              items={drafts.items()}
              keyExtractor={(row) => row.record.id}
              resource={drafts}
              testID="drafts"
              moreLabel="查看更多草稿"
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
          </Surface>
        </If>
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
  filtered: boolean;
  current?: string;
}) {
  const label = () => dateLabel(props.day.day, props.current);
  const totals = () =>
    [
      ...props.day.spending.map((item) => `净支出 ${displayAmount(item.minor, item.currency)}`),
      props.day.kcal !== null ? `饮食 ${groupedKcal(props.day.kcal)} kcal` : null,
      props.day.weight_kg !== null ? `体重 ${props.day.weight_kg} kg` : null,
      props.day.garmin ? "有 Garmin 记录" : null,
    ].filter((value): value is string => value !== null);
  const p = palette();
  return (
    <View
      testID={`extension-timeline-day-${props.day.day}`}
      // Sticky native cells must remain opaque over scrolling records.
      style={{
        backgroundColor: p().canvas,
        borderBottomWidth: 0.5,
        borderColor: p().line,
        paddingHorizontal: p().gutter,
        paddingVertical: 8,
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
        <View style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 8 }}>
          <DesignText variant="headline">{label().date}</DesignText>
          <DesignText variant="caption" tone="muted">
            {label().weekday}
          </DesignText>
          {label().relative && (
            <DesignText variant="caption" tone="muted">
              {label().relative}
            </DesignText>
          )}
        </View>
        <DesignText variant="caption" tone="muted">
          {props.filtered
            ? `当日符合筛选 ${props.day.records} 条 · 全日汇总`
            : `${props.day.records} 条记录`}
        </DesignText>
      </View>
      {totals().length > 0 && (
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
  );
}

export function TimelineRow(props: {
  row: NaviExtension.RecordRow;
  scope: PageScope;
  index: number;
  last: boolean;
  run: () => void;
}) {
  const p = palette();
  const large = () => fontScale() > 1.2;
  const timeWidth = () => Math.min(88, 44 * Math.max(1, fontScale()));
  const values = () => recordDisplayValues(props.row);
  return (
    <View style={{ flexDirection: "row", gap: 8, alignItems: "stretch" }}>
      <View style={{ width: timeWidth(), paddingTop: 13, flexShrink: 0 }}>
        <DesignText variant="caption" tone="muted">
          {props.row.time?.slice(0, 5) ?? "—"}
        </DesignText>
      </View>
      <View
        style={{
          flex: 1,
          minWidth: 0,
          position: "relative",
        }}
      >
        <View
          style={{
            position: "absolute",
            top: 0,
            left: 0,
            width: 0.5,
            height: 12,
            backgroundColor: p().line,
          }}
        />
        {!props.last && (
          <View
            style={{
              position: "absolute",
              top: 26,
              bottom: 0,
              left: 0,
              width: 0.5,
              backgroundColor: p().line,
            }}
          />
        )}
        <View
          style={{
            position: "absolute",
            top: 16,
            left: -3,
            width: 6,
            height: 6,
            borderRadius: 3,
            backgroundColor: p().muted,
          }}
        />
        <Button
          testID={`extension-action-record-${props.index}`}
          accessibilityLabel={[
            props.row.title || kindNames[props.row.record.kind],
            recordValue(props.row),
          ]
            .filter(Boolean)
            .join(" · ")}
          disabled={!props.row.actions.includes("open")}
          onPress={props.run}
          style={{
            flex: 1,
            flexDirection: "column",
            gap: 6,
            minHeight: 52,
            paddingLeft: 12,
            paddingVertical: 6,
            backgroundColor: "transparent",
            alignItems: "stretch",
            justifyContent: "flex-start",
          }}
          activeStyle={{ opacity: 0.7 }}
        >
          <View
            style={{
              flexDirection: large() ? "column" : "row",
              alignItems: large() ? "flex-start" : "baseline",
              gap: 6,
            }}
          >
            <View style={{ flexGrow: 1, flexShrink: 1, minWidth: 0, gap: 2 }}>
              <DesignText variant="headline">
                {props.row.title || kindNames[props.row.record.kind]}
              </DesignText>
              <DesignText variant="caption" tone="muted">
                {recordSubtitle(props.row)}
              </DesignText>
            </View>
            <View
              style={{
                maxWidth: large() ? "100%" : "48%",
                flexShrink: 1,
                alignSelf: "flex-start",
                alignItems: large() ? "flex-start" : "flex-end",
                gap: 2,
              }}
            >
              {values().map((value) => (
                <DesignText variant="callout">{value}</DesignText>
              ))}
            </View>
          </View>
          {props.row.summary.type === "meal" && props.row.summary.has_photo && (
            <RecordPhoto
              extension={ID}
              scope={JSON.stringify(props.scope)}
              record={JSON.stringify(props.row.record)}
              height={124}
            />
          )}
        </Button>
      </View>
    </View>
  );
}
