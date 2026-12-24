import { ActionButton, ActionRow, Caption, Stack } from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, palette } from "naviwealth-sdk/ui";
import { computed, View } from "nsh";
import { interval } from "./history";
import { tr } from "./i18n";
import { useMovement } from "./movement";

type Result = NaviExtension.AssetHistoryBreakdownResult;
type Event = NonNullable<Result["events"]>[string][number];
const events: Record<Event, string> = {
  income: tr("收入"),
  spending: tr("支出"),
  trade: tr("交易"),
  dividend: tr("分红"),
  opening: tr("期初录入"),
  adjustment: tr("余额调整"),
};
const magnitude = (value: bigint) => (value < 0n ? -value : value);

export function Attribution(props: { result: Result }) {
  const p = palette();
  const movement = useMovement();
  const rows = computed(() => {
    const c = props.result.contributions;
    if (!c) {
      return [];
    }
    const parts: [string, string][] = [
      [tr("收入"), c.income_minor],
      [tr("支出"), c.spending_minor],
      [tr("投资收益"), c.investment_minor],
      [tr("汇率"), c.exchange_minor],
      [tr("期初录入"), c.openings_minor],
      [tr("余额调整"), c.adjustments_minor],
    ];
    return parts
      .filter(([, value]) => value !== "0")
      .map(([label, value]) => ({ label, value: BigInt(value) }));
  });
  const largest = computed(() =>
    rows().reduce((max, r) => {
      const value = magnitude(r.value);
      // biome-ignore lint/complexity/useMathMinMax: Math.max rejects bigint.
      return value > max ? value : max;
    }, 1n),
  );
  return (
    <Stack gap={12} testID="asset-attribution">
      <View
        style={{
          flexDirection: "row",
          alignItems: "baseline",
          justifyContent: "space-between",
          flexWrap: "wrap",
          gap: 6,
        }}
      >
        <DesignText variant="headline">{tr("净资产变动")}</DesignText>
        <DesignText variant="headline" numeric>
          {props.result.change_minor === null
            ? "—"
            : displayAmount(props.result.change_minor, "CNY", true)}
        </DesignText>
      </View>
      <Caption text={interval(props.result.from, props.result.to)} />
      <If when={rows().length === 0}>
        <Caption
          text={
            props.result.status === "complete"
              ? tr("本期没有变动")
              : tr("缺少可比估值，暂时无法拆分。")
          }
        />
      </If>
      <Each of={rows()} key={(r) => r.label}>
        {(row) => {
          const tone = () => movement(row().value);
          const length = () => Number((magnitude(row().value) * 10000n) / largest());
          return (
            <View style={{ flexDirection: "row", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
              <View style={{ width: 76 }}>
                <DesignText variant="subhead">{row().label}</DesignText>
              </View>
              <View
                style={{
                  flexDirection: "row",
                  flex: 1,
                  minWidth: 48,
                  alignItems: "center",
                  height: 18,
                }}
              >
                {([false, true] as const).map((right) => (
                  <View
                    style={{ flex: 1, height: 6, flexDirection: right ? "row" : "row-reverse" }}
                  >
                    <If when={right === row().value > 0n}>
                      <View
                        style={{
                          flexGrow: length(),
                          minWidth: 2,
                          backgroundColor: p()[tone()],
                          borderRadius: 3,
                        }}
                      />
                      <View style={{ flexGrow: 10000 - length() }} />
                    </If>
                  </View>
                ))}
                <View
                  style={{
                    position: "absolute",
                    left: "50%",
                    width: 1,
                    height: 16,
                    backgroundColor: p().lineStrong,
                  }}
                />
              </View>
              <View style={{ minWidth: 102, alignItems: "flex-end" }}>
                <DesignText variant="subhead" numeric tone={tone()}>
                  {displayAmount(String(row().value), "CNY", true)}
                </DesignText>
              </View>
            </View>
          );
        }}
      </Each>
      <If when={props.result.from < props.result.to}>
        <ActionButton
          variant="inline"
          id="ask-asset-change"
          icon="sparkle"
          label={tr("问助手：这段时间为什么变化？")}
          run={{ type: "ask-asset-change", from: props.result.from, to: props.result.to }}
        />
      </If>
      <If when={Object.keys(props.result.events ?? {}).length > 0}>
        <Stack gap={0}>
          <DesignText variant="headline">{tr("区间事件")}</DesignText>
          <Each of={Object.entries(props.result.events ?? {}).reverse()} key={(pair) => pair[0]}>
            {(pair) => (
              <ActionRow
                label={civilDate(pair()[0], undefined, true, true)}
                value={pair()[1]
                  .map((k) => events[k])
                  .join(" · ")}
                id={`event-${pair()[0]}`}
                run={{ type: "open-page", route: "history-at", params: { day: pair()[0] } }}
              />
            )}
          </Each>
        </Stack>
      </If>
    </Stack>
  );
}
