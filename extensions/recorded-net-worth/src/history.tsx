import { formatNativeAmount, minorParts } from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  Caption,
  Card,
  Choice,
  Facts,
  InteractiveTrend,
  Metric,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { computed, View } from "nsh";
import { missingLabel, Pager, PERIODS, type Period, summaryValue } from "./common";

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
    <Card title="每日最新留存">
      <Choice controlKey="snapshot-period" label="期间" value={props.requested} options={PERIODS} />
      <Caption
        text={`${props.data.from} — ${props.data.to}${props.pending ? " · 上次结果" : ""}`}
      />
      <View style={{ minHeight: 60 }}>
        {() =>
          props.data.latest === null ? (
            <Caption
              text={props.data.days === 0 ? "本期间尚无留存快照。" : "本期间尚无完整观测。"}
            />
          ) : (
            <Metric
              value={formatNativeAmount(props.data.latest.net_minor, "CNY")}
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
        <Caption
          text={`图形保留 ${props.data.trend.length} 个完整代表日期（含首末）；下方快照完整分页。`}
        />
      </If>
      <Caption text="同日只取最后一次留存构建趋势。图形仅连接实际完整观测；未留存或缺少汇率的日期不作为净值。" />
    </Card>
  );
}
function GapDays(props: { page: History["gaps"]; pending: boolean }): JSX.Element {
  return (
    <If when={props.page.total > 0}>
      <Card title="缺少汇率的日期">
        <Caption text="以下日期的最后一次留存尚不完整，未计入净值趋势。" />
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
      </Card>
    </If>
  );
}

function Snapshots(props: { page: History["page"]; pending: boolean }): JSX.Element {
  return (
    <Card title="快照记录">
      <Caption text="每次留存独立保存，同日可有多次记录。留存时间以 UTC（Z）显示。" />
      {props.page.total === 0 ? (
        <Caption text="本期间暂无快照。" />
      ) : (
        props.page.items.map((row, index) => (
          <Stack>
            <ActionButton
              label={`留存于 ${row.captured_at}`}
              action={`snapshot-${index}`}
              payload={{ id: row.id }}
              disabled={props.pending}
            />
            <Caption text={`${row.day} · ${summaryValue(row)}`} />
            {row.missing_currencies.length > 0 && (
              <Caption text={missingLabel(row.missing_currencies)} />
            )}
          </Stack>
        ))
      )}
      <Pager
        page={props.page}
        prefix="snapshots"
        noun="次留存"
        label="快照"
        disabled={props.pending}
      />
    </Card>
  );
}

export function HistoryPage(props: {
  data: History;
  requested: Period;
  pending: boolean;
}): JSX.Element {
  return (
    <Stack testID="native-snapshot-history">
      <Trend data={props.data} requested={props.requested} pending={props.pending} />
      <GapDays page={props.data.gaps} pending={props.pending} />
      <Snapshots page={props.data.page} pending={props.pending} />
    </Stack>
  );
}
