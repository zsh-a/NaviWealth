import { shiftDay } from "naviwealth-sdk/dates";
import { useDay } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline } from "naviwealth-sdk/ui";
import { fontScale, locale, localeSettings, View } from "nsh";
import { span } from "./format";
import {
  MAX_BACK,
  matches,
  periodKey,
  periodLabel,
  periodOptions,
  type Selection,
} from "./selection";
import { Action, Segments, Stack } from "./ui";

function shortSpan(value: NaviExtension.ReviewSpan, today: string, ongoing: boolean): string {
  const month = Number(value.from.slice(5, 7));
  const endMonth = Number(value.to.slice(5, 7));
  const year = value.from.slice(0, 4);
  const toYear = value.to.slice(0, 4);
  const startDay = Number(value.from.slice(8, 10));
  const endDay = Number(value.to.slice(8, 10));
  const showYear = (today && year !== today.slice(0, 4)) || year !== toYear;
  const from = `${showYear ? `${year}年` : ""}${month}月${startDay}日`;
  if (value.from === value.to) {
    return from;
  }
  // Cross-month ranges and in-progress labels share a compact column. The
  // full inclusive date span remains available in every review detail.
  if (!showYear && (ongoing || month !== endMonth)) {
    return month === endMonth
      ? `${month}月${startDay}—${endDay}日`
      : `${month}/${startDay}—${endMonth}/${endDay}`;
  }
  const to = `${year !== toYear ? `${toYear}年` : ""}${month === endMonth && year === toYear ? "" : `${endMonth}月`}${endDay}日`;
  return `${from}—${to}`;
}

// Only preview labels for already identified calendar choices. The selected
// period's actual inclusive span comes from the host's Review summary.
function calendarPreview(
  day: string,
  period: Selection["period"],
  back: number,
): NaviExtension.ReviewSpan | undefined {
  if (!day) {
    return undefined;
  }
  const date = new Date(`${day}T00:00:00Z`);
  if (period === "week") {
    const language = locale();
    const sunday =
      !language.toLowerCase().startsWith("zh") &&
      /-[a-z]{2}(?:-|$)/i.test(language) &&
      localeSettings().firstDayOfWeek === 7;
    const offset = (date.getUTCDay() + (sunday ? 0 : 6)) % 7;
    const from = shiftDay(day, -offset - back * 7);
    return { from, to: back === 0 ? day : shiftDay(from, 6) };
  }
  const month = Number(day.slice(5, 7)) - 1 - back;
  const from = new Date(Date.UTC(date.getUTCFullYear(), month, 1)).toISOString().slice(0, 10);
  return {
    from,
    to:
      back === 0
        ? day
        : new Date(Date.UTC(date.getUTCFullYear(), month + 1, 0)).toISOString().slice(0, 10),
  };
}

export function Period(props: {
  selection: Selection;
  summary?: {
    selection: Selection;
    current: NaviExtension.ReviewSpan;
    previous_full: NaviExtension.ReviewSpan;
  };
  compare?: string;
  onChange: (selection: Selection) => void;
  overview?: boolean;
  currencies?: boolean;
  pending?: boolean;
  updating?: boolean;
}) {
  const { day } = useDay();
  function setPeriod(value: string) {
    const [period, back] = value.split("-");
    if (period === "week" || period === "month") {
      props.onChange({ ...props.selection, period, back: Number(back) });
    }
  }
  const options = () =>
    periodOptions(props.selection).map(({ value, label }) => {
      const [period, offset] = value.split("-") as [Selection["period"], string];
      const back = Number(offset);
      const summary =
        props.summary && matches(props.summary.selection, props.selection)
          ? props.summary
          : undefined;
      const exact =
        summary &&
        (value === periodKey(props.selection)
          ? summary.current
          : period === props.selection.period && back === props.selection.back + 1
            ? summary.previous_full
            : undefined);
      const range = exact || calendarPreview(day(), period, back);
      return {
        value,
        label:
          props.overview && period === "month" && range
            ? `${day() && range.from.slice(0, 4) !== day().slice(0, 4) ? `${range.from.slice(0, 4)}年` : ""}${Number(range.from.slice(5, 7))}月`
            : label,
        accessibilityLabel: `期间: ${label}`,
        detail:
          props.overview && range
            ? `${back === 0 ? "进行中 · " : ""}${shortSpan(range, day(), back === 0)}`
            : undefined,
      };
    });
  const detail = () => {
    if (!props.summary) {
      return "正在读取期间";
    }
    const prefix = props.pending
      ? props.updating
        ? "更新中 · 当前显示 "
        : "更新未完成 · 当前显示 "
      : "";
    const parts = [
      `${prefix}${periodLabel(props.summary.selection)}`,
      span(props.summary.current),
      props.summary.selection.back === 0 && !props.overview ? "进行中" : null,
      props.overview && props.currencies ? props.summary.selection.currency : null,
    ].filter(Boolean);
    return parts.join(" · ");
  };
  return (
    <Stack gap={6}>
      <Segments
        label="期间"
        alignment="start"
        selected={periodKey(props.selection)}
        onChange={setPeriod}
        options={options()}
      />
      <PeriodControls
        selection={props.selection}
        onChange={props.onChange}
        currencies={props.currencies}
        detail={detail()}
        compare={props.compare}
        detailTestID={props.overview ? "review-presented-period" : undefined}
      />
    </Stack>
  );
}

export function PeriodControls(props: {
  selection: Selection;
  onChange: (selection: Selection) => void;
  currencies?: boolean;
  detail?: string;
  compare?: string;
  detailTestID?: string;
}) {
  return (
    <Stack gap={4}>
      <Hairline />
      <View
        style={{
          flexDirection: fontScale() > 1.25 ? "column" : "row",
          alignItems: fontScale() > 1.25 ? "stretch" : "center",
          justifyContent: "space-between",
          gap: 4,
        }}
      >
        <View style={{ flex: 1, minWidth: 0, gap: 2, paddingVertical: 4 }}>
          <DesignText variant="caption" tone="muted" testID={props.detailTestID}>
            {props.detail ?? "回顾期间"}
          </DesignText>
          {props.compare && (
            <DesignText variant="caption" tone="muted">
              {props.compare}
            </DesignText>
          )}
        </View>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
          {props.selection.back < MAX_BACK && (
            <Action
              label="较早一期"
              quiet
              size="compact"
              id="older"
              onPress={() => props.onChange({ ...props.selection, back: props.selection.back + 1 })}
            />
          )}
          {props.selection.back > 0 && (
            <Action
              label="较近一期"
              quiet
              size="compact"
              id="newer"
              onPress={() => props.onChange({ ...props.selection, back: props.selection.back - 1 })}
            />
          )}
        </View>
      </View>
      {props.currencies && (
        <Segments
          label="金额币种"
          alignment="start"
          selected={props.selection.currency}
          options={(["CNY", "HKD", "USD"] as const).map((value) => ({ value, label: value }))}
          onChange={(currency) => props.onChange({ ...props.selection, currency })}
        />
      )}
    </Stack>
  );
}
