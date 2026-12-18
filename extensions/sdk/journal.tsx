import type { JSX } from "nsh";
import { computed, fontScale, View, windowSize } from "nsh";
import { tr } from "./copy";
import { kindNames, recordDisplayValues, recordSubtitle, recordValue } from "./format";
import type { NaviExtension } from "./index";
import { ActionRow, DesignIcon, DesignText, glassStyle, palette } from "./ui";

/** The same time, kind, title and exact value on Today and the full timeline. */
export function JournalRow(props: {
  row: NaviExtension.RecordRow;
  id: string;
  run: () => void;
  last: boolean;
  onActions?: () => void;
  actionsHint?: string;
  expanded?: boolean;
  children?: JSX.Element;
}) {
  const p = palette();
  const kind = () => props.row.record.kind;
  const mark = () => {
    switch (kind()) {
      case "transaction":
        return p().moneyMark;
      case "meal":
        return p().mealMark;
      case "event":
        return p().eventMark;
      default:
        return p().bodyMark;
    }
  };
  const timeWidth = () => 38 * fontScale();
  const values = computed(() => recordDisplayValues(props.row));
  const title = () => props.row.title || kindNames[kind()];
  // Reserve the whole value column. A long title or a narrow rail gets
  // its own line(s); the value then aligns with the meal slot or account.
  const stacked = computed(() => {
    const room = (windowSize().width - 2 * p().gutter - timeWidth() - 32) / fontScale();
    const titleWidth = title().replace(/[\u2e80-\uffff]/g, "xx").length * 8.5;
    return values().some(
      (value) =>
        value.replace(/[\u2e80-\uffff]/g, "xx").length * 10 + 10 + Math.max(76, titleWidth) > room,
    );
  });
  // A slot or payment account distinguishes similar rows. The full description
  // stays available to assistive technology and in the record detail.
  const subtitle = computed(() => {
    if (kind() !== "meal" && kind() !== "transaction") {
      return "";
    }
    const value = recordSubtitle(props.row, true);
    return value === title() ? "" : value;
  });
  return (
    <View
      accessible
      role="button"
      testID={`extension-action-${props.id}`}
      accessibilityLabel={[
        title(),
        recordValue(props.row),
        props.row.time?.slice(0, 5),
        recordSubtitle(props.row),
      ]
        .filter(Boolean)
        .join(" · ")}
      accessibilityState={{
        disabled: !props.row.actions.includes("open"),
        expanded: props.expanded,
      }}
      accessibilityHint={props.actionsHint}
      onLongPress={props.onActions}
      onPress={props.row.actions.includes("open") ? props.run : undefined}
      style={{
        flexDirection: "row",
        alignItems: "stretch",
        gap: 9,
        minHeight: 54,
      }}
      activeStyle={{ backgroundColor: p().well }}
    >
      <View style={{ width: timeWidth(), paddingTop: 12, flexShrink: 0 }}>
        <DesignText variant="caption" tone="muted" numeric>
          {props.row.time?.slice(0, 5) ?? "—"}
        </DesignText>
      </View>
      <View style={{ width: 8, alignItems: "center" }} accessibilityElementsHidden>
        <View style={{ width: 1, height: 8 + 9 * fontScale(), backgroundColor: p().line }} />
        <View style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: mark() }} />
        {!props.last && <View style={{ width: 1, flex: 1, backgroundColor: p().line }} />}
      </View>
      <View style={{ flex: 1, minWidth: 0, gap: 8, paddingVertical: 10 }}>
        <View
          style={{
            flexDirection: stacked() ? "column" : "row",
            alignItems: stacked() ? "stretch" : "baseline",
            gap: stacked() ? 2 : 6,
          }}
        >
          <View style={{ flex: stacked() ? undefined : 1, minWidth: 0, gap: 2 }}>
            <DesignText variant="headline">{title()}</DesignText>
            {!stacked() && !!subtitle() && (
              <DesignText variant="caption" tone="muted">
                {subtitle()}
              </DesignText>
            )}
          </View>
          <View
            style={{
              flexDirection: "row",
              flexWrap: "wrap",
              alignItems: "baseline",
              columnGap: 8,
              maxWidth: "100%",
            }}
          >
            {stacked() && !!subtitle() && (
              <DesignText variant="caption" tone="muted">
                {subtitle()}
              </DesignText>
            )}
            <View style={{ flexGrow: 1, alignItems: "flex-end", maxWidth: "100%", gap: 2 }}>
              {values().map((value) => (
                <DesignText variant="amount" numeric>
                  {value}
                </DesignText>
              ))}
            </View>
          </View>
        </View>
        {props.children}
      </View>
    </View>
  );
}

/** A single receipt queue is one tap target. Mixed work shares a count and
 * retains its source-specific destinations; drafts never enter saved totals. */
export function PendingWork(props: {
  drafts: number;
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
  const next = () => {
    switch (props.receiptAction) {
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
  };
  const onlyReceipts = () => props.receipts > 0 && props.receipts === total();
  const receipts = () => tr("待核对 · %{n} 张凭证", { n: props.receipts });
  const instruction = () => (props.statement ? tr("请先完成账单核对") : (next() ?? undefined));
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
        {!onlyReceipts() && (
          <View style={{ flexDirection: "row", alignItems: "center", gap: 7 }}>
            <View style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: p().caution }} />
            <DesignText variant="headline">{title()}</DesignText>
          </View>
        )}
        {props.statement && (
          <ActionRow
            label={tr("核对账单")}
            subtitle={tr("继续未完成的导入")}
            id="resume-statement"
            run={props.resume}
          />
        )}
        {props.receipts > 0 && (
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
