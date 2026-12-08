import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, palette } from "naviwealth-sdk/ui";
import { batch, computed, fontScale, signal, View } from "nsh";
import { measured, span, weight } from "./format";
import { chartable, intake, oneDecimal, sleep } from "./health-format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { periodLabel } from "./selection";
import {
  Action,
  Figure,
  Heatmap,
  IntakeWeek,
  Label,
  Pager,
  Panel,
  Resource,
  Row,
  Rows,
  Segments,
  Stack,
  Trend,
} from "./ui";

type BodyTarget = NaviExtension.ReviewBodyTarget;
type WeightTrend = NaviExtension.ReviewWeightTrend;
type Mode = "trend" | "raw" | "fat";
type Metric = keyof NaviExtension.ReviewGarminCounts;
const METRICS: { key: Metric; title: string; unit: string; decimals?: number }[] = [
  { key: "sleep_seconds", title: "平均睡眠", unit: "" },
  { key: "sleep_score", title: "睡眠评分", unit: "分" },
  { key: "resting_hr", title: "静息心率", unit: "bpm" },
  { key: "hrv_ms", title: "HRV", unit: "ms", decimals: 1 },
  { key: "body_battery_high", title: "身体电量峰值", unit: "分" },
  { key: "steps", title: "日均步数", unit: "步" },
  { key: "stress_avg", title: "平均压力", unit: "分" },
  { key: "burned_kcal", title: "日均消耗", unit: "kcal" },
];
const FAILURES: Record<
  Extract<NaviExtension.ReviewGarminState, { status: "failed" }>["reason"],
  string
> = {
  "key-rejected": "Garmin 凭据被拒绝，请检查连接设置。",
  "rate-limited": "Garmin 请求受限，请稍后重试。",
  network: "Garmin 网络请求失败，可重试。",
  unreadable: "Garmin 返回数据无法读取，可重试。",
};
function Recovery(props: {
  summary: NaviExtension.ReviewBodyDetail;
  utility: (target: BodyTarget) => void;
}) {
  const health = () => props.summary.health;
  const garmin = () => props.summary.garmin;
  const now = () => health().current.recovery,
    prior = () => health().previous.recovery,
    state = () => garmin().state;
  const rows = computed(() =>
    METRICS.filter(
      ({ key }) => garmin().current_counts[key] > 0 || garmin().previous_counts[key] > 0,
    ).map(({ key, title, unit, decimals }) => {
      const fmt = (value: number | null) =>
        key === "sleep_seconds" ? sleep(value) : measured(value, unit, decimals);
      return {
        title,
        value: fmt(now()[key]),
        sub: `本期 ${garmin().current_counts[key]} 天 · 前期 ${fmt(prior()[key])}（${garmin().previous_counts[key]} 天）`,
      };
    }),
  );
  return (
    <Panel title="恢复与消耗">
      <Row
        title={`Garmin ${health().garmin_connected ? "已连接" : "未连接"}`}
        id="open-garmin-settings"
        onPress={() => props.utility({ type: "garmin-settings" })}
      />
      <Label small muted>
        本期{health().garmin_covered ? "已覆盖" : "覆盖不足"} · 前期
        {garmin().previous_covered ? "已覆盖" : "覆盖不足"}
      </Label>
      {state().status === "syncing" && (
        <Label>
          {(() => {
            const current = state();
            return current.status === "syncing" && current.progress
              ? `同步中 ${current.progress.completed}/${current.progress.total}`
              : "Garmin 同步中…";
          })()}
        </Label>
      )}
      {state().status === "failed" && (
        <Label>
          {(() => {
            const current = state();
            return current.status === "failed" ? FAILURES[current.reason] : "";
          })()}
        </Label>
      )}
      {!garmin().sync_supported && <Label>所选本期与前期超出可同步日期范围。</Label>}
      {health().garmin_connected && garmin().sync_supported && state().status !== "syncing" && (
        <Action
          label={state().status === "failed" ? "重试同步本期及前期" : "同步本期及前期"}
          id="sync-garmin"
          onPress={() => props.utility({ type: "sync-garmin" })}
        />
      )}

      <Label>
        本期 {now().measured_days} 天 / 前期 {prior().measured_days} 天有恢复数据。
      </Label>
      {rows().length ? (
        <MetricsGrid items={rows()} />
      ) : (
        <Label>本期与前期均没有可用恢复观测。</Label>
      )}
    </Panel>
  );
}
/** One compact grid for related instrument readings; at large text each
 * value gets its own full-width row rather than truncating units. */
function MetricsGrid(props: {
  items: { title: string; value: string; sub?: string }[];
  three?: boolean;
}) {
  const p = palette();
  const columns = () => (fontScale() > 1.25 ? 1 : props.three ? 3 : 2);
  return (
    <View style={{ gap: 6 }}>
      {() =>
        Array.from({ length: Math.ceil(props.items.length / columns()) }, (_, row) => (
          <View
            style={{
              flexDirection: "row",
              gap: 12,
              paddingVertical: 8,
              borderTopWidth: row ? 0.5 : 0,
              borderColor: p().line,
            }}
          >
            {props.items.slice(row * columns(), (row + 1) * columns()).map((item) => (
              <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
                <DesignText variant="caption" tone="muted">
                  {item.title}
                </DesignText>
                <DesignText variant="headline">{item.value}</DesignText>
                {item.sub && (
                  <DesignText variant="caption" tone="muted">
                    {item.sub}
                  </DesignText>
                )}
              </View>
            ))}
          </View>
        ))
      }
    </View>
  );
}
function Intake(props: { summary: NaviExtension.ReviewBodyDetail; onDay: (day: string) => void }) {
  const health = () => props.summary.health;
  const monthly = () => props.summary.selection.period === "month";
  const observed = computed(() =>
    health().daily.filter((row) => row.kcal !== null || row.weight_kg !== null),
  );
  const points = computed(() => health().daily.map((row) => ({ day: row.day, value: row.kcal })));
  const marks = computed(() =>
    health()
      .daily.filter((row) => row.weight_kg !== null)
      .map((row) => row.day),
  );
  const maximum = computed(() =>
    Math.max(1, health().goal_kcal ?? 0, ...points().map((point) => point.value ?? 0)),
  );
  const safe = () => maximum() <= 1e12;
  return (
    <Stack gap={6}>
      <If when={observed().length === 0}>
        <Label>本期没有饮食或体重记录。</Label>
      </If>
      <If when={observed().length > 0 && safe()}>
        <If when={monthly()}>
          <Heatmap
            label="月度摄入日历"
            unit="kcal"
            points={points()}
            max={maximum()}
            goal={health().goal_kcal ?? undefined}
            marks={marks()}
            onDay={props.onDay}
          />
        </If>
        <If when={!monthly()}>
          <IntakeWeek
            points={points()}
            marks={marks()}
            goal={health().goal_kcal}
            average={health().current.average?.kcal ?? null}
            onDay={props.onDay}
          />
        </If>
        <Label small muted>
          空白为未记录；体重标记表示有实测。
          {monthly() ? "点有记录的日期打开当天记录。" : "点选日期查看摄入与目标偏差。"}
        </Label>
      </If>
      <If when={observed().length > 0 && !safe()}>
        <Label>以下保留各日实测记录；未测日期不填零。</Label>
        {observed().map((row) => (
          <Row
            title={row.day}
            value={`${measured(row.kcal, "kcal")} / ${measured(row.weight_kg, "kg", 1)}`}
            id={`day-${row.day}`}
            onPress={() => props.onDay(row.day)}
          />
        ))}
      </If>
    </Stack>
  );
}

export function BodyPage(props: PageProps) {
  const selection = signal(props.selection);
  const query = useQuery<NaviExtension.ReviewBodyDetail>(
    ID,
    () => props.scope,
    () => ({ type: "review-body-detail", selection: selection(), days: 30 }),
    () => props.active !== false,
    () => "review-body",
  );
  const utility = (target: BodyTarget) => {
    const result = query.display();
    if (result) {
      props.run({ type: "open-review-body", selection: result.selection, target });
    }
  };
  return (
    <Stack>
      <Period
        selection={selection()}
        summary={query.display()}
        pending={query.previous()}
        updating={query.loading()}
        onChange={selection.set}
      />
      <Resource {...query}>
        {(summary) => {
          const health = () => summary().health;
          const trend = () => summary().trend;
          const current = () => health().current;
          const prior = () => health().previous;
          const points = computed(() =>
            trend()
              .points.filter(
                (row) => row.day >= summary().current.from && row.day <= summary().current.to,
              )
              .map((row) => ({ day: row.day, value: oneDecimal(row.kg) })),
          );
          const canChart = () =>
            points().filter((point) => point.value !== null).length >= 2 && chartable(points());
          return (
            <Stack>
              <Label small muted>
                前期完整区间：{span(summary().previous_full)}
              </Label>
              <Panel title="饮食与摄入">
                <Figure value={intake(current())} caption="已记录日日均摄入" />
                <Label>
                  前期 {intake(prior())} · 本期 {current().logged_days} 天 / 前期{" "}
                  {prior().logged_days} 天有饮食记录
                </Label>
                <Row
                  title="查看与修改每日目标"
                  subtitle={
                    health().goal_kcal !== null
                      ? `当前每日目标 ${measured(health().goal_kcal, "kcal")}`
                      : "尚未设置每日热量目标。"
                  }
                  id="open-calorie-goal"
                  onPress={() => utility({ type: "calorie-goal" })}
                />
                <Intake
                  summary={summary()}
                  onDay={(day) =>
                    props.run({ type: "open-review-day", selection: summary().selection, day })
                  }
                />
                {current().average && (
                  <MetricsGrid
                    three
                    items={[
                      {
                        title: "蛋白质",
                        value: measured(current().average?.protein_g ?? null, "g/日", 1),
                      },
                      {
                        title: "碳水化合物",
                        value: measured(current().average?.carbs_g ?? null, "g/日", 1),
                      },
                      {
                        title: "脂肪",
                        value: measured(current().average?.fat_g ?? null, "g/日", 1),
                      },
                    ]}
                  />
                )}
              </Panel>
              <Panel title="体重与身体成分">
                <Figure value={weight(current().weight_change_kg)} caption="所选周期体重趋势变化" />
                <Label>
                  前期 {weight(prior().weight_change_kg)} · 本期 {current().weight_days} 天 / 前期{" "}
                  {prior().weight_days} 天有体重观测
                </Label>
                {trend().latest && (
                  <Label>
                    最近实测 {trend().latest?.day} · {measured(trend().latest?.kg ?? null, "kg", 1)}
                  </Label>
                )}
                <Trend
                  label="本期实测体重"
                  unit="kg"
                  points={canChart() ? points() : []}
                  connectObserved
                  status={canChart() ? null : "本期暂无可绘制的实测体重。"}
                  selectionKey={`${summary().current.from}:${summary().current.to}`}
                />
                <Row
                  title="查看体重与体脂趋势"
                  id="open-body-trends"
                  onPress={() => openPage(props.run, "body-trends", summary().selection)}
                />
                <Row
                  title="身体资料与体脂算法"
                  id="open-body-profile"
                  onPress={() => utility({ type: "body-profile" })}
                />
              </Panel>
              <Recovery summary={summary()} utility={utility} />
            </Stack>
          );
        }}
      </Resource>
    </Stack>
  );
}

function WeightChart(props: { trend: WeightTrend; mode: "trend" | "raw" }) {
  const useRolling = () =>
    props.mode === "trend" && props.trend.points.some((row) => row.trend_kg !== null);
  const points = computed(() =>
    props.trend.points.map((row) => ({
      day: row.day,
      value: oneDecimal(useRolling() ? row.trend_kg : row.kg),
    })),
  );
  const reference = computed(() => {
    const goal = oneDecimal(props.trend.goal_kg);
    return goal === null || goal > 1e12 ? undefined : { value: goal, label: "体重目标" };
  });
  const safe = () => chartable(points());
  return (
    <Stack>
      {props.mode === "trend" && !useRolling() && (
        <Label small muted>
          趋势观测不足，显示原始实测值。
        </Label>
      )}
      <Trend
        label={useRolling() ? "七日滚动体重趋势" : "实测体重"}
        unit="kg"
        points={safe() ? points() : []}
        reference={safe() ? reference() : undefined}
        connectObserved={!useRolling()}
        status={safe() ? null : "所选趋势区间没有可绘制的体重观测。"}
        selectionKey={`${props.trend.from}:${props.trend.to}:${props.mode}`}
      />
      <Label small muted>
        {useRolling()
          ? "趋势由原生七日测量计算；缺测趋势保持断开。"
          : "仅连接实际实测点，未测日期不填值。"}
      </Label>
    </Stack>
  );
}
function FatChart(props: { trend: WeightTrend }) {
  const algorithm = signal<number | null>(null);
  const algorithms = computed(() => {
    const all = new Map<number, { algorithm: number; label: string; rows: WeightTrend["fat"] }>();
    for (const item of props.trend.fat) {
      const prior = all.get(item.algorithm);
      if (prior) {
        prior.rows.push(item);
      } else {
        all.set(item.algorithm, { algorithm: item.algorithm, label: item.label, rows: [item] });
      }
    }
    return [...all.values()].sort((a, b) => a.algorithm - b.algorithm);
  });
  const index = () =>
    Math.max(
      0,
      algorithms().findIndex((item) => item.algorithm === algorithm()),
    );
  const group = () => algorithms()[index()];
  const latest = () => group()?.rows.at(-1);
  const points = computed(() => {
    const byDay = new Map(group()?.rows.map((row) => [row.day, row.percent]));
    return props.trend.points.map((row) => ({
      day: row.day,
      value: oneDecimal(byDay.get(row.day) ?? null),
    }));
  });
  const safe = () => (group()?.rows.length ?? 0) > 1 && chartable(points());
  return (
    <Stack>
      <If when={!!group()}>
        <Label>{group()?.label}</Label>
        <Figure
          value={`${latest()?.percent.toFixed(1)} %`}
          caption={`最近体脂估计 · ${latest()?.day}`}
        />
      </If>
      <Trend
        label="同算法体脂趋势"
        unit="%"
        points={safe() ? points() : []}
        connectObserved
        status={
          safe()
            ? null
            : group()
              ? "该算法只有一次可用估计；不绘制变化曲线。"
              : "所选区间没有体脂测量。"
        }
        selectionKey={`${props.trend.from}:${props.trend.to}:${group()?.algorithm}`}
      />
      <Label small muted>
        不同算法分别显示，不拼接为同一趋势。
      </Label>
      {index() > 0 && (
        <Action
          label="上一个体脂算法"
          id="fat-prev"
          onPress={() => algorithm.set(algorithms()[index() - 1].algorithm)}
        />
      )}
      {index() + 1 < algorithms().length && (
        <Action
          label="下一个体脂算法"
          id="fat-next"
          onPress={() => algorithm.set(algorithms()[index() + 1].algorithm)}
        />
      )}
      {algorithms().length > 1 && (
        <Label small muted>
          算法 {index() + 1} / {algorithms().length}
        </Label>
      )}
    </Stack>
  );
}
export function TrendsPage(props: PageProps) {
  const days = signal<30 | 90>(30);
  const mode = signal<Mode>("trend");
  const offset = signal(0);
  const query = useQuery<NaviExtension.ReviewBodyDetail>(
    ID,
    () => props.scope,
    () => ({ type: "review-body-detail", selection: props.selection, days: days() }),
    () => props.active !== false,
    () => "body-trend-window",
  );
  const utility = (target: BodyTarget) =>
    props.run({ type: "open-review-body", selection: props.selection, target });
  const presentedWindow = () => {
    const result = query.display();
    return result ? `${result.trend.from.slice(5)} — ${result.trend.to.slice(5)}` : "";
  };
  return (
    <Stack>
      <Panel title="趋势窗口">
        <Segments
          label="趋势窗口"
          selected={`days-${days()}` as "days-30" | "days-90"}
          options={[
            { value: "days-30", label: "近 30 天" },
            { value: "days-90", label: "近 90 天" },
          ]}
          onChange={(value) => {
            batch(() => {
              offset.set(0);
              days.set(value === "days-90" ? 90 : 30);
            });
          }}
        />
        <View style={{ minHeight: 32 * fontScale(), justifyContent: "center" }}>
          <Label muted small>
            {query.previous()
              ? query.loading()
                ? "更新中 · 当前显示 "
                : "更新未完成 · 当前显示 "
              : ""}
            {presentedWindow() || "正在读取趋势窗口"}
          </Label>
        </View>
      </Panel>
      <Resource {...query}>
        {(summary) => {
          const trend = () => summary().trend;
          const latest = () => trend().latest;
          const hasFat = () => trend().fat.length > 0;
          const rows = computed(() =>
            [...trend().points].reverse().filter((row) => row.kg !== null),
          );
          return (
            <Stack>
              <Panel title="体重与体脂趋势">
                <Label>
                  {periodLabel(summary().selection)} · 回顾至 {summary().current.to}
                </Label>
                <Label small muted>
                  {span(trend())}
                </Label>
                {latest() ? (
                  <Stack>
                    <Figure
                      value={measured(latest()?.kg ?? null, "kg", 1)}
                      caption={`最近实测 · ${latest()?.day ?? ""}`}
                    />
                    {(latest()?.day ?? "") < trend().from && (
                      <Label small muted>
                        最近实测早于所选趋势窗口。
                      </Label>
                    )}
                    <Action
                      label="查看最近实测"
                      id="open-latest-weight"
                      onPress={() => utility({ type: "weight-day", day: latest()?.day ?? "" })}
                    />
                  </Stack>
                ) : (
                  <Label>过去 90 天没有实测体重。</Label>
                )}
                <Rows
                  items={[
                    { title: "窗口趋势变化", value: weight(trend().change_kg) },
                    { title: "体重目标", value: measured(trend().goal_kg, "kg", 1) },
                    { title: "趋势与目标差值", value: weight(trend().goal_delta_kg) },
                  ]}
                />
                <Action
                  label="身体资料与体重目标"
                  id="open-body-profile"
                  onPress={() => utility({ type: "body-profile" })}
                />
              </Panel>
              <Panel title="观察曲线">
                <Segments<Mode>
                  label="曲线"
                  selected={hasFat() || mode() !== "fat" ? mode() : "trend"}
                  options={[
                    { value: "trend", label: "体重趋势" },
                    { value: "raw", label: "原始体重" },
                    ...(hasFat() ? [{ value: "fat" as const, label: "体脂估计" }] : []),
                  ]}
                  onChange={mode.set}
                />
                <If when={mode() === "fat" && hasFat()}>
                  <FatChart trend={trend()} />
                </If>
                <If when={mode() !== "fat" || !hasFat()}>
                  <WeightChart trend={trend()} mode={mode() === "raw" ? "raw" : "trend"} />
                </If>
                {!hasFat() && (
                  <Label small muted>
                    所选趋势窗口没有体脂估计。
                  </Label>
                )}
              </Panel>
              <Panel title="实测日期">
                {() => {
                  const position = Math.min(
                    offset(),
                    Math.max(0, Math.floor((rows().length - 1) / 8) * 8),
                  );
                  const visible = rows().slice(position, position + 8);
                  return rows().length ? (
                    <Stack>
                      {visible.map((row) => (
                        <Action
                          label={`${row.day} · ${measured(row.kg, "kg", 1)}`}
                          id={`weight-day-${row.day}`}
                          onPress={() => utility({ type: "weight-day", day: row.day })}
                        />
                      ))}
                      <Pager
                        offset={position}
                        count={visible.length}
                        limit={8}
                        total={rows().length}
                        noun="次实测"
                        id="weight"
                        onChange={offset.set}
                      />
                    </Stack>
                  ) : (
                    <Label>所选区间没有实测体重。</Label>
                  );
                }}
              </Panel>
            </Stack>
          );
        }}
      </Resource>
    </Stack>
  );
}
