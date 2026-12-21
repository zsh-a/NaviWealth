import { type Inspection, InteractiveTrend } from "naviwealth-sdk/assets/trend";
import { useQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignText,
  FocusBand,
  Metric,
  QueryContent,
  seriesSelection,
  Tabs,
  useSwitchHint,
} from "naviwealth-sdk/ui";
import { computed, fontScale, signal, View, windowSize } from "nsh";
import { DailyPlot, DayLink } from "./daily";
import { dated, measured, span, weight } from "./format";
import { chartable, comparableIntake, coverage, intake, oneDecimal, sleep } from "./health-format";
import { tr } from "./i18n";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";

import {
  ActionGroup,
  Footnote,
  Heatmap,
  Label,
  MoreLink,
  PageStack,
  Panel,
  Rows,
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
    <If when={now().measured_days + prior().measured_days + rows().length > 0}>
      <Panel title={tr("恢复与消耗")}>
        <Footnote>
          {tr("本期 %{measured_days} 天 / 前期 %{measured_days1} 天有恢复数据。", {
            measured_days: now().measured_days,
            measured_days1: prior().measured_days,
          })}
        </Footnote>
        {rows().length > 0 && <MetricsGrid items={rows()} />}
      </Panel>
    </If>
  );
}
/** Narrow reports pair each label with its value on a single baseline. */
function MetricsGrid(props: { items: { title: string; value: string; sub?: string }[] }) {
  const wide = () => windowSize().width / fontScale() >= 350;
  return (
    <View style={{ flexDirection: wide() ? "row" : "column", gap: 10 }}>
      {props.items.map((item) => (
        <View style={{ flex: wide() ? 1 : undefined, minWidth: 0, gap: 3 }}>
          <View
            style={{
              flexDirection: wide() ? "column" : "row",
              flexWrap: "wrap",
              alignItems: "baseline",
              justifyContent: "space-between",
              gap: 3,
            }}
          >
            <DesignText variant="caption" tone="muted">
              {item.title}
            </DesignText>
            <DesignText variant="headline" numeric>
              {item.value}
            </DesignText>
          </View>
          {item.sub && <Footnote>{item.sub}</Footnote>}
        </View>
      ))}
    </View>
  );
}
function Intake(props: {
  summary: NaviExtension.ReviewBodyDetail;
  day?: string;
  onInspect: (day: string) => void;
  onDay: (day: string) => void;
}) {
  const health = () => props.summary.health;
  const monthly = () => props.summary.selection.period === "month";
  const observed = computed(() =>
    health().daily.filter((row) => row.kcal !== null || row.weight_kg !== null),
  );
  const points = computed(() =>
    health().daily.map(({ day, kcal: value, three_meals }) => ({
      day,
      value,
      amount:
        value === null
          ? null
          : `${Math.round(value).toLocaleString("en-US")} kcal${three_meals ? ` · ${tr("三餐均有记录")}` : ""}`,
    })),
  );
  const selected = () => points().find((point) => point.day === props.day);
  const marks = computed(() =>
    health()
      .daily.filter((row) => row.weight_kg !== null)
      .map((row) => row.day),
  );
  const goal = () =>
    health().current.three_meal_days === health().daily.length ? health().goal_kcal : null;
  const maximum = computed(() =>
    Math.max(1, goal() ?? 0, ...points().map((point) => point.value ?? 0)),
  );
  const safe = () => maximum() <= 1e12;
  return (
    <Stack gap={6}>
      <If when={observed().length === 0}>
        <Label>{tr("本期没有饮食或体重记录。")}</Label>
      </If>
      <If when={observed().length > 0 && safe()}>
        <If when={monthly() && points().length > 1}>
          {selected() && (
            <DayLink
              id="open-intake-day"
              point={selected()}
              marked={marks().includes(props.day ?? "")}
              onDay={props.onDay}
            />
          )}
          <Heatmap
            selected={props.day}
            label={tr("月度摄入日历")}
            unit="kcal"
            points={points()}
            max={maximum()}
            goal={goal() ?? undefined}
            marks={marks()}
            onDay={props.onDay}
          />
        </If>
        <If when={!monthly() || points().length === 1}>
          <DailyPlot
            points={points()}
            day={props.day}
            intake
            onInspect={props.onInspect}
            marks={marks()}
            goal={goal()}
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

export function BodyPage(props: PageProps & { weightFirst: boolean; day?: string }) {
  const selection = signal(props.selection);
  const query = useQuery<NaviExtension.ReviewBodyDetail>(
    ID,
    () => props.scope,
    () => ({ type: "review-body-detail", selection: selection(), days: 30 }),
    () => props.active !== false,
    () => "review-body",
  );
  const period = computed(() => JSON.stringify(query.display()?.selection));
  const day = seriesSelection<string | undefined>(period, undefined, props.day);
  const inspection = seriesSelection<Inspection | null>(
    period,
    null,
    props.day && props.weightFirst ? { day: props.day } : null,
  );
  const utility = (target: BodyTarget) => {
    const result = query.display();
    if (result) {
      props.run({ type: "open-review-body", selection: result.selection, target });
    }
  };
  const compare = () => {
    const result = query.display();
    return result ? tr("前期完整区间：%{v}", { v: span(result.previous_full) }) : undefined;
  };
  return (
    <PageStack>
      <Period selection={selection()} query={query} compare={compare()} onChange={selection.set} />
      <QueryContent
        query={query}
        render={(summary) => {
          const health = () => summary().health;
          const trend = () => summary().trend;
          const current = () => health().current;
          const prior = () => health().previous;
          const nutrients = () => current().three_meal_average ?? current().logged_average;
          const openDay = (day: string) =>
            props.run({ type: "open-review-day", selection: summary().selection, day });
          // The selected month can have 31 days; the separate rolling window only has 30.
          const points = computed(() =>
            health().daily.map(({ day, weight_kg: value }) => ({
              day,
              value,
              amount: value == null ? null : measured(value, "kg", 1),
            })),
          );
          const observations = computed(() => points().filter((point) => point.value !== null));
          // One weigh-in is a measurement, not a change or a line.
          const single = () => observations().length === 1 && current().weight_change_kg === null;
          const canChart = () => observations().length >= 2 && chartable(points());
          const selected = () =>
            points().find((point) => point.day === inspection()?.day) ?? observations().at(-1);
          const meals = (
            <Panel
              focus={!props.weightFirst}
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
              <Metric
                scale="lead"
                label={current().three_meal_days ? tr("三餐覆盖日均摄入") : tr("记录日均值")}
                value={intake(current())}
                caption={coverage(current(), health().daily.length)}
              />
              <If when={!current().three_meal_days && current().logged_days > 0}>
                <Footnote>{tr("仅统计已记录的餐食，不代表全天摄入。")}</Footnote>
              </If>
              <If when={comparableIntake(health(), summary().previous)}>
                <Footnote>
                  {tr("前期三餐覆盖 %{days} 天 · %{value}", {
                    days: prior().three_meal_days,
                    value: intake(prior()),
                  })}
                </Footnote>
              </If>
              <Intake summary={summary()} day={day()} onInspect={day.set} onDay={openDay} />
              {nutrients() && (
                <MetricsGrid
                  items={[
                    {
                      title: tr("蛋白质"),
                      value: measured(nutrients()?.protein_g ?? null, tr("g/日"), 1),
                    },
                    {
                      title: tr("碳水化合物"),
                      value: measured(nutrients()?.carbs_g ?? null, tr("g/日"), 1),
                    },
                    {
                      title: tr("脂肪"),
                      value: measured(nutrients()?.fat_g ?? null, tr("g/日"), 1),
                    },
                  ]}
                />
              )}
            </Panel>
          );
          const weightPanel = (
            <Panel
              focus={props.weightFirst}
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
              {observations().length > 0 && (
                <Metric
                  scale="lead"
                  label={single() ? tr("本期实测体重") : tr("所选周期体重趋势变化")}
                  value={
                    single()
                      ? measured(observations()[0]?.value ?? null, "kg", 1)
                      : weight(current().weight_change_kg)
                  }
                  caption={
                    single()
                      ? dated(observations()[0]?.day)
                      : !prior().weight_days
                        ? tr("已记录 %{days} 天", { days: current().weight_days })
                        : tr(
                            "前期 %{v} · 本期 %{weight_days} 天 / 前期 %{weight_days1} 天有体重观测",
                            {
                              v: weight(prior().weight_change_kg),
                              weight_days: current().weight_days,
                              weight_days1: prior().weight_days,
                            },
                          )
                  }
                />
              )}
              {!single() && !canChart() && trend().latest && (
                <Footnote>
                  {tr("最近实测 %{day} · %{v}", {
                    day: dated(trend().latest?.day),
                    v: measured(trend().latest?.kg ?? null, "kg", 1),
                  })}
                </Footnote>
              )}
              {canChart() && (
                <>
                  <DayLink id="open-weight-day" point={selected()} onDay={openDay} />
                  <InteractiveTrend
                    health
                    label={tr("本期实测体重")}
                    points={points()}
                    compact
                    headline={inspection}
                    latestObserved
                    connect_observed
                  />
                </>
              )}
              {observations().length === 0 && !trend().latest && (
                <Footnote>{tr("本期没有体重记录。")}</Footnote>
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
      />
    </PageStack>
  );
}

function ChartNote(props: { text: string }) {
  const open = signal(false);
  return (
    <View style={{ alignItems: "flex-start" }}>
      <Action
        label={open() ? tr("收起说明") : tr("图表说明")}
        variant="quiet"
        size="compact"
        id="chart-note"
        run={() => open.set(!open())}
      />
      <If when={open()}>
        <Footnote>{props.text}</Footnote>
      </If>
    </View>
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
        health
        label={useRolling() ? tr("七日滚动体重趋势") : tr("实测体重")}
        unit="kg"
        points={safe() ? points() : []}
        reference={safe() ? reference() : undefined}
        connectObserved={!useRolling()}
        status={safe() ? null : tr("所选趋势区间没有可绘制的体重观测。")}
        selectionKey={`${props.trend.from}:${props.trend.to}:${props.mode}`}
      />
      <ChartNote
        text={
          useRolling() ? tr("趋势取七日滚动值，缺测处断开。") : tr("只连接实测点，未测日期不补值。")
        }
      />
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
        <Metric
          scale="lead"
          value={`${latest()?.percent.toFixed(1)} %`}
          caption={tr("最近体脂估计 · %{day}", {
            day: dated(latest()?.day),
          })}
        />
      </If>
      <Trend
        health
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
      <ChartNote text={tr("不同算法分别显示，不拼接为同一趋势。")} />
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
                variant="quiet"
                size="compact"
                id="fat-prev"
                run={() => algorithm.set(algorithms()[index() - 1].algorithm)}
              />
            )}
            {index() + 1 < algorithms().length && (
              <Action
                label={tr("下一个体脂算法")}
                variant="quiet"
                size="compact"
                id="fat-next"
                run={() => algorithm.set(algorithms()[index() + 1].algorithm)}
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
  const hint = useSwitchHint(query);
  const presentedWindow = () => {
    const result = query.display();
    return result ? span(result.trend) : "";
  };
  return (
    <PageStack>
      <Stack gap={6}>
        <DesignText variant="headline" numeric>
          {`${hint() === "updating" ? tr("更新中 · 当前显示 ") : hint() === "failed" ? tr("更新未完成 · 当前显示 ") : ""}${presentedWindow()}`}
        </DesignText>
        <Tabs
          label={tr("趋势窗口")}
          selected={`days-${days()}` as "days-30" | "days-90"}
          options={[
            { value: "days-30", label: tr("近 30 天") },
            { value: "days-90", label: tr("近 90 天") },
          ]}
          onChange={(value) => days.set(value === "days-90" ? 90 : 30)}
        />
      </Stack>
      <QueryContent
        query={query}
        render={(summary) => {
          const trend = () => summary().trend;
          const latest = () => trend().latest;
          const hasFat = () => trend().fat.length > 0;
          const rows = computed(() =>
            [...trend().points].reverse().filter((row) => row.kg !== null),
          );
          return (
            <PageStack>
              <FocusBand>
                <Tabs<Mode>
                  label={tr("曲线")}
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
                {!latest() && <Footnote>{tr("过去 90 天没有实测体重。")}</Footnote>}
                {latest() && (latest()?.day ?? "") < trend().from && (
                  <Footnote>{tr("最近实测早于所选趋势窗口。")}</Footnote>
                )}
                {!hasFat() && <Footnote>{tr("所选趋势窗口没有体脂估计。")}</Footnote>}
              </FocusBand>
              <Panel title={tr("趋势概览")} first>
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
                            value: measured(latest()?.kg ?? null, "kg", 1),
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
      />
    </PageStack>
  );
}
