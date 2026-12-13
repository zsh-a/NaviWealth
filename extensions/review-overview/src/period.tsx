import { chinese } from "naviwealth-sdk/i18n";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, IconAction, PillSwitch } from "naviwealth-sdk/ui";
import { fontScale, View, windowSize } from "nsh";
import { span } from "./format";
import { tr } from "./i18n";
import { MAX_BACK, periodLabel, type Selection } from "./selection";

type Summary = {
  selection: Selection;
  current: NaviExtension.ReviewSpan;
  previous_full: NaviExtension.ReviewSpan;
};

/** `2026-11-30`–`2026-12-06` as 11月30日 – 12月6日; a whole month as 2026年11月. */
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

function rangeTitle({ selection, current }: Summary): string {
  if (selection.period === "week") {
    return span(current, false, windowSize().width / fontScale() < 330);
  }
  const [year, month] = current.from.split("-").map(Number);
  // i18n-ignore: month and year in the user's calendar order.
  return chinese() ? `${year}年${month}月` : `${MONTHS[month - 1]} ${year}`;
}

export function PeriodSwitch(props: {
  selection: Selection;
  onChange: (value: Selection) => void;
}) {
  return (
    <PillSwitch
      label={tr("期间")}
      idPrefix="period"
      options={[
        { value: "week", label: tr("周") },
        { value: "month", label: tr("月") },
      ]}
      selected={props.selection.period}
      onChange={(period) => props.onChange({ ...props.selection, period, back: 1 })}
    />
  );
}

/** The one period header of every Review page: the period's name and state,
 * its dates as the title, adjacent-period steps and a week/month pill.
 * `currencies` adds the amount currency (Finance only). */
export function Period(props: {
  selection: Selection;
  summary?: Summary;
  compare?: string;
  onChange: (selection: Selection) => void;
  headerSwitch?: boolean;
  currencies?: boolean;
  pending?: boolean;
  updating?: boolean;
}) {
  const s = () => props.selection;
  const title = () => (props.summary ? rangeTitle(props.summary) : "…");
  const caption = () =>
    [
      periodLabel(props.summary?.selection ?? s()),
      props.pending ? (props.updating ? tr("更新中") : tr("更新未完成")) : null,
    ]
      .filter(Boolean)
      .join(" · ");
  const step = (delta: number) => props.onChange({ ...s(), back: s().back + delta });
  const stacked = () => windowSize().width / fontScale() < 420 || title().length > 15;
  return (
    <View style={{ gap: 10 }}>
      <View
        style={{
          flexDirection: stacked() ? "column" : "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 8,
        }}
      >
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            flex: stacked() ? undefined : 1,
            alignSelf: "stretch",
            minWidth: 0,
          }}
        >
          <IconAction
            icon="back"
            label={tr("较早一期")}
            id="older"
            disabled={s().back >= MAX_BACK}
            run={() => step(1)}
          />
          <View
            testID="review-presented-period"
            style={{ flex: 1, minWidth: 0, gap: 1, paddingHorizontal: 2, alignItems: "center" }}
          >
            <DesignText variant="title" fit={title().length <= 15} numeric>
              {title()}
            </DesignText>
            <DesignText variant="caption" tone={s().back === 0 ? "accent" : "muted"}>
              {caption()}
            </DesignText>
          </View>
          <IconAction
            icon="chevron"
            label={tr("较近一期")}
            id="newer"
            disabled={s().back === 0}
            run={() => step(-1)}
          />
        </View>
        {!props.headerSwitch && !stacked() && (
          <PeriodSwitch selection={s()} onChange={props.onChange} />
        )}
      </View>
      {((!props.headerSwitch && stacked()) || props.currencies) && (
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: props.currencies ? "space-between" : "center",
            flexWrap: "wrap",
            gap: 6,
          }}
        >
          {!props.headerSwitch && stacked() && (
            <PeriodSwitch selection={s()} onChange={props.onChange} />
          )}
          {props.currencies && (
            <PillSwitch
              label={tr("金额币种")}
              idPrefix="currency"
              options={(["CNY", "HKD", "USD"] as const).map((value) => ({ value, label: value }))}
              selected={s().currency}
              onChange={(currency) => props.onChange({ ...s(), currency })}
            />
          )}
        </View>
      )}
      {props.compare && (
        <DesignText variant="caption" tone="muted">
          {props.compare}
        </DesignText>
      )}
    </View>
  );
}
