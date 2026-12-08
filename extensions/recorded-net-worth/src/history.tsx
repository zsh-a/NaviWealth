import { formatNativeAmount, minorParts } from "naviwealth-sdk/assets/money";
import {
  ActionRow,
  Caption,
  Choice,
  Facts,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, View } from "nsh";
import { missingLabel, Pager, PERIODS, type Period } from "./common";

type History = NaviExtension.SnapshotHistoryResult;

/** Only chart geometry converts to numbers; the original cents remain exact. */
function chartValue(minor: string): number | null {
  const exact = BigInt(minor);
  const limit = 100_000_000_000_000n;
  if (exact < -limit || exact > limit) {
    return null;
  }
  const value = Number(exact) / 100;
  return BigInt(Math.round(value * 100)) === exact ? value : null;
}

function changeLabel(minor: string): string {
  const { sign, decimal } = minorParts(minor);
  return `CNY ${BigInt(minor) > 0n ? "+" : sign}${decimal}`;
}

function Trend(props: { data: History; requested: Period; pending: boolean }): JSX.Element {
  const completeDays = () => props.data.days - props.data.gaps.total;
  const points = computed(() =>
    props.data.trend.map(({ day, net_minor }) => ({
      day,
      value: chartValue(net_minor),
      amount: formatNativeAmount(net_minor, "CNY"),
    })),
  );
  const safe = computed(() => points().every((point) => point.value !== null));
  return (
    <Section>
      <View style={{ minHeight: 60 }}>
        {() =>
          props.data.latest === null ? (
            <Caption
              text={props.data.days === 0 ? "本期间尚无留存快照。" : "本期间尚无完整观测。"}
            />
          ) : (
            <MoneyMetric
              minor={props.data.latest.net_minor}
              currency="CNY"
              scale="display"
              caption={`最新完整观测 · ${props.data.latest.day}`}
            />
          )
        }
      </View>
      <View style={{ minHeight: 20 }}>
        <Caption
          text={
            props.data.latest === null
              ? "—"
              : props.data.baseline === null
                ? "期初观测缺少汇率，不计算期间变动。"
                : props.data.change_minor === null
                  ? "完整金额保留，期间变动超出可计算范围。"
                  : `较 ${props.data.baseline.day}：${changeLabel(props.data.change_minor)}`
          }
        />
      </View>
      <Choice controlKey="snapshot-period" label="期间" value={props.requested} options={PERIODS} />
      <Caption
        text={`${props.data.from} — ${props.data.to}${props.pending ? " · 上次结果" : ""}`}
      />
      <InteractiveTrend
        label="完整留存净值"
        points={safe() && points().length >= 2 ? points() : []}
        status={
          !safe()
            ? "金额超出图表的安全精度，原始数值见下方完整记录。"
            : points().length < 2
              ? "完整留存不足，暂无法绘制趋势。"
              : null
        }
        selectionKey={props.data.period}
        sparse={true}
        connect_observed={true}
      />
      <Caption
        text={`${props.data.days} 个留存日期 · ${completeDays()} 日完整 · ${props.data.gaps.total} 日缺少汇率`}
      />
      <If when={completeDays() > props.data.trend.length}>
        <Caption text={`图表取 ${props.data.trend.length} 个完整代表日期（含首末）。`} />
      </If>
      <Caption text="每日最后一次留存构成趋势，仅连接实际完整观测。" />
    </Section>
  );
}
function GapDays(props: { page: History["gaps"]; pending: boolean }): JSX.Element {
  return (
    <If when={props.page.total > 0}>
      <Section title="缺少汇率的日期">
        <Facts
          items={props.page.items.map((gap) => ({
            title: gap.day,
            value: missingLabel(gap.missing_currencies),
          }))}
        />
        <Pager
          page={props.page}
          prefix="gaps"
          noun="日"
          label="缺少汇率日期"
          disabled={props.pending}
        />
      </Section>
    </If>
  );
}

function Snapshots(props: { page: History["page"]; pending: boolean }): JSX.Element {
  return (
    <Section title="快照记录">
      <Caption text="同日可多次留存 · 时间为 UTC（Z）" />
      {props.page.total === 0 ? (
        <Caption text="本期间暂无快照。" />
      ) : (
        <Stack gap={0}>
          {props.page.items.map((row, index) => (
            <>
              <If when={index > 0}>
                <Hairline />
              </If>
              <ActionRow
                label={row.day}
                subtitle={`留存于 ${row.captured_at}`}
                value={formatNativeAmount(row.net_minor, "CNY")}
                valueDetail={
                  row.missing_currencies.length > 0
                    ? `已知金额 · ${missingLabel(row.missing_currencies)}`
                    : undefined
                }
                valueDetailTone={row.missing_currencies.length > 0 ? "caution" : undefined}
                action={`snapshot-${index}`}
                payload={{ id: row.id }}
                disabled={props.pending}
                accessibilityLabel={`留存于 ${row.captured_at} · ${row.missing_currencies.length > 0 ? "已知金额" : "净值"} ${formatNativeAmount(row.net_minor, "CNY")}`}
              />
            </>
          ))}
        </Stack>
      )}
      <Pager
        page={props.page}
        prefix="snapshots"
        noun="次留存"
        label="快照"
        disabled={props.pending}
      />
    </Section>
  );
}

export function HistoryPage(props: {
  data: History;
  requested: Period;
  pending: boolean;
}): JSX.Element {
  return (
    <Stack testID="native-snapshot-history" gap={20}>
      <Trend data={props.data} requested={props.requested} pending={props.pending} />
      <GapDays page={props.data.gaps} pending={props.pending} />
      <Snapshots page={props.data.page} pending={props.pending} />
    </Stack>
  );
}
