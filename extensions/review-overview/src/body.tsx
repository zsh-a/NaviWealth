import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, palette } from "naviwealth-sdk/ui";
import { computed, fontScale, signal, View } from "nsh";
import { DailyPlot } from "./daily";
import { dated, measured, span, weight } from "./format";
import { chartable, intake, oneDecimal, sleep } from "./health-format";
import { tr } from "./i18n";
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
  Label,
  MoreLink,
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
    { key: "sleep_seconds", title: tr("平均睡眠"), format: sleep },
    {
      key: "burned_kcal",
      title: tr("日均消耗"),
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
        sub: tr("本期 %{v} 天 · 前期 %{v1}（%{v2} 天）", {
          v: counts.current_counts[key],
          v1: format(prior()[key]),
          v2: counts.previous_counts[key],
        }),
      }));
  });
  return (
    <Panel title={tr("恢复与消耗")}>
      <Footnote>
        {tr("本期 %{measured_days} 天 / 前期 %{measured_days1} 天有恢复数据。", {
          measured_days: now().measured_days,
          measured_days1: prior().measured_days,
        })}
      </Footnote>
      {rows().length ? (
        <MetricsGrid items={rows()} />
      ) : (
        <Label muted>{tr("本期与前期均没有睡眠或消耗观测。")}</Label>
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
        <Label>{tr("本期没有饮食或体重记录。")}</Label>
      </If>
      <If when={observed().length > 0 && safe()}>
        <If when={monthly()}>
          <Heatmap
            label={tr("月度摄入日历")}
            unit="kcal"
            points={points()}
            max={maximum()}
            goal={health().goal_kcal ?? undefined}
            marks={marks()}
            onDay={props.onDay}
          />
        </If>
        <If when={!monthly()}>
          <DailyPlot
            points={points().map(({ day, value }) => ({
              day,
              value,
              amount: value === null ? null : `${Math.round(value)} kcal`,
            }))}
            marks={marks()}
            goal={health().goal_kcal}
            onDay={props.onDay}
          />
        </If>
      </If>
      <If when={observed().length > 0 && !safe()}>
        <Footnote>{tr("以下保留各日实测记录；未测日期不填零。")}</Footnote>
        <Rows
          items={observed().map((row) => ({
            title: dated(row.day),
            value: `${measured(row.kcal, "kcal")} / ${measured(row.weight_kg, "kg", 1)}`,
            id: `day-${row.day}`,
            onPress: () => props.onDay(row.day),
          }))}
        />
      </If>
    </Stack>
  );
}

export function BodyPage(props: PageProps & { weightFirst: boolean }) {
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
    return result ? tr("对比日期：%{v}", { v: span(result.previous_full) }) : undefined;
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
          const observations = computed(() => points().filter((point) => point.value !== null));
          // One weigh-in is a measurement, not a change or a line.
          const single = () => observations().length === 1 && current().weight_change_kg === null;
          const canChart = () => observations().length >= 2 && chartable(points());
          const meals = (
            <Panel
              title={tr("饮食与摄入")}
              trailing={
                <MoreLink
                  id="open-calorie-goal"
                  label={tr("查看与修改每日目标")}
                  text={
                    health().goal_kcal !== null
                      ? tr("目标 %{v}", { v: measured(health().goal_kcal, "kcal") })
                      : tr("设置目标")
                  }
                  onPress={() => utility({ type: "calorie-goal" })}
                />
              }
            >
              <Figure
                value={intake(current())}
                caption={tr(
                  "日均摄入 · 已记录 %{logged_days} 天 · 前期 %{v}（%{logged_days1} 天）",
                  {
                    v: intake(prior()),
                    logged_days: current().logged_days,
                    logged_days1: prior().logged_days,
                  },
                )}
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
                      title: tr("蛋白质"),
                      value: measured(current().average?.protein_g ?? null, tr("g/日"), 1),
                    },
                    {
                      title: tr("碳水化合物"),
                      value: measured(current().average?.carbs_g ?? null, tr("g/日"), 1),
                    },
                    {
                      title: tr("脂肪"),
                      value: measured(current().average?.fat_g ?? null, tr("g/日"), 1),
                    },
                  ]}
                />
              )}
            </Panel>
          );
          const weightPanel = (
            <Panel
              title={tr("体重与身体成分")}
              trailing={
                <MoreLink
                  id="open-body-trends"
                  label={tr("查看体重与体脂趋势")}
                  text={tr("趋势")}
                  onPress={() => openPage(props.run, "body-trends", summary().selection)}
                />
              }
            >
              <Figure
                label={single() ? tr("本期实测体重") : tr("所选周期体重趋势变化")}
                value={
                  single()
                    ? measured(observations()[0]?.value ?? null, "kg", 1)
                    : weight(current().weight_change_kg)
                }
                caption={
                  single()
                    ? dated(observations()[0]?.day)
                    : tr("前期 %{v} · 本期 %{weight_days} 天 / 前期 %{weight_days1} 天有体重观测", {
                        v: weight(prior().weight_change_kg),
                        weight_days: current().weight_days,
                        weight_days1: prior().weight_days,
                      })
                }
              />
              {!single() && trend().latest && (
                <Footnote>
                  {tr("最近实测 %{day} · %{v}", {
                    day: dated(trend().latest?.day),
                    v: measured(trend().latest?.kg ?? null, "kg", 1),
                  })}
                </Footnote>
              )}
              {canChart() && (
                <Trend
                  label={tr("本期实测体重")}
                  unit="kg"
                  points={points()}
                  connectObserved
                  selectionKey={`${summary().current.from}:${summary().current.to}`}
                />
              )}
              {observations().length === 0 && !trend().latest && (
                <Footnote>{tr("本期暂无可绘制的实测体重。")}</Footnote>
              )}
              <ActionGroup
                items={[
                  {
                    title: tr("身体资料与体脂算法"),
                    id: "open-body-profile",
                    onPress: () => utility({ type: "body-profile" }),
                  },
                ]}
              />
            </Panel>
          );
          return (
            <PageStack>
              {props.weightFirst ? weightPanel : meals}
              {props.weightFirst ? meals : weightPanel}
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
    return goal === null || goal > 1e12 ? undefined : { value: goal, label: tr("体重目标") };
  });
  const safe = () => chartable(points());
  return (
    <Stack>
      {props.mode === "trend" && !useRolling() && (
        <Label small muted>
          {tr("趋势观测不足，显示原始实测值。")}
        </Label>
      )}
      <Trend
        label={useRolling() ? tr("七日滚动体重趋势") : tr("实测体重")}
        unit="kg"
        points={safe() ? points() : []}
        reference={safe() ? reference() : undefined}
        connectObserved={!useRolling()}
        status={safe() ? null : tr("所选趋势区间没有可绘制的体重观测。")}
        selectionKey={`${props.trend.from}:${props.trend.to}:${props.mode}`}
      />
      <Label small muted>
        {useRolling()
          ? tr("趋势由原生七日测量计算；缺测趋势保持断开。")
          : tr("仅连接实际实测点，未测日期不填值。")}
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
          caption={tr("最近体脂估计 · %{day}", {
            day: dated(latest()?.day),
          })}
        />
      </If>
      <Trend
        label={tr("同算法体脂趋势")}
        unit="%"
        points={safe() ? points() : []}
        connectObserved
        status={
          safe()
            ? null
            : group()
              ? tr("该算法只有一次可用估计；不绘制变化曲线。")
              : tr("所选区间没有体脂测量。")
        }
        selectionKey={`${props.trend.from}:${props.trend.to}:${group()?.algorithm}`}
      />
      <Footnote>{tr("不同算法分别显示，不拼接为同一趋势。")}</Footnote>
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
            {tr("算法 %{v} / %{length}", { v: index() + 1, length: algorithms().length })}
          </Footnote>
          <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
            {index() > 0 && (
              <Action
                label={tr("上一个体脂算法")}
                quiet
                size="compact"
                id="fat-prev"
                onPress={() => algorithm.set(algorithms()[index() - 1].algorithm)}
              />
            )}
            {index() + 1 < algorithms().length && (
              <Action
                label={tr("下一个体脂算法")}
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
    return result
      ? tr("%{v} · 回顾至 %{to}", {
          v: periodLabel(result.selection),
          to: dated(result.current.to),
        })
      : undefined;
  };
  return (
    <PageStack>
      <Stack gap={6}>
        <ContextHeader
          title={tr("体重与体脂趋势")}
          meta={presentedMeta()}
          note={`${
            query.previous()
              ? query.loading()
                ? tr("更新中 · 当前显示 ")
                : tr("更新未完成 · 当前显示 ")
              : ""
          }${presentedWindow() || tr("正在读取趋势窗口")}`}
        />
        <Segments
          label={tr("趋势窗口")}
          alignment="start"
          selected={`days-${days()}` as "days-30" | "days-90"}
          options={[
            { value: "days-30", label: tr("近 30 天") },
            { value: "days-90", label: tr("近 90 天") },
          ]}
          onChange={(value) => days.set(value === "days-90" ? 90 : 30)}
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
              <Panel title={tr("趋势概览")}>
                {latest() ? (
                  <Stack gap={4}>
                    <Figure
                      value={measured(latest()?.kg ?? null, "kg", 1)}
                      caption={tr("最近实测 · %{v}", {
                        v: dated(latest()?.day),
                      })}
                    />
                    {(latest()?.day ?? "") < trend().from && (
                      <Footnote>{tr("最近实测早于所选趋势窗口。")}</Footnote>
                    )}
                  </Stack>
                ) : (
                  <Label muted>{tr("过去 90 天没有实测体重。")}</Label>
                )}
                <Rows
                  items={[
                    { title: tr("窗口趋势变化"), value: weight(trend().change_kg) },
                    { title: tr("体重目标"), value: measured(trend().goal_kg, "kg", 1) },
                    { title: tr("趋势与目标差值"), value: weight(trend().goal_delta_kg) },
                  ]}
                />
                <ActionGroup
                  items={[
                    ...(latest()
                      ? [
                          {
                            title: tr("查看最近实测"),
                            sub: dated(latest()?.day),
                            id: "open-latest-weight",
                            onPress: () =>
                              utility({ type: "weight-day", day: latest()?.day ?? "" }),
                          },
                        ]
                      : []),
                    {
                      title: tr("身体资料与体重目标"),
                      id: "open-body-profile",
                      onPress: () => utility({ type: "body-profile" }),
                    },
                  ]}
                />
              </Panel>
              <Panel title={tr("观察曲线")}>
                <Segments<Mode>
                  label={tr("曲线")}
                  alignment="start"
                  selected={hasFat() || mode() !== "fat" ? mode() : "trend"}
                  options={[
                    { value: "trend", label: tr("体重趋势") },
                    { value: "raw", label: tr("原始体重") },
                    ...(hasFat() ? [{ value: "fat" as const, label: tr("体脂估计") }] : []),
                  ]}
                  onChange={mode.set}
                />
                <If when={mode() === "fat" && hasFat()}>
                  <FatChart trend={trend()} />
                </If>
                <If when={mode() !== "fat" || !hasFat()}>
                  <WeightChart trend={trend()} mode={mode() === "raw" ? "raw" : "trend"} />
                </If>
                {!hasFat() && <Footnote>{tr("所选趋势窗口没有体脂估计。")}</Footnote>}
              </Panel>
              <Panel title={tr("实测日期")}>
                {rows().length ? (
                  <Stack gap={8}>
                    <Footnote>{tr("共 %{length} 次实测", { length: rows().length })}</Footnote>
                    <ContinuousList
                      items={rows()}
                      keyExtractor={(row) => row.day}
                      testID="weight-list"
                    >
                      {(row, index) => (
                        <Rows
                          items={[
                            {
                              title: dated(row().day),
                              value: measured(row().kg, "kg", 1),
                              id: `weight-day-${row().day}`,
                              onPress: () => utility({ type: "weight-day", day: row().day }),
                            },
                          ]}
                          topHairline={index() > 0}
                        />
                      )}
                    </ContinuousList>
                  </Stack>
                ) : (
                  <Label muted>{tr("所选区间没有实测体重。")}</Label>
                )}
              </Panel>
            </PageStack>
          );
        }}
      </Resource>
    </PageStack>
  );
}
