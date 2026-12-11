import { chinese } from "naviwealth-sdk/i18n";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, IconAction, palette } from "naviwealth-sdk/ui";
import { fontScale, View } from "nsh";
import { Tab, Tabs } from "nsh/base";
import { tr } from "./i18n";
import { MAX_BACK, periodLabel, type Selection } from "./selection";

type Summary = {
  selection: Selection;
  current: NaviExtension.ReviewSpan;
  previous_full: NaviExtension.ReviewSpan;
};

/** `2026-11-30`–`2026-12-06` as 11月30日 – 12月6日; a whole month as 2026年11月. */
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

export function rangeTitle(selection: Selection, span: NaviExtension.ReviewSpan): string {
  const [fy, fm, fd] = span.from.split("-").map(Number);
  const [ty, tm, td] = span.to.split("-").map(Number);
  const crossYear = fy !== ty;
  if (chinese()) {
    // i18n-ignore: the Chinese calendar format itself.
    if (selection.period === "month") {
      return `${fy}年${fm}月`;
    }
    // i18n-ignore
    return `${crossYear ? `${fy}年` : ""}${fm}月${fd}日 – ${crossYear ? `${ty}年` : ""}${tm}月${td}日`;
  }
  if (selection.period === "month") {
    return `${MONTHS[fm - 1]} ${fy}`;
  }
  const end = fm === tm && !crossYear ? `${td}` : `${MONTHS[tm - 1]} ${td}`;
  return `${MONTHS[fm - 1]} ${fd}${crossYear ? `, ${fy}` : ""} – ${end}${crossYear ? `, ${ty}` : ""}`;
}

/** A compact pill switch on NSH's Tabs: a sunken track holding a raised
 * pill under the chosen option, for two or three short choices. */
export function PillSwitch<T extends string>(props: {
  label: string;
  options: readonly { value: T; label: string }[];
  selected: T;
  onChange: (value: T) => void;
  idPrefix: string;
}) {
  const p = palette();
  return (
    <Tabs
      orientation="horizontal"
      accessibilityLabel={props.label}
      style={{
        flexDirection: "row",
        padding: 2,
        borderRadius: 16,
        backgroundColor: p().well,
        alignSelf: "flex-start",
      }}
      indicatorStyle={{
        top: 2,
        bottom: 2,
        borderRadius: 14,
        backgroundColor: p().surface,
      }}
    >
      {props.options.map((option) => (
        <Tab
          testID={`extension-action-${props.idPrefix}-${option.value}`}
          accessibilityLabel={`${props.label}: ${option.label}`}
          selected={option.value === props.selected}
          onPress={() => {
            if (option.value !== props.selected) {
              props.onChange(option.value);
            }
          }}
          hitSlop={4}
          style={{
            minWidth: 44,
            minHeight: 32,
            paddingHorizontal: 12,
            alignItems: "center",
            justifyContent: "center",
            backgroundColor: "transparent",
          }}
        >
          <DesignText variant="callout" tone={option.value === props.selected ? "ink" : "muted"}>
            {option.label}
          </DesignText>
        </Tab>
      ))}
    </Tabs>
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
  overview?: boolean;
  currencies?: boolean;
  pending?: boolean;
  updating?: boolean;
}) {
  const s = () => props.selection;
  const title = () =>
    props.summary ? rangeTitle(props.summary.selection, props.summary.current) : "…";
  const caption = () =>
    [
      periodLabel(props.summary?.selection ?? s()),
      (props.summary?.selection ?? s()).back === 0 ? tr("进行中") : null,
      props.pending ? (props.updating ? tr("更新中") : tr("更新未完成")) : null,
    ]
      .filter(Boolean)
      .join(" · ");
  const step = (delta: number) => props.onChange({ ...s(), back: s().back + delta });
  const stacked = () => fontScale() > 1.25;
  return (
    <View style={{ gap: 10 }}>
      <View
        style={{
          flexDirection: stacked() ? "column" : "row",
          alignItems: stacked() ? "flex-start" : "center",
          justifyContent: "space-between",
          gap: 8,
        }}
      >
        <View style={{ flexDirection: "row", alignItems: "center", flex: 1, minWidth: 0 }}>
          <IconAction
            icon="back"
            label={tr("较早一期")}
            id="older"
            disabled={s().back >= MAX_BACK}
            run={() => step(1)}
          />
          <View
            testID="review-presented-period"
            style={{ flex: 1, minWidth: 0, gap: 1, paddingHorizontal: 2 }}
          >
            <DesignText variant="caption" tone={s().back === 0 ? "accent" : "muted"}>
              {caption()}
            </DesignText>
            <DesignText variant="title" fit>
              {title()}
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
        <PillSwitch
          label={tr("期间")}
          idPrefix="period"
          options={[
            { value: "week", label: tr("周") },
            { value: "month", label: tr("月") },
          ]}
          selected={s().period}
          onChange={(period) => props.onChange({ ...s(), period, back: 1 })}
        />
      </View>
      {props.compare && (
        <DesignText variant="caption" tone="muted">
          {props.compare}
        </DesignText>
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
  );
}
