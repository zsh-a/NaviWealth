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
  DesignIcon,
  DesignText,
  InfiniteContent,
  palette,
  Surface,
} from "naviwealth-sdk/ui";
import { fontScale, View, windowSize } from "nsh";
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
      <DesignText variant="headline">{row.title || tr("待审核草稿")}</DesignText>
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
            label={tr("放弃")}
            accessibilityLabel={tr("放弃草稿")}
            id={`record-discard-${props.index}`}
            run={() => props.run("discard")}
          />
        )}
        {row.actions.includes("review") && (
          <Action
            primary
            label={tr("检查草稿")}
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
                <DesignText variant="headline">{tr("待确认 · %{v} 项", { v: total() })}</DesignText>
              </View>
              {(drafts.total() ?? 0) > 0 && (
                <DesignText variant="caption" tone="muted">
                  {tr("AI 草稿 · %{v} 条", { v: drafts.total() })}
                </DesignText>
              )}
            </View>
            {statement() && (
              <ActionRow
                label={tr("账单审核")}
                subtitle={tr("继续未完成的导入")}
                id="resume-statement"
                run={() => utility("statement-import")}
              />
            )}
            {receipts() > 0 && (
              <ActionRow
                label={tr("支付凭证 · %{v} 笔", { v: receipts() })}
                subtitle={statement() ? tr("先完成当前账单审核") : tr("核对后入账")}
                id="review-receipts"
                run={() => utility("review-receipts")}
              />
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
  // A single unfiltered result needs one summary, not a count and another line.
  const inline = () => !props.filtered && props.day.records === 1 && totals().length === 1;
  return (
    <View
      testID={`extension-timeline-day-${props.day.day}`}
      // Sticky native cells must remain opaque over scrolling records.
      style={{
        backgroundColor: p().canvas,
        borderBottomWidth: 0.5,
        borderColor: p().line,
        paddingHorizontal: p().gutter,
        paddingTop: 12,
        paddingBottom: 8,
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
          <DesignText variant="caption" tone={label().relative ? "accent" : "muted"}>
            {label().relative ?? label().weekday}
          </DesignText>
        </View>
        <DesignText variant="caption" tone="muted" numeric>
          {inline()
            ? totals()[0]
            : props.filtered
              ? tr("当日符合筛选 %{records} 条 · 全日汇总", { records: props.day.records })
              : tr("%{records} 条记录", { records: props.day.records })}
        </DesignText>
      </View>
      {!inline() && totals().length > 0 && (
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
  summarized: boolean;
  last: boolean;
  run: () => void;
}) {
  const p = palette();
  const timeWidth = () => 40 * fontScale();
  const values = () => (props.summarized ? [] : recordDisplayValues(props.row));
  const large = () =>
    !props.summarized &&
    (fontScale() > 1.2 ||
      values().some(
        (v) => v.length * 8 * fontScale() > (windowSize().width - timeWidth() - 60) * 0.48,
      ));
  const subtitle = () => (props.row.record.kind === "weight" ? "" : recordSubtitle(props.row));
  const time = () => props.row.time?.slice(0, 5);
  return (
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
        flexDirection: "row",
        alignItems: "stretch",
        gap: 8,
        minHeight: 56,
        paddingHorizontal: p().gutter,
        backgroundColor: "transparent",
      }}
      activeStyle={{ backgroundColor: p().well }}
    >
      <View style={{ width: timeWidth(), paddingTop: 12, flexShrink: 0 }}>
        <DesignText variant="caption" tone="muted" numeric>
          {time() ?? "—"}
        </DesignText>
      </View>
      <View style={{ alignItems: "center", width: 6, gap: 4 }}>
        <View style={{ width: 0.5, height: 4 + 10 * fontScale(), backgroundColor: p().line }} />
        <View style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: p().muted }} />
        {!props.last && <View style={{ width: 0.5, flex: 1, backgroundColor: p().line }} />}
      </View>
      <View style={{ flex: 1, minWidth: 0, gap: 8, paddingLeft: 4, paddingVertical: 10 }}>
        <View
          style={{
            flexDirection: large() ? "column" : "row",
            alignItems: props.summarized ? "center" : large() ? "stretch" : "baseline",
            gap: 6,
          }}
        >
          <View style={{ flex: large() ? undefined : 1, minWidth: 0, gap: 2 }}>
            <DesignText variant="headline">
              {props.row.title || kindNames[props.row.record.kind]}
            </DesignText>
            {!!subtitle() && (
              <DesignText variant="caption" tone="muted">
                {subtitle()}
              </DesignText>
            )}
          </View>
          <View
            style={{
              maxWidth: large() ? "100%" : "48%",
              alignItems: large() ? "flex-start" : "flex-end",
              gap: 2,
            }}
          >
            {props.summarized && props.row.actions.includes("open") && (
              <DesignIcon icon="chevron" size={15} tone="muted" />
            )}
            {values().map((value) => (
              <DesignText variant="callout" numeric>
                {value}
              </DesignText>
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
      </View>
    </Button>
  );
}
