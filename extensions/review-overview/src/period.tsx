import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText } from "naviwealth-sdk/ui";
import { fontScale, View } from "nsh";
import { span } from "./format";
import { MAX_BACK, periodKey, periodLabel, periodOptions, type Selection } from "./selection";
import { Action, Segments, Stack } from "./ui";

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
  function setPeriod(value: string) {
    const [period, back] = value.split("-");
    if (period === "week" || period === "month") {
      props.onChange({ ...props.selection, period, back: Number(back) });
    }
  }
  const options = () =>
    periodOptions(props.selection).map(({ value, label }) => ({
      value,
      label,
      accessibilityLabel: `期间: ${label}`,
    }));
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
      props.summary.selection.back === 0 ? "进行中" : null,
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
