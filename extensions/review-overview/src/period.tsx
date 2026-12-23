import { chinese } from "naviwealth-sdk/i18n";
import type { QueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DateField,
  DesignText,
  DisclosureChevron,
  IconAction,
  PillSwitch,
  pressed,
  Reveal,
  selectionHaptic,
  useSwitchHint,
} from "naviwealth-sdk/ui";
import { computed, linkedSignal, View } from "nsh";
import { Button } from "nsh/base";
import { span } from "./format";
import { tr } from "./i18n";
import { MAX_BACK, periodJump, periodLabel, type Selection } from "./selection";

type Summary = {
  selection: Selection;
  current: NaviExtension.ReviewSpan;
  previous_full: NaviExtension.ReviewSpan;
};

/** `2026-11-30`–`2026-12-06` as 11月30日 – 12月6日; a whole month as 2026年11月. */
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

function rangeTitle({ selection, current }: Summary): string {
  if (selection.period === "week") {
    return span(current, false, true);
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
  compactComparison?: boolean;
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
  const period = computed(() => s().period);
  const choosing = linkedSignal(() => {
    period();
    return false;
  });
  const jump = (back: number) => {
    choosing.set(false);
    if (back >= 0 && back <= MAX_BACK && back !== s().back) {
      props.onChange({ ...s(), back });
      return true;
    }
    return false;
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
            disabled={!q.data()}
            accessibilityLabel={[tr("选择期间"), title(), caption()].join(" · ")}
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
            <DesignText variant="title" fit={title().length <= 15} numeric>
              {title()}
            </DesignText>
            <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
              <DesignText variant="caption" tone={shown().back === 0 ? "accent" : "muted"}>
                {caption()}
              </DesignText>
              <DisclosureChevron expanded={choosing()} size={12} />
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
      <Reveal
        open={choosing() && !!q.data()}
        content={
          <If when={choosing() ? q.data() : undefined}>
            {(read) => {
              const range = computed(() => periodJump(read().selection, read().current.from));
              return (
                <View style={{ gap: 4 }}>
                  <View style={{ flexDirection: "row", justifyContent: "center", gap: 8 }}>
                    {[0, 1].map((back) => (
                      <Action
                        id={`jump-${back}`}
                        label={periodLabel({ ...s(), back })}
                        size="compact"
                        selected={back === s().back}
                        run={() => jump(back)}
                      />
                    ))}
                  </View>
                  {props.compactComparison && props.compare && (
                    <DesignText variant="caption" tone="muted">
                      {props.compare}
                    </DesignText>
                  )}
                  <DateField
                    testID="review-jump-date"
                    label={tr("按日期跳转")}
                    value={read().current.to}
                    earliest={range().earliest}
                    noFuture
                    immediate
                    onChange={(day) => jump(range().offset(day))}
                  />
                </View>
              );
            }}
          </If>
        }
      />
      {!props.compactComparison && props.compare && (
        <DesignText variant="caption" tone="muted">
          {props.compare}
        </DesignText>
      )}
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
    </View>
  );
}
