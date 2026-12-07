import { RecordPhoto } from "naviwealth/native";
import { fontScale, signal, View } from "nsh";
import { Button } from "nsh/base";
import { amount, kindNames, recordValue } from "../../native-sdk/format";
import { type PageScope, useQuery } from "../../native-sdk/runtime";
import {
  Action,
  DesignIcon,
  DesignText,
  palette,
  ResourceState,
  Row,
  Surface,
} from "../../native-sdk/ui";
import { dateLabel, draftStatus, recordSubtitle } from "./presentation";
import { ID } from "./queries";

function DraftRow(props: { row: NaviExtension.RecordRow; index: number; run: () => void }) {
  const p = palette();
  const row = props.row;
  return (
    <Button
      testID={`extension-action-record-review-${props.index}`}
      accessibilityLabel={`${row.title || "待审核草稿"} · ${draftStatus(row.summary)}`}
      disabled={!row.actions.includes("review")}
      onPress={props.run}
      style={{
        flexDirection: "column",
        alignItems: "stretch",
        gap: 6,
        minHeight: 64,
        paddingVertical: 6,
        backgroundColor: "transparent",
      }}
      activeStyle={{ opacity: 0.7 }}
    >
      <View style={{ flexDirection: "row", gap: 12, alignItems: "flex-start" }}>
        <View
          style={{
            width: 34,
            height: 34,
            borderRadius: 17,
            backgroundColor: p().well,
            alignItems: "center",
            justifyContent: "center",
            flexShrink: 0,
          }}
        >
          <DesignIcon icon="pencil" size={17} tone="muted" />
        </View>
        <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
          <DesignText variant="headline">{row.title || "待审核草稿"}</DesignText>
          <DesignText variant="caption" tone="muted">
            {[row.time?.slice(0, 5), dateLabel(row.record.day).date, draftStatus(row.summary)]
              .filter(Boolean)
              .join(" · ")}
          </DesignText>
        </View>
        <View style={{ maxWidth: "48%", alignItems: "flex-end" }}>
          <DesignText variant="callout">{recordValue(row)}</DesignText>
        </View>
      </View>
      {row.actions.includes("review") && (
        <View style={{ alignSelf: "flex-end" }}>
          <View
            style={{
              minHeight: 32,
              justifyContent: "center",
              paddingHorizontal: 13,
              borderRadius: 999,
              backgroundColor: p().accentSoft,
              borderWidth: 0.5,
              borderColor: p().accentInk,
            }}
          >
            <DesignText variant="callout" tone="accent">
              检查草稿
            </DesignText>
          </View>
        </View>
      )}
    </Button>
  );
}

export function Drafts(props: {
  scope: PageScope;
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
}) {
  const p = palette();
  const offset = signal(0);
  const drafts = useQuery<NaviExtension.PendingDraftsResult>(
    ID,
    () => props.scope,
    () => ({ type: "pending-drafts", page: { offset: offset(), limit: 4 } }),
    props.active,
  );
  return (
    <>
      <ResourceState resource={drafts} />
      {() => {
        const page = drafts.data()?.page;
        if (!page?.total) {
          return null;
        }
        return (
          <View style={{ marginHorizontal: -4 }}>
            <Surface padding={14} gap={6} radius={24}>
              <View
                style={{ flexDirection: "row", alignItems: "center", gap: 6, flexWrap: "wrap" }}
              >
                <View
                  style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: p().caution }}
                />
                <View style={{ flexGrow: 1 }}>
                  <DesignText variant="headline">共 {page.total} 条待审核草稿</DesignText>
                </View>
                <DesignText variant="caption" tone="muted">
                  确认后才写入
                </DesignText>
              </View>
              {page.items.map((r, i) => (
                <>
                  {i > 0 && <View style={{ height: 0.5, backgroundColor: p().line }} />}
                  <DraftRow
                    row={r}
                    index={i}
                    run={() =>
                      props.run({ type: "record-action", record: r.record, action: "review" })
                    }
                  />
                </>
              ))}
              <Row>
                {page.offset > 0 && (
                  <Action
                    label="上一页草稿"
                    id="drafts-prev"
                    run={() => offset.set(Math.max(0, page.offset - page.limit))}
                  />
                )}
                {page.offset + page.items.length < page.total && (
                  <Action
                    label="下一页草稿"
                    id="drafts-next"
                    run={() => offset.set(page.offset + page.limit)}
                  />
                )}
              </Row>
            </Surface>
          </View>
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
  return (
    <View
      testID={`extension-timeline-day-${props.day.day}`}
      style={{
        position: "sticky",
        top: 0,
        zIndex: 1,
        marginHorizontal: -20,
      }}
    >
      <Surface kind="date" padding={0} radius={0} gap={0}>
        <View
          style={{
            paddingHorizontal: 20,
            paddingVertical: 9,
            gap: 4,
          }}
        >
          <View style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 7 }}>
            <DesignText variant="headline">{label().date}</DesignText>
            <DesignText variant="subhead" tone="muted">
              {label().weekday}
            </DesignText>
            {label().relative && (
              <DesignText variant="subhead" tone="muted">
                {label().relative}
              </DesignText>
            )}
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
                gap: 6,
                minWidth: 0,
              }}
            >
              {totals().map((value) => (
                <View
                  style={{
                    maxWidth: "100%",
                    flexShrink: 1,
                    width: fontScale() > 1.3 ? "100%" : undefined,
                  }}
                >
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
            backgroundColor: p().ink,
          }}
        />
        <Button
          testID={`extension-action-record-${props.index}`}
          accessibilityLabel={props.row.title || kindNames[props.row.record.kind]}
          onPress={props.run}
          style={{
            flex: 1,
            flexDirection: "column",
            gap: 8,
            minHeight: 64,
            paddingLeft: 15,
            paddingVertical: 10,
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
            <View style={{ flexGrow: 1, flexShrink: 1, minWidth: 0, gap: 4 }}>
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
              }}
            >
              <DesignText variant="body">{recordValue(props.row)}</DesignText>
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
