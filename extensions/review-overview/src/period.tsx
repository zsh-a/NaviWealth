import { calendarMonth, civilDate } from "naviwealth-sdk/format";
import type { QueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  Calendar,
  DesignText,
  DisclosureChevron,
  IconAction,
  PillSwitch,
  pressed,
  selectionHaptic,
  TaskSheet,
  useSwitchHint,
} from "naviwealth-sdk/ui";
import { computed, linkedSignal, View } from "nsh";
import { Button } from "nsh/base";
import { span } from "./format";
import { tr } from "./i18n";
import { MAX_BACK, periodLabel, type ReviewCalendar, type Selection } from "./selection";

type Summary = {
  selection: Selection;
  current: NaviExtension.ReviewSpan;
  previous: NaviExtension.ReviewSpan;
  previous_full: NaviExtension.ReviewSpan;
};

// Keep dates intact between the arrows. Put the year beside the period
// only when needed; the accessible name retains the full civil dates.
function periodHeading(summary: Summary | undefined, today: string) {
  if (!summary || summary.selection.period === "month") {
    const dates = summary ? calendarMonth(summary.current.from, true) : "…";
    return { dates, years: "", label: dates };
  }
  const { current } = summary;
  const start = current.from.slice(0, 4);
  const end = current.to.slice(0, 4);
  if (start !== end) {
    return {
      dates: `${civilDate(current.from)} – ${civilDate(current.to)}`,
      years: `${start}–${end}`,
      label: span(current),
    };
  }
  const years = today && start !== today.slice(0, 4) ? start : "";
  return { dates: span(current, false), years, label: span(current, !!years) };
}

export function PeriodSwitch(props: { calendar: ReviewCalendar }) {
  const calendar = props.calendar;
  return (
    <PillSwitch
      label={tr("期间")}
      idPrefix="period"
      options={[
        { value: "week", label: tr("周"), disabled: !calendar.available("week") },
        { value: "month", label: tr("月"), disabled: !calendar.available("month") },
      ]}
      selected={calendar.selection().period}
      onChange={calendar.changePeriod}
    />
  );
}

/** The one period header of every Review page: the period's name and state,
 * its dates as the title, adjacent-period steps and a week/month pill.
 * `currencies` adds the amount currency (Finance only). */
export function Period(props: {
  calendar: ReviewCalendar;
  query: QueryResource<Summary>;
  comparison: "full" | "matched";
  headerSwitch?: boolean;
  currencies?: boolean;
}) {
  const calendar = props.calendar;
  const s = calendar.selection;
  const q = props.query;
  const shown = () => q.display()?.selection ?? s();
  const heading = computed(() => periodHeading(q.display(), calendar.today()));
  const hint = useSwitchHint(q);
  const caption = () =>
    [
      periodLabel(shown()),
      hint() === "updating" ? tr("更新中") : hint() === "failed" ? tr("更新未完成") : null,
    ]
      .filter(Boolean)
      .join(" · ");
  const period = computed(() => s().period);
  const choosing = linkedSignal(() => {
    period();
    return false;
  });
  const jump = (back: number) => {
    choosing.set(false);
    return calendar.jump(back);
  };
  const step = (delta: number) => {
    // The jump chips and native date picker already signal their own selection.
    if (jump(s().back + delta)) {
      selectionHaptic();
    }
  };
  let origin = 0;
  let swiping = false;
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
            swiping = false;
          }}
          onMoveShouldSetResponder={(_, g) =>
            g.numberActiveTouches === 1 &&
            Math.abs(g.dx) > 10 &&
            Math.abs(g.dx) > Math.abs(g.dy) * 1.6
          }
          onResponderGrant={() => {
            swiping = true;
            return true;
          }}
          onResponderRelease={(e) => {
            const dx = e.pageX - origin;
            if (Math.abs(dx) >= 42) {
              step(dx > 0 ? 1 : -1);
            }
          }}
          style={{ flex: 1, minWidth: 0 }}
        >
          <Button
            testID="review-choose-period"
            disabled={!q.data() || !calendar.today()}
            accessibilityLabel={[tr("选择期间"), heading().label, caption()].join(" · ")}
            accessibilityState={{ expanded: choosing() }}
            onPress={() => {
              // Android can dispatch the child press after a parent swipe.
              if (!swiping) {
                choosing.set(!choosing());
              }
            }}
            style={{
              minHeight: 48,
              justifyContent: "center",
              gap: 1,
              paddingHorizontal: 2,
              alignItems: "center",
              backgroundColor: "transparent",
            }}
            activeStyle={pressed("row")}
          >
            <DesignText variant="title" fit numeric>
              {heading().dates}
            </DesignText>
            <View
              style={{
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "center",
                flexWrap: "wrap",
                columnGap: 8,
              }}
            >
              {!!heading().years && (
                <DesignText numeric variant="caption" tone="muted">
                  {heading().years}
                </DesignText>
              )}
              <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
                <DesignText variant="caption" tone={shown().back === 0 ? "accent" : "muted"}>
                  {caption()}
                </DesignText>
                <DisclosureChevron expanded={choosing()} size={12} />
              </View>
            </View>
          </Button>
        </View>
        <IconAction
          icon="chevron"
          label={tr("较近一期")}
          id="newer"
          disabled={s().back === 0}
          run={() => step(-1)}
        />
      </View>
      <If when={choosing() && calendar.today() ? q.data() : undefined}>
        {(read) => (
          <TaskSheet
            open
            id="review-calendar"
            mode="compact"
            title={period() === "week" ? tr("选择一周") : tr("选择月份")}
            closeLabel={tr("关闭")}
            close={() => choosing.set(false)}
          >
            <View
              style={{ flexDirection: "row", justifyContent: "center", gap: 12, flexWrap: "wrap" }}
            >
              {(period() === "week" ? [tr("本周"), tr("上周")] : [tr("本月"), tr("上月")]).map(
                (label, back) => (
                  <Action
                    id={`jump-${back}`}
                    label={label}
                    variant="inline"
                    feedback="selection"
                    run={() => jump(back)}
                  />
                ),
              )}
            </View>
            <Calendar
              mode={period()}
              value={read().current.from}
              through={read().current.to}
              earliest={calendar.earliest()}
              latest={calendar.today()}
              onChange={(day) => {
                choosing.set(false);
                calendar.pick(day);
              }}
            />
            <DesignText variant="subhead" tone="muted">
              {props.comparison === "full"
                ? tr("前期完整区间：%{v}", { v: span(read().previous_full) })
                : tr("对比期间：%{v}", { v: span(read().previous) })}
            </DesignText>
          </TaskSheet>
        )}
      </If>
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
          {!props.headerSwitch && <PeriodSwitch calendar={calendar} />}
          {props.currencies && (
            <PillSwitch
              label={tr("金额币种")}
              idPrefix="currency"
              options={(["CNY", "HKD", "USD"] as const).map((value) => ({ value, label: value }))}
              selected={s().currency}
              onChange={(currency) => s.set({ ...s(), currency })}
            />
          )}
        </View>
      )}
    </View>
  );
}
