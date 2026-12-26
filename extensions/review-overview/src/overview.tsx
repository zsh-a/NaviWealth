import { narrowReadout, ReadoutSlot } from "naviwealth-sdk/charts/readout";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount } from "naviwealth-sdk/money";
import { useQuery } from "naviwealth-sdk/queries";
import { section } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ActionRow,
  DesignIcon,
  DesignText,
  DisclosureChevron,
  Metric,
  pressed,
  Reveal,
  reflowOnChange,
  Stack,
  seriesSelection,
  TabQueryContent,
  Tabs,
  type Tone,
} from "naviwealth-sdk/ui";
import { type Accessor, computed, type JSX, type Signal, signal, View } from "nsh";
import { Button } from "nsh/base";
import { DailyPlot, dayIndex, type Observation } from "./daily";

import { DiningStory } from "./dining";
import { eventAmount } from "./event-format";
import { short, weight } from "./format";
import { comparableIntake, coverage } from "./health-format";
import { tr } from "./i18n";
import { Notes } from "./notes";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { readingForPeriod } from "./projection";
import { ReadingOverview, useOverviewReading } from "./reading";
import { comparisonLabel } from "./selection";
import { SpendingStory } from "./story";
import { Footnote, PageStack, Panel, Rows } from "./ui";

type Summary = NaviExtension.ReviewSummary;
type MetricSummary = Pick<
  Summary,
  "current" | "previous" | "selection" | "health" | "finance" | "dining"
>;
type Open = (route: string, params?: Record<string, NaviExtension.Json>) => void;

const kcal = (value: number) => Math.round(value).toLocaleString("en-US");

function financialComparison(change: string | null, versus: string) {
  return change === null ? null : tr("%{versus}%{change}", { versus, change });
}

type Card = {
  id: string;
  action: string;
  label: string;
  route: string;
  value?: string;
  tone?: Tone;
  note?: string | null;
  coverage?: string;
  points?: Observation[];
};

function comparison(value: number | null, unit: string, versus: string) {
  if (value === null) {
    return null;
  }
  const amount = Math.abs(value).toLocaleString("en-US", { maximumFractionDigits: 1 }) + unit;
  return Math.abs(value) < 0.05
    ? tr("%{versus}持平", { versus })
    : value > 0
      ? tr("%{versus}多 %{amount}", { versus, amount })
      : tr("%{versus}少 %{amount}", { versus, amount });
}

function cards({ finance, health, selection, previous: priorSpan }: MetricSummary): Card[] {
  const items: Card[] = [];
  const versus = comparisonLabel(selection);
  if (finance) {
    const { spending, spending_daily, net_worth: worth } = finance;
    const amount = (n: string) => displayAmount(n, selection.currency);
    // Reduce as integers before conversion. Only the signed plot coordinate is bounded.
    const peak = spending_daily.reduce((m, { minor }) => {
      const v = BigInt(minor ?? "0");
      return v > m ? v : -v > m ? -v : m;
    }, 1n);
    items.push({
      id: "spending",
      action: "open-finance",
      route: "finance",
      label: tr("支出"),
      value: spending.current_records ? amount(spending.current_minor) : undefined,
      note:
        spending.change_label !== null
          ? financialComparison(spending.change_label, versus)
          : spending.current_records && spending_daily.length > 1
            ? tr("已记录 %{days} 天", {
                days: spending_daily.filter((point) => point.minor !== null).length,
              })
            : null,
      points: spending_daily.map(({ day, minor }) => ({
        day,
        amount: minor === null ? null : amount(minor),
        value: minor === null ? null : Number((BigInt(minor) * 10000n) / peak),
      })),
    });
    const change = worth.status === "complete" ? BigInt(worth.change_minor) : 0n;
    items.push({
      id: "net-worth",
      action: "open-net-worth",
      route: "net-worth",
      label: tr("净资产变化"),
      value:
        worth.status === "complete"
          ? displayAmount(worth.change_minor, "CNY", true)
          : worth.status === "missing-rates"
            ? tr("缺少汇率")
            : undefined,
      tone: change === 0n ? "ink" : change > 0n ? "gain" : "loss",
      note:
        worth.status === "complete" ? financialComparison(worth.change_label, tr("较期初")) : null,
    });
  }
  if (health) {
    const { daily, current, previous, goal_kcal: goal } = health;
    const avg = (current.three_meal_average ?? current.logged_average)?.kcal;
    const energy = (v: number) => `${kcal(v)} kcal`;
    const kg = (v: number) => `${v.toFixed(1)} kg`;
    const latest = [...daily].reverse().find((d) => d.weight_kg !== null);
    items.push(
      {
        id: "intake",
        action: "open-intake",
        route: "body",
        label: current.three_meal_days
          ? tr("三餐覆盖日均摄入")
          : current.logged_days
            ? tr("记录日均摄入")
            : tr("日均摄入"),
        value: avg === undefined ? undefined : energy(avg),
        coverage: current.logged_days ? coverage(current, daily.length) : undefined,
        note:
          avg === undefined || !current.three_meal_days
            ? null
            : goal !== null && current.three_meal_days === daily.length
              ? comparison(avg - goal, " kcal", tr("较目标"))
              : previous.three_meal_average && comparableIntake(health, priorSpan)
                ? comparison(avg - previous.three_meal_average.kcal, " kcal", versus)
                : null,
        points: daily.map(({ day, kcal: v }) => ({
          day,
          value: v,
          amount: v === null ? null : energy(v),
        })),
      },
      {
        id: "weight",
        action: "open-body",
        route: "weight",
        label: tr("体重"),
        value: latest?.weight_kg == null ? undefined : kg(latest.weight_kg),
        coverage: latest && latest.day !== daily.at(-1)?.day ? civilDate(latest.day) : undefined,
        note:
          current.weight_change_kg === null
            ? daily.length > 1 && latest
              ? civilDate(latest.day)
              : null
            : tr("%{v} 本期趋势", { v: weight(current.weight_change_kg) }),
        points: daily.map(({ day, weight_kg: v }) => ({
          day,
          value: v,
          amount: v === null ? null : kg(v),
        })),
      },
    );
  }
  return items;
}

function Metrics(props: {
  summary: MetricSummary;
  inspect: (day: string) => void;
  hasJournal: boolean;
  journal: (featured: boolean) => JSX.Element;
  open: Open;
  run: PageProps["run"];
}) {
  const choice = signal("");
  const expanded = seriesSelection(() => props.summary.current.from, false);
  const all = computed(() => cards(props.summary));
  const facts = computed(() => highlights(props.summary, props.open));
  const singleDay = () => props.summary.current.from === props.summary.current.to;
  const series = computed(() => all().filter((c) => c.value && c.points?.length));
  const lead = computed(() => series().find((c) => c.id === choice()) ?? series()[0]);
  // The day is shared by metrics on the same calendar, including days
  // without a measurement. A different period starts at its latest observation.
  const day = seriesSelection(() => {
    const { current, selection } = props.summary;
    return JSON.stringify([current.from, current.to, selection.period, selection.currency]);
  }, "");
  const inactive = computed(() => all().filter((c) => !c.value));
  const switches = () => !singleDay() && series().length > 1;
  // The switch above the chart already reaches every plotted metric.
  const listed = () => all().filter((c) => c.value && c !== lead() && !(switches() && c.points));
  const inspected = computed(() => lead()?.points?.find((point) => point.day === day()));
  const openLead = () => {
    const { route, points = [] } = lead();
    props.open(route, { day: points[dayIndex(points, day())]?.day ?? "" });
  };
  const openDay = (day: string) => {
    const { selection } = props.summary;
    props.run(
      lead().id === "spending"
        ? { type: "open-review-finance", selection, target: { type: "spending-day", day } }
        : { type: "open-review-day", selection, day },
    );
  };
  const row = (c: Accessor<Card>) => (
    <View testID={`review-metric-${c().id}`}>
      <ActionRow
        id={c().action}
        label={c().label}
        value={c().value ?? tr("未记录")}
        valueTone={c().value ? c().tone : "muted"}
        subtitle={c().value ? c().coverage : undefined}
        accessibilityLabel={[
          c().label,
          c().value ?? tr("本期无记录"),
          c().id === "intake" && c().coverage,
          c().value && c().note,
        ]
          .filter(Boolean)
          .join(" · ")}
        run={() => props.open(c().route)}
      />
    </View>
  );
  const settle = reflowOnChange(() =>
    series()
      .map((card) => card.id)
      .join(":"),
  );
  return (
    <View ref={settle}>
      <If when={switches()}>
        <View style={{ marginBottom: 12 }}>
          <Tabs
            label={tr("逐日对比")}
            options={series().map((c) => ({
              value: c.id,
              id: `show-${c.id}`,
              label: c.id === "intake" ? tr("摄入") : c.label,
            }))}
            selected={lead()?.id ?? ""}
            onChange={(v) => choice.set(v)}
          />
        </View>
      </If>
      <If when={!!lead()}>
        <Stack gap={10}>
          <Button
            testID={`extension-action-${lead()?.action}`}
            accessibilityLabel={[
              lead()?.label,
              inspected() ? (inspected()?.amount ?? tr("未记录")) : lead()?.value,
              inspected()?.day ?? lead()?.note,
              tr("查看明细"),
            ]
              .filter(Boolean)
              .join(" · ")}
            onPress={openLead}
            activeStyle={pressed("row")}
            style={{
              flexDirection: "row",
              alignItems: "center",
              gap: 8,
              paddingVertical: 4,
              backgroundColor: "transparent",
            }}
          >
            <View testID={`review-metric-${lead()?.id}`} style={{ flex: 1, minWidth: 0 }}>
              {!switches() && (
                <DesignText variant="caption" tone="muted">
                  {lead()?.label}
                </DesignText>
              )}
              <ReadoutSlot variant="report">
                <Metric
                  value={inspected() ? (inspected()?.amount ?? "—") : (lead()?.value ?? "")}
                  scale="report"
                />
              </ReadoutSlot>
              <ReadoutSlot variant="caption" lines={narrowReadout() ? 2 : 1}>
                <DesignText fit={!narrowReadout()} variant="caption" tone="muted">
                  {inspected()
                    ? `${lead()?.label} · ${lead()?.value}`
                    : switches() && lead()?.id === "intake"
                      ? [lead()?.label, lead()?.note].filter(Boolean).join(" · ")
                      : lead()?.note || lead()?.coverage}
                </DesignText>
              </ReadoutSlot>
            </View>
            <DesignIcon icon="chevron" size={16} tone="muted" />
          </Button>
          <DailyPlot
            reset={
              day()
                ? () => {
                    day.set("");
                    props.inspect("");
                  }
                : undefined
            }
            points={lead()?.points ?? []}
            day={day()}
            onInspect={(date) => {
              day.set(date);
              props.inspect(date);
            }}
            onDay={openDay}
            dots={lead()?.id === "weight"}
            goal={lead()?.id === "intake" ? props.summary.health?.goal_kcal : null}
          />
          <If
            when={
              lead()?.id === "intake" &&
              (switches() || inspected() || lead()?.note) &&
              lead()?.coverage
            }
          >
            {(summary) => <Footnote>{summary()}</Footnote>}
          </If>
        </Stack>
        <View style={{ height: 16 }} />
      </If>
      <If when={lead()?.id === "spending" ? props.summary.finance : null}>
        {(finance) => (
          <SpendingStory
            finance={finance()}
            selection={props.summary.selection}
            records={(category) =>
              props.open("finance-breakdown", { kind: "selected-spending-records", category })
            }
          />
        )}
      </If>
      <Each of={listed()} key={(c) => c.id}>
        {row}
      </Each>
      <If
        when={
          props.summary.dining?.current.all.meals || props.summary.dining?.pending_meals
            ? props.summary.dining
            : null
        }
      >
        {(data) => (
          <DiningStory
            dining={data()}
            onReview={() =>
              props.run({ type: "open-review-dining", selection: props.summary.selection })
            }
            selection={props.summary.selection}
            onDay={(day) =>
              props.run({ type: "open-review-day", selection: props.summary.selection, day })
            }
          />
        )}
      </If>
      <Highlights summary={props.summary} items={facts()} featured={!lead()} />
      {props.journal(!lead() && !listed().length && !facts().length)}
      <If when={inactive().length > 0}>
        <View>
          {inactive().length === all().length &&
            !props.hasJournal &&
            !props.summary.finance?.income.current_records &&
            !props.summary.health?.current.recovery.measured_days &&
            !props.summary.health?.current.recovery.burned_days && (
              <DesignText variant="title">{tr("本期暂无可比较的指标")}</DesignText>
            )}
          <Reveal
            open={expanded()}
            content={
              <View>
                <Each of={inactive()} key={(c) => c.id}>
                  {row}
                </Each>
              </View>
            }
          >
            <Button
              accessibilityState={{ expanded: expanded() }}
              testID="extension-action-toggle-unrecorded"
              onPress={() => expanded.set(!expanded())}
              activeStyle={pressed("row")}
              style={{
                minHeight: 48,
                flexDirection: "row",
                alignItems: "center",
                gap: 6,
                backgroundColor: "transparent",
              }}
            >
              <DesignText variant="subhead" tone="muted">
                {expanded()
                  ? tr("收起未记录的指标")
                  : tr("查看未记录的指标 · %{n}", { n: inactive().length })}
              </DesignText>
              <DisclosureChevron expanded={expanded()} size={14} />
            </Button>
          </Reveal>
        </View>
      </If>
    </View>
  );
}

type Highlight = { id: string; label: string; sub?: string; value: string; onPress: () => void };

/** Exact facts computed from the period's own numbers; never prose. */
function highlights(summary: MetricSummary, open: Open): Highlight[] {
  const items: Highlight[] = [];
  const { finance, health, selection } = summary;
  const currency = selection.currency;
  const versus = comparisonLabel(selection);
  const categories = finance?.spending.categories ?? [];
  const breakdown = (category: string) =>
    open("finance-breakdown", { kind: "selected-spending-records", category });
  const top = categories[0];
  const rise = finance?.spending.largest_increase;
  const increase = rise
    ? displayAmount(
        (BigInt(rise.current_minor) - BigInt(rise.previous_minor)).toString(),
        currency,
        true,
      )
    : undefined;
  const showTop =
    categories.filter((c) => c.current_present && BigInt(c.current_minor) > 0n).length > 1;
  if (showTop) {
    items.push({
      id: "top-category",
      label: tr("最大支出 · %{name}", { name: top.name }),
      value: displayAmount(top.current_minor, currency),
      sub:
        rise?.account === top.account
          ? tr("增加最多 · %{name}", { name: increase })
          : top.previous_present
            ? tr("对比期 %{amount}", { amount: displayAmount(top.previous_minor, currency) })
            : undefined,
      onPress: () => breakdown(top.account),
    });
  }
  if (rise && increase && (!showTop || rise.account !== top.account)) {
    items.push({
      id: "rising-category",
      label: tr("增加最多 · %{name}", { name: rise.name }),
      value: increase,
      onPress: () => breakdown(rise.account),
    });
  }
  const sleep = health?.current.recovery.sleep_seconds ?? null;
  const priorSleep = health?.previous.recovery.sleep_seconds ?? null;
  if (sleep !== null) {
    const minutes = Math.round(sleep / 60);
    const change = priorSleep === null ? 0 : Math.round((sleep - priorSleep) / 60);
    items.push({
      id: "sleep",
      label: tr("平均睡眠"),
      sub: change ? (comparison(change, tr(" 分钟"), versus) ?? undefined) : undefined,
      value: tr("%{v} 小时 %{v1} 分", { v: Math.floor(minutes / 60), v1: minutes % 60 }),
      onPress: () => open("body"),
    });
  }
  return items;
}

function Highlights(props: { summary: MetricSummary; items: Highlight[]; featured: boolean }) {
  const items = () => props.items;
  return () => {
    if (!items().length) {
      return null;
    }
    const rows = (
      <Rows
        items={items().map(({ id, label, value, sub, onPress }) => ({
          id: `highlight-${id}`,
          title: label,
          sub,
          value,
          onPress,
          accessibilityLabel: [label, value, sub].filter(Boolean).join(" · "),
        }))}
      />
    );
    return props.featured || items().length === 1 ? (
      rows
    ) : (
      <Panel title={props.summary.selection.period === "week" ? tr("周报要点") : tr("月报要点")}>
        {rows}
      </Panel>
    );
  };
}

function Journal(props: {
  featured: boolean;
  summary: Summary;
  open: Open;
  run: PageProps["run"];
  composing: Signal<boolean>;
}) {
  const events = section(() => props.summary.events?.items ?? []);
  const recorded = computed(() => events().filter((item) => Number(item.current) !== 0));
  const summary = computed(() =>
    short(
      recorded()
        .slice(0, 3)
        .map((item) => `${item.name} ${eventAmount(item.current, item.unit)}`)
        .join(" · "),
      150,
    ),
  );
  return (
    <>
      <Notes summary={props.summary} run={props.run} composing={props.composing} />
      <If when={events().length > 0}>
        <If
          when={props.featured && recorded().length === 1 ? recorded()[0] : undefined}
          else={
            <ActionRow
              id="open-events"
              label={tr("事件")}
              accessibilityLabel={[tr("全部事件"), summary() || tr("未记录")].join(" · ")}
              subtitle={recorded().length > 1 ? summary() : undefined}
              value={recorded().length > 1 ? undefined : summary() || tr("未记录")}
              valueTone="muted"
              run={() => props.open("events")}
            />
          }
        >
          {(item) => (
            <Button
              testID="extension-action-open-events"
              accessibilityLabel={[tr("全部事件"), summary()].join(" · ")}
              activeStyle={pressed("row")}
              onPress={() => props.open("events")}
              style={{
                backgroundColor: "transparent",
                flexDirection: "row",
                alignItems: "center",
                paddingVertical: 12,
                gap: 10,
              }}
            >
              <View style={{ flex: 1, minWidth: 0, gap: 4 }}>
                <DesignText variant="body" tone="muted">
                  {item().name}
                </DesignText>
                <Metric scale="report" value={eventAmount(item().current, item().unit)} />
              </View>
              <DesignIcon icon="chevron" size={16} tone="muted" />
            </Button>
          )}
        </If>
      </If>
    </>
  );
}

export function Overview(
  props: PageProps & {
    headerSwitch: boolean;
  },
) {
  const summary = useQuery<Summary>(
    ID,
    () => props.scope,
    () => ({ type: "review-summary", selection: props.selection }),
    () => props.active !== false,
    () => "review-overview",
  );
  // A new period starts with its notes folded.
  const composing = seriesSelection(() => JSON.stringify(props.selection), false);
  // Both reads start immediately. Only the summary controls the visible period.
  const reading = useOverviewReading(props);
  const displayed = computed<NaviExtension.ReviewReading | undefined>(
    (last?: NaviExtension.ReviewReading) =>
      readingForPeriod(summary.display(), reading.display(), last),
  );
  const preview = {
    ...reading,
    display: displayed,
    data: () => readingForPeriod(summary.data(), reading.data()),
    previous: () => !!displayed() && !readingForPeriod(summary.data(), reading.data()),
    loading: () => !summary.previous() && reading.loading(),
    error: () => (summary.previous() ? null : reading.error()),
  };
  return (
    <View style={{ gap: 8 }}>
      <Period
        headerSwitch={props.headerSwitch}
        calendar={props.calendar}
        query={summary}
        comparison="matched"
      />
      <TabQueryContent
        query={summary}
        render={(value) => {
          const metrics = section(() => {
            const { current, previous, selection, health, finance, dining } = value();
            return { current, previous, selection, health, finance, dining };
          });
          const selection = section(() => value().selection);
          const canWrite = computed(() => summary.data()?.notes?.items.length === 0);
          // The metric that was pressed leads its page.
          const open: Open = (target, params) => {
            const route =
              target === "weight" ? "body" : target === "net-worth" ? "finance" : target;
            openPage(props.run, route, value().selection, {
              ...(route === "body" || route === "finance"
                ? { day: "", lead: route === target ? "" : target }
                : {}),
              ...params,
            });
          };
          return (
            <PageStack>
              <Metrics
                inspect={props.calendar.inspected.set}
                journal={(featured) => (
                  <Journal
                    featured={featured}
                    summary={value()}
                    open={open}
                    run={props.run}
                    composing={composing}
                  />
                )}
                summary={metrics()}
                open={open}
                run={props.run}
                hasJournal={
                  !!value().notes?.items.length ||
                  !!value().events?.items.some((e) => Number(e.current) !== 0)
                }
              />

              <ReadingOverview
                {...props}
                reading={preview}
                selection={selection()}
                writeNote={canWrite() && !composing() ? () => composing.set(true) : undefined}
              />
              {props.contributions?.(selection())}
            </PageStack>
          );
        }}
      />
    </View>
  );
}
