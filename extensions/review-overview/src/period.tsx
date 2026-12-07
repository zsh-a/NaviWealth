import { View } from "nsh";
import { span } from "./format";
import { MAX_BACK, periodKey, periodLabel, periodOptions, type Selection } from "./selection";
import { Action, Label, Panel, Segments, Stack } from "./ui";

export function Period(props: {
  selection: Selection;
  summary?: { current: NaviExtension.ReviewSpan; previous_full: NaviExtension.ReviewSpan };
  onChange: (selection: Selection) => void;
  overview?: boolean;
}) {
  function setPeriod(value: string) {
    const [period, back] = value.split("-");
    if (period === "week" || period === "month") {
      props.onChange({ ...props.selection, period, back: Number(back) });
    }
  }
  return (
    <Stack>
      <Segments
        label="期间"
        selected={periodKey(props.selection)}
        onChange={setPeriod}
        options={periodOptions(props.selection).map(({ value, label }) => ({
          value,
          label,
          detail:
            props.overview && props.summary
              ? value === periodKey(props.selection)
                ? span(props.summary.current)
                : value === `${props.selection.period}-${props.selection.back + 1}`
                  ? span(props.summary.previous_full)
                  : undefined
              : undefined,
        }))}
      />
      {props.summary && (
        <Label>
          {periodLabel(props.selection)} · {span(props.summary.current)}
          {props.selection.back === 0 ? " · 进行中" : ""}
        </Label>
      )}
      {!props.overview && <PeriodControls selection={props.selection} onChange={props.onChange} />}
    </Stack>
  );
}

export function PeriodControls(props: {
  selection: Selection;
  onChange: (selection: Selection) => void;
}) {
  return (
    <Panel title="回顾期间" plain>
      <View style={{ flexDirection: "row", gap: 12 }}>
        {props.selection.back < MAX_BACK && (
          <Action
            label="较早一期"
            id="older"
            onPress={() => props.onChange({ ...props.selection, back: props.selection.back + 1 })}
          />
        )}
        {props.selection.back > 0 && (
          <Action
            label="较近一期"
            id="newer"
            onPress={() => props.onChange({ ...props.selection, back: props.selection.back - 1 })}
          />
        )}
      </View>
      <Segments
        label="金额币种"
        selected={props.selection.currency}
        options={(["CNY", "HKD", "USD"] as const).map((value) => ({ value, label: value }))}
        onChange={(currency) => props.onChange({ ...props.selection, currency })}
      />
    </Panel>
  );
}
