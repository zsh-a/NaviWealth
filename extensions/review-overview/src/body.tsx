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
  ActionGroup,
  ContextHeader,
  Figure,
  Footnote,
  Heatmap,
  IntakeWeek,
  Label,
  Pager,
  PageStack,
  Panel,
  Resource,
  Rows,
  Segments,
  Stack,
  Trend,
} from "./ui";

type BodyTarget = NaviExtension.ReviewBodyTarget;
type WeightTrend = NaviExtension.ReviewWeightTrend;
type Mode = "trend" | "raw" | "fat";
/** Keep saved measurements useful without an optional device extension.
 * Device-specific trends, connection state and sync belong to its contribution. */
function Recovery(props: { summary: NaviExtension.ReviewBodyDetail }) {
  const now = () => props.summary.health.current.recovery;
  const prior = () => props.summary.health.previous.recovery;
  const metrics = [
    { key: "sleep_seconds", title: "平均睡眠", format: sleep },
    {
      key: "burned_kcal",
      title: "日均消耗",
      format: (value: number | null) => measured(value, "kcal"),
    },
  ] as const;
  const rows = computed(() => {
    const counts = props.summary.garmin;
    return metrics
      .filter(({ key }) => counts.current_counts[key] > 0 || counts.previous_counts[key] > 0)
      .map(({ key, title, format }) => ({
        title,
        value: format(now()[key]),
        sub: `本期 ${counts.current_counts[key]} 天 · 前期 ${format(prior()[key])}（${counts.previous_counts[key]} 天）`,
      }));
  });
  return (
    <Panel title="恢复与消耗">
      <Footnote>
        本期 {now().measured_days} 天 / 前期 {prior().measured_days} 天有恢复数据。
      </Footnote>
      {rows().length ? (
        <MetricsGrid items={rows()} />
      ) : (
        <Label muted>本期与前期均没有睡眠或消耗观测。</Label>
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
        <Footnote>
          空白为未记录；体重标记表示有实测。
          {monthly() ? "点有记录的日期打开当天记录。" : "点选日期查看摄入与目标偏差。"}
        </Footnote>
      </If>
      <If when={observed().length > 0 && !safe()}>
        <Footnote>以下保留各日实测记录；未测日期不填零。</Footnote>
        <Rows
          items={observed().map((row) => ({
            title: row.day,
            value: `${measured(row.kcal, "kcal")} / ${measured(row.weight_kg, "kg", 1)}`,
            id: `day-${row.day}`,
            onPress: () => props.onDay(row.day),
          }))}
        />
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
  const compare = () => {
    const result = query.display();
    return result ? `前期完整区间：${span(result.previous_full)}` : undefined;
  };
  return (
    <PageStack>
      <Period
        selection={selection()}
        summary={query.display()}
        compare={compare()}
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
            <PageStack>
              <Panel title="饮食与摄入">
                <Figure
                  value={intake(current())}
                  caption={`已记录日日均摄入 · 前期 ${intake(prior())} · 本期 ${current().logged_days} 天 / 前期 ${prior().logged_days} 天`}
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
                <ActionGroup
                  items={[
                    {
                      title: "查看与修改每日目标",
                      sub:
                        health().goal_kcal !== null
                          ? `当前每日目标 ${measured(health().goal_kcal, "kcal")}`
                          : "尚未设置每日热量目标",
                      id: "open-calorie-goal",
                      onPress: () => utility({ type: "calorie-goal" }),
                    },
                  ]}
                />
              </Panel>
              <Panel title="体重与身体成分">
                <Figure
                  label="所选周期体重趋势变化"
                  value={weight(current().weight_change_kg)}
                  caption={`前期 ${weight(prior().weight_change_kg)} · 本期 ${current().weight_days} 天 / 前期 ${prior().weight_days} 天有体重观测`}
                />
                {trend().latest && (
                  <Footnote>
                    最近实测 {trend().latest?.day} · {measured(trend().latest?.kg ?? null, "kg", 1)}
                  </Footnote>
                )}
                <Trend
                  label="本期实测体重"
                  unit="kg"
                  points={canChart() ? points() : []}
                  connectObserved
                  status={canChart() ? null : "本期暂无可绘制的实测体重。"}
                  selectionKey={`${summary().current.from}:${summary().current.to}`}
                />
                <ActionGroup
                  items={[
                    {
                      title: "查看体重与体脂趋势",
                      id: "open-body-trends",
                      onPress: () => openPage(props.run, "body-trends", summary().selection),
                    },
                    {
                      title: "身体资料与体脂算法",
                      id: "open-body-profile",
                      onPress: () => utility({ type: "body-profile" }),
                    },
                  ]}
                />
              </Panel>
              <Recovery summary={summary()} />
            </PageStack>
          );
        }}
      </Resource>
    </PageStack>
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
      <Footnote>不同算法分别显示，不拼接为同一趋势。</Footnote>
      {algorithms().length > 1 && (
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
          }}
        >
          <Footnote>
            算法 {index() + 1} / {algorithms().length}
          </Footnote>
          <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
            {index() > 0 && (
              <Action
                label="上一个体脂算法"
                quiet
                size="compact"
                id="fat-prev"
                onPress={() => algorithm.set(algorithms()[index() - 1].algorithm)}
              />
            )}
            {index() + 1 < algorithms().length && (
              <Action
                label="下一个体脂算法"
                quiet
                size="compact"
                id="fat-next"
                onPress={() => algorithm.set(algorithms()[index() + 1].algorithm)}
              />
            )}
          </View>
        </View>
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
    return result ? span(result.trend) : "";
  };
  const presentedMeta = () => {
    const result = query.display();
    return result ? `${periodLabel(result.selection)} · 回顾至 ${result.current.to}` : undefined;
  };
  return (
    <PageStack>
      <Stack gap={6}>
        <ContextHeader
          title="体重与体脂趋势"
          meta={presentedMeta()}
          note={`${
            query.previous()
              ? query.loading()
                ? "更新中 · 当前显示 "
                : "更新未完成 · 当前显示 "
              : ""
          }${presentedWindow() || "正在读取趋势窗口"}`}
        />
        <Segments
          label="趋势窗口"
          alignment="start"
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
      </Stack>
      <Resource {...query}>
        {(summary) => {
          const trend = () => summary().trend;
          const latest = () => trend().latest;
          const hasFat = () => trend().fat.length > 0;
          const rows = computed(() =>
            [...trend().points].reverse().filter((row) => row.kg !== null),
          );
          return (
            <PageStack>
              <Panel title="趋势概览">
                {latest() ? (
                  <Stack gap={4}>
                    <Figure
                      value={measured(latest()?.kg ?? null, "kg", 1)}
                      caption={`最近实测 · ${latest()?.day ?? ""}`}
                    />
                    {(latest()?.day ?? "") < trend().from && (
                      <Footnote>最近实测早于所选趋势窗口。</Footnote>
                    )}
                  </Stack>
                ) : (
                  <Label muted>过去 90 天没有实测体重。</Label>
                )}
                <Rows
                  items={[
                    { title: "窗口趋势变化", value: weight(trend().change_kg) },
                    { title: "体重目标", value: measured(trend().goal_kg, "kg", 1) },
                    { title: "趋势与目标差值", value: weight(trend().goal_delta_kg) },
                  ]}
                />
                <ActionGroup
                  items={[
                    ...(latest()
                      ? [
                          {
                            title: "查看最近实测",
                            sub: latest()?.day,
                            id: "open-latest-weight",
                            onPress: () =>
                              utility({ type: "weight-day", day: latest()?.day ?? "" }),
                          },
                        ]
                      : []),
                    {
                      title: "身体资料与体重目标",
                      id: "open-body-profile",
                      onPress: () => utility({ type: "body-profile" }),
                    },
                  ]}
                />
              </Panel>
              <Panel title="观察曲线">
                <Segments<Mode>
                  label="曲线"
                  alignment="start"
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
                {!hasFat() && <Footnote>所选趋势窗口没有体脂估计。</Footnote>}
              </Panel>
              <Panel title="实测日期">
                {() => {
                  const position = Math.min(
                    offset(),
                    Math.max(0, Math.floor((rows().length - 1) / 8) * 8),
                  );
                  const visible = rows().slice(position, position + 8);
                  return rows().length ? (
                    <Stack gap={8}>
                      <Rows
                        items={visible.map((row) => ({
                          title: row.day,
                          value: measured(row.kg, "kg", 1),
                          id: `weight-day-${row.day}`,
                          onPress: () => utility({ type: "weight-day", day: row.day }),
                        }))}
                      />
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
                    <Label muted>所选区间没有实测体重。</Label>
                  );
                }}
              </Panel>
            </PageStack>
          );
        }}
      </Resource>
    </PageStack>
  );
}
