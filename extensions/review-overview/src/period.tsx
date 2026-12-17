import { chinese } from "naviwealth-sdk/i18n";
import type { QueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, IconAction, PillSwitch, useSwitchHint } from "naviwealth-sdk/ui";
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
  query: QueryResource<Summary>;
  compare?: string;
  onChange: (selection: Selection) => void;
  headerSwitch?: boolean;
  currencies?: boolean;
}) {
  const s = () => props.selection;
  const q = props.query;
  const shown = () => q.display()?.selection ?? s();
  const title = () => {
    const summary = q.display();
    return summary ? rangeTitle(summary) : "…";
  };
  const hint = useSwitchHint(q);
  const caption = () =>
    [
      periodLabel(shown()),
      hint() === "updating" ? tr("更新中") : hint() === "failed" ? tr("更新未完成") : null,
    ]
      .filter(Boolean)
      .join(" · ");
  const step = (delta: number) => {
    const back = s().back + delta;
    if (back >= 0 && back <= MAX_BACK) {
      props.onChange({ ...s(), back });
    }
  };
  let origin = 0;
  return (
    <View style={{ gap: 10 }}>
      <View style={{ flexDirection: "row", alignItems: "center" }}>
        <IconAction
          icon="back"
          label={tr("较早一期")}
          id="older"
          disabled={s().back >= MAX_BACK}
          run={() => step(1)}
        />
        <View
          testID="review-presented-period"
          onTouchStart={(e) => {
            origin = e.pageX;
          }}
          onMoveShouldSetResponder={(_, g) =>
            g.numberActiveTouches === 1 &&
            Math.abs(g.dx) > 10 &&
            Math.abs(g.dx) > Math.abs(g.dy) * 1.6
          }
          onResponderGrant={() => true}
          onResponderRelease={(e) => {
            const dx = e.pageX - origin;
            if (Math.abs(dx) >= 42) {
              step(dx > 0 ? 1 : -1);
            }
          }}
          style={{ flex: 1, minWidth: 0, gap: 1, paddingHorizontal: 2, alignItems: "center" }}
        >
          <DesignText variant="title" fit={title().length <= 15} numeric>
            {title()}
          </DesignText>
          <DesignText variant="caption" tone={shown().back === 0 ? "accent" : "muted"}>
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
      {(!props.headerSwitch || props.currencies) && (
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: props.currencies ? "space-between" : "center",
            flexWrap: "wrap",
            gap: 6,
          }}
        >
          {!props.headerSwitch && <PeriodSwitch selection={s()} onChange={props.onChange} />}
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
