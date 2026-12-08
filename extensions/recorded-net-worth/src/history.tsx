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
import { missingLabel, Pager, PERIODS, summaryValue } from "./common";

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

function Trend(props: { data: History }): JSX.Element {
  return () => {
    const { data } = props;
    const completeDays = data.days - data.gaps.total;
    const points = data.trend.map(({ day, net_minor }) => ({
      day,
      value: chartValue(net_minor),
      amount: formatNativeAmount(net_minor, "CNY"),
    }));
    const chartSafe = points.every((point) => point.value !== null);
    return (
      <Card title="每日最新留存">
        <Choice
          controlKey="snapshot-period"
          label="期间"
          value={data.period}
          options={PERIODS.map((item) => ({ ...item }))}
        />
        <Caption text={`${data.from} — ${data.to}`} />
        {data.latest === null ? (
          <Caption text={data.days === 0 ? "本期间尚无留存快照。" : "本期间尚无完整观测。"} />
        ) : (
          <Metric
            value={formatNativeAmount(data.latest.net_minor, "CNY")}
            caption={`最新完整观测 · ${data.latest.day}`}
          />
        )}
        {data.latest !== null &&
          (data.baseline === null ? (
            <Caption text="期初观测缺少汇率，不计算期间变动。" />
          ) : data.change_minor === null ? (
            <Caption text="完整金额保留，期间变动超出可计算范围。" />
          ) : (
            <Caption text={`较 ${data.baseline.day}：${changeLabel(data.change_minor)}`} />
          ))}
        {points.length >= 2 && chartSafe && (
          <InteractiveTrend
            label="完整留存净值"
            points={points}
            selectionKey={data.period}
            sparse={true}
            connect_observed={true}
          />
        )}
        {!chartSafe && <Caption text="金额超出图表的安全精度，原始数值见下方完整记录。" />}
        <Caption
          text={`${data.days} 个留存日期 · ${completeDays} 日完整 · ${data.gaps.total} 日缺少汇率`}
        />
        {completeDays > data.trend.length && (
          <Caption
            text={`图形保留 ${data.trend.length} 个完整代表日期（含首末）；下方快照完整分页。`}
          />
        )}
        <Caption text="同日只取最后一次留存构建趋势。图形仅连接实际完整观测；未留存或缺少汇率的日期不作为净值。" />
      </Card>
    );
  };
}

function GapDays(props: { page: History["gaps"] }): JSX.Element | null {
  return () => {
    const { page } = props;
    if (page.total === 0) {
      return null;
    }
    return (
      <Card title="缺少汇率的日期">
        <Caption text="以下日期的最后一次留存尚不完整，未计入净值趋势。" />
        <Facts
          items={page.items.map((gap) => ({
            title: gap.day,
            value: missingLabel(gap.missing_currencies),
          }))}
        />
        <Pager page={page} prefix="gaps" noun="日" label="缺少汇率日期" />
      </Card>
    );
  };
}

function Snapshots(props: { page: History["page"] }): JSX.Element {
  return () => {
    const { page } = props;
    return (
      <Card title="快照记录">
        <Caption text="每次留存独立保存，同日可有多次记录。留存时间以 UTC（Z）显示。" />
        {page.total === 0 ? (
          <Caption text="本期间暂无快照。" />
        ) : (
          page.items.map((row, index) => (
            <Stack>
              <ActionButton
                label={`留存于 ${row.captured_at}`}
                action={`snapshot-${index}`}
                payload={{ id: row.id }}
              />
              <Caption text={`${row.day} · ${summaryValue(row)}`} />
              {row.missing_currencies.length > 0 && (
                <Caption text={missingLabel(row.missing_currencies)} />
              )}
            </Stack>
          ))
        )}
        <Pager page={page} prefix="snapshots" noun="次留存" label="快照" />
      </Card>
    );
  };
}

export function HistoryPage(props: { data: History }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack>
        <Trend data={data} />
        <GapDays page={data.gaps} />
        <Snapshots page={data.page} />
      </Stack>
    );
  };
}
