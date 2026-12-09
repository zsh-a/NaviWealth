import { RecordPhoto } from "naviwealth/native";
import { formatNativeAmount as amount, displayAmount } from "naviwealth-sdk/assets/money";
import { kindNames, recordValue } from "naviwealth-sdk/format";
import type { PageScope, QueryResource } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText, palette, ResourceState, Row, Surface } from "naviwealth-sdk/ui";
import { fontScale, View } from "nsh";
import { Button } from "nsh/base";
import { dateLabel, draftStatus, recordSubtitle } from "./presentation";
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
  resource: QueryResource<NaviExtension.PendingDraftsResult>;
  offset: (value: number) => void;
  run: (c: NaviExtension.Command) => void;
}) {
  const p = palette();
  const drafts = props.resource;
  return (
    <>
      <ResourceState resource={drafts} />
      {() => {
        const page = drafts.data()?.page;
        if (!page?.total) {
          return null;
        }
        return (
          <Surface padding={16} gap={8} radius={18}>
            <View style={{ flexDirection: "row", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
              <View
                style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: p().caution }}
              />
              <View style={{ flexGrow: 1 }}>
                <DesignText variant="headline">共 {page.total} 条待审核草稿</DesignText>
              </View>
            </View>
            <View style={{ gap: 0 }}>
              {page.items.map((r, i) => (
                <View style={{ gap: 0 }}>
                  {i > 0 && <View style={{ height: 0.5, backgroundColor: p().line }} />}
                  <DraftRow
                    row={r}
                    index={i}
                    run={(action) => props.run({ type: "record-action", record: r.record, action })}
                  />
                </View>
              ))}
            </View>
            {(page.offset > 0 || page.offset + page.items.length < page.total) && (
              <Row>
                {page.offset > 0 && (
                  <Action
                    label="上一页草稿"
                    size="compact"
                    id="drafts-prev"
                    run={() => props.offset(Math.max(0, page.offset - page.limit))}
                  />
                )}
                {page.offset + page.items.length < page.total && (
                  <Action
                    label="下一页草稿"
                    size="compact"
                    id="drafts-next"
                    run={() => props.offset(page.offset + page.limit)}
                  />
                )}
              </Row>
            )}
          </Surface>
        );
      }}
    </>
  );
}

export function DateBand(props: {
  day: NaviExtension.RecordDay;
  filtered: boolean;
  current?: string;
}) {
  const label = () => dateLabel(props.day.day, props.current);
  const totals = () =>
    [
      ...props.day.spending.map((item) => `净支出 ${amount(item.minor, item.currency)}`),
      props.day.kcal !== null ? `饮食 ${props.day.kcal.toFixed(1)} kcal` : null,
      props.day.weight_kg !== null ? `体重 ${props.day.weight_kg} kg` : null,
      props.day.garmin ? "有 Garmin 记录" : null,
    ].filter((value): value is string => value !== null);
  const p = palette();
  return (
    <View
      testID={`extension-timeline-day-${props.day.day}`}
      style={{
        position: "sticky",
        top: 0,
        zIndex: 1,
        marginHorizontal: -p().gutter,
      }}
    >
      <Surface kind="date" padding={0} radius={0} gap={0}>
        <View
          style={{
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
            <View
              style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 8 }}
            >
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
      </Surface>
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
  const values = () =>
    props.row.summary.type === "transaction"
      ? props.row.summary.postings.map((posting) => displayAmount(posting.minor, posting.currency))
      : [recordValue(props.row)];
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
