import { InteractiveTrend } from "naviwealth-sdk/assets/trend";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import { type NativePageProps, useDay } from "naviwealth-sdk/runtime";
import {
  Action,
  ActionRow,
  DesignIcon,
  DesignText,
  FocusBand,
  Hairline,
  IconAction,
  Metric,
  Note,
  PillSwitch,
  ResourceState,
  Section,
  SettingsGroup,
  Tabs,
} from "naviwealth-sdk/ui";
import { computed, fontScale, locale, signal, View } from "nsh";
import { Connection } from "./connection";
import { tr } from "./i18n";
import {
  authorizedRange,
  type Day,
  figure,
  formatHrv,
  GLANCE_METRICS,
  type MetricKey,
  type MetricSpec,
  metric,
  observations,
  SPECIALTY_METRICS,
  trendPoints,
  valueLabel,
} from "./observations";
import { canRead, useGarminActions, useGarminStatus, useHealth } from "./runtime";

function PermissionNotice() {
  return <Note>{tr("请在扩展权限中允许读取 Garmin 健康记录。")}</Note>;
}

/** The NSH JSX spread evaluates its object once; keep measured values
 * and their units reactive while the row/component identity stays retained. */
function Measure(props: {
  spec: MetricSpec;
  measured: number | undefined;
  label?: string;
  average?: boolean;
  caption?: string;
  scale?: "lead" | "tile" | "compact";
  testID?: string;
}) {
  const parts = computed(() => figure(props.spec, props.measured, props.average));
  return (
    <Metric
      label={props.label ?? props.spec.label}
      value={parts().value}
      unit={parts().unit}
      caption={props.caption}
      scale={props.scale}
      testID={props.testID}
    />
  );
}

function DailyMetrics(props: { row: Day; specs: readonly MetricSpec[]; compact?: boolean }) {
  return (
    <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 12 }}>
      <Each of={props.specs} key={(spec) => spec.key}>
        {(spec) => (
          <View style={{ width: fontScale() > 1.25 ? "100%" : "47%", flexGrow: 1, minWidth: 0 }}>
            <Measure
              spec={spec()}
              measured={props.row[spec().key]}
              caption={
                spec().key === "hrv_ms" && props.row.hrv_status
                  ? formatHrv(props.row.hrv_status)
                  : undefined
              }
              scale={props.compact ? "compact" : "tile"}
              testID={`garmin-metric-${spec().key}`}
            />
          </View>
        )}
      </Each>
    </View>
  );
}

function TodayContribution(props: NativePageProps) {
  const clock = useDay();
  const range = () => authorizedRange(clock.day(), clock.day(), clock.day());
  const resource = useHealth(props, range);
  const status = useGarminStatus(props);
  const actions = useGarminActions(props);
  const row = () => resource.data()?.series.garmin?.[0];
  return (
    <If when={canRead(props)}>
      <View testID="garmin-today-contribution" style={{ gap: 8 }}>
        <Hairline />
        <ActionRow
          id="garmin"
          label={tr("Garmin 健康")}
          subtitle={tr("查看日记录与趋势")}
          disabled={!clock.day() || actions.pending()}
          run={() => actions.openDay(clock.day())}
        />
        <If when={row()}>
          {(observed) => <DailyMetrics row={observed()} specs={GLANCE_METRICS} compact />}
        </If>
        <If when={resource.data() && !row()}>
          <Note>{tr("今日尚无测量。")}</Note>
        </If>
        <Connection
          owner={props}
          actions={actions}
          status={status}
          today={clock.day()}
          range={range()}
          compact
        />
        <ResourceState resource={resource} />
        {actions.error() && <Note error>{actions.error()}</Note>}
      </View>
    </If>
  );
}

function ReviewContribution(props: NativePageProps) {
  const clock = useDay();
  const range = () =>
    props.scope.type === "review"
      ? authorizedRange(clock.day(), props.scope.from, props.scope.to)
      : null;
  const resource = useHealth(props, range);
  const status = useGarminStatus(props);
  const actions = useGarminActions(props);
  const rows = () => resource.data()?.series.garmin ?? [];
  const readings = computed(() =>
    SPECIALTY_METRICS.map((spec) => ({ spec, ...observations(rows(), spec.key) })),
  );
  return (
    <If when={canRead(props)}>
      <View testID="garmin-review-contribution" style={{ gap: 8 }}>
        <Hairline />
        <ActionRow
          id="garmin-review-dashboard"
          label={tr("Garmin 恢复与活动")}
          subtitle={tr("本期日均 · 查看健康趋势")}
          run={actions.openDashboard}
          disabled={actions.pending()}
        />
        <If when={clock.day() && !range()}>
          <Note>{tr("所选期间超出扩展授权的历史范围。")}</Note>
        </If>
        <If when={resource.data()}>
          <Note>
            {tr("%{from} — %{to} · %{length} 天有观测", {
              from: resource.data()?.from,
              to: resource.data()?.to,
              length: rows().length,
            })}
          </Note>
          <If when={rows().length > 0} else={<Note>{tr("本期没有 Garmin 观测。")}</Note>}>
            <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 12 }}>
              <Each of={readings()} key={(item) => item.spec.key}>
                {(item) => (
                  <View
                    style={{ width: fontScale() > 1.25 ? "100%" : "47%", flexGrow: 1, minWidth: 0 }}
                  >
                    <Measure
                      spec={item().spec}
                      measured={item().mean}
                      average
                      caption={tr("%{count} 天有测量", { count: item().count })}
                    />
                  </View>
                )}
              </Each>
            </View>
          </If>
        </If>
        <Connection
          owner={props}
          actions={actions}
          status={status}
          today={clock.day()}
          range={range()}
        />
        <ResourceState resource={resource} />
        {actions.error() && <Note error>{actions.error()}</Note>}
      </View>
    </If>
  );
}

function SettingsContribution(props: NativePageProps) {
  const clock = useDay();
  const range = () => authorizedRange(clock.day(), clock.day(), clock.day());
  const status = useGarminStatus(props);
  const actions = useGarminActions(props);
  return (
    <View style={{ gap: 16 }}>
      <If when={canRead(props)} else={<PermissionNotice />}>
        <FocusBand>
          <Connection
            owner={props}
            actions={actions}
            status={status}
            today={clock.day()}
            range={range()}
            backfill
          />
        </FocusBand>
        <SettingsGroup>
          <ActionRow
            leading={<DesignIcon icon="calendar" tone="accent" size={19} />}
            id="garmin-settings-day"
            label={tr("日记录")}
            run={() => actions.openDay(clock.day())}
            disabled={!clock.day() || actions.pending()}
          />
          <ActionRow
            leading={<DesignIcon icon="chart" tone="accent" size={19} />}
            id="garmin-settings-dashboard"
            label={tr("健康趋势")}
            run={actions.openDashboard}
            disabled={actions.pending()}
          />
        </SettingsGroup>
      </If>
      {actions.error() && <Note error>{actions.error()}</Note>}
    </View>
  );
}

function DayPage(props: NativePageProps & { initialDay: string }) {
  const clock = useDay();
  const selected = signal(props.initialDay);
  const range = () => authorizedRange(clock.day(), selected(), selected());
  const resource = useHealth(props, range);
  const status = useGarminStatus(props);
  const actions = useGarminActions(props);
  const previous = () => !!clock.day() && selected() > shiftDay(clock.day(), -365);
  const next = () => !!clock.day() && selected() < clock.day();
  const row = () => resource.data()?.series.garmin?.[0];
  const energyBalance = computed(() => {
    const nutrition = resource.data()?.series.nutrition?.[0];
    const burn = row()?.burned_kcal;
    if (!nutrition || nutrition.meals === 0 || burn === undefined) {
      return null;
    }
    const difference = nutrition.kcal - burn;
    const rounded = Math.round(Math.abs(difference));
    const sign = rounded === 0 ? "" : difference < 0 ? "−" : "+";
    return `${sign}${valueLabel(metric("burned_kcal"), rounded)}`;
  });
  const sleep = metric("sleep_seconds");
  const sleepScore = metric("sleep_score");
  const recovery = [
    metric("hrv_ms"),
    metric("resting_hr"),
    metric("body_battery_high"),
    metric("stress_avg"),
  ];
  const activity = [
    metric("steps"),
    metric("burned_kcal"),
    metric("active_burned_kcal"),
    metric("resting_burned_kcal"),
  ];
  return (
    <View testID="native-garmin-day" style={{ gap: 20 }}>
      <View style={{ flexDirection: "row", alignItems: "center", flexWrap: "wrap", gap: 4 }}>
        <IconAction
          id="garmin-day-prev"
          icon="back"
          label={tr("前一天")}
          disabled={!previous()}
          run={() => selected.set(shiftDay(selected(), -1))}
        />
        <View style={{ flex: 1, minWidth: 100, alignItems: "center", gap: 2 }}>
          <DesignText variant="title" testID="garmin-selected-day" accessibilityLabel={selected()}>
            {civilDate(selected(), locale(), true)}
          </DesignText>
          <Note>{selected() === clock.day() ? tr("今天") : selected()}</Note>
        </View>
        <IconAction
          id="garmin-day-next"
          icon="chevron"
          label={tr("后一天")}
          disabled={!next()}
          run={() => selected.set(shiftDay(selected(), 1))}
        />
      </View>
      <If when={canRead(props)} else={<PermissionNotice />}>
        <If when={clock.day() && !range()}>
          <Note>{tr("此日期超出扩展授权范围。")}</Note>
        </If>
        <If when={row()}>
          {(day) => (
            <>
              <FocusBand>
                <View
                  style={{
                    flexDirection: "row",
                    flexWrap: "wrap",
                    gap: 12,
                    alignItems: "flex-start",
                  }}
                >
                  <View style={{ flex: 1, minWidth: fontScale() > 1.25 ? "100%" : 145 }}>
                    <Measure
                      spec={sleep}
                      measured={day().sleep_seconds}
                      scale="lead"
                      testID="garmin-metric-sleep_seconds"
                    />
                  </View>
                  <Measure
                    spec={sleepScore}
                    measured={day().sleep_score}
                    testID="garmin-metric-sleep_score"
                  />
                </View>
              </FocusBand>
              <Section title={tr("恢复")}>
                <DailyMetrics row={day()} specs={recovery} />
              </Section>
              <Hairline />
              <Section title={tr("活动与消耗")}>
                <DailyMetrics row={day()} specs={activity} />
                <If when={energyBalance()}>
                  <DesignText variant="caption" tone="muted" testID="garmin-energy-balance">
                    {tr("摄入与消耗净差 · %{v}", { v: energyBalance() })}
                  </DesignText>
                </If>
              </Section>
            </>
          )}
        </If>
        <If when={resource.data() && !row()}>
          <DesignText testID="garmin-empty-day" tone="muted">
            {tr("该日没有保存的 Garmin 测量。")}
          </DesignText>
        </If>
        <ResourceState resource={resource} />
        <Hairline />
        <Section title={tr("同步")}>
          <Connection
            owner={props}
            actions={actions}
            status={status}
            today={clock.day()}
            range={range()}
          />
        </Section>
      </If>
      {(actions.error() || clock.error()) && <Note error>{actions.error() ?? clock.error()}</Note>}
    </View>
  );
}

const PERIODS = [
  { value: "7", label: tr("7 天") },
  { value: "14", label: tr("14 天") },
  { value: "30", label: tr("30 天") },
] as const;
const TREND_OPTIONS: { value: MetricKey; label: string; id: string }[] = [
  { value: "sleep_seconds", label: tr("睡眠"), id: "garmin-trend-sleep" },
  { value: "hrv_ms", label: "HRV", id: "garmin-trend-hrv" },
  { value: "body_battery_high", label: tr("身体电量"), id: "garmin-trend-battery" },
  { value: "steps", label: tr("步数"), id: "garmin-trend-steps" },
  { value: "burned_kcal", label: tr("消耗"), id: "garmin-trend-energy" },
];
type Period = (typeof PERIODS)[number]["value"];
function Dashboard(props: NativePageProps & { openDay: () => void }) {
  const clock = useDay();
  const period = signal<Period>("7");
  const offset = signal(0);
  const chosen = signal<MetricKey>("sleep_seconds");
  const selected = signal<string | null>(null);
  const expanded = signal(false);
  const range = computed(() => {
    const today = clock.day();
    if (!today) {
      return null;
    }
    const end = shiftDay(today, -offset());
    return authorizedRange(today, shiftDay(end, 1 - Number(period())), end);
  });
  const resource = useHealth(props, range, true);
  const status = useGarminStatus(props);
  const actions = useGarminActions(props);
  const current = resource.display;
  const rows = () => current()?.series.garmin ?? [];
  const spec = () => metric(chosen());
  const summary = computed(() => observations(rows(), chosen()));
  const points = computed(() => {
    const data = current();
    return data ? trendPoints(data, rows(), spec()) : [];
  });
  const selectionKey = () => `${current()?.from ?? ""}:${current()?.to ?? ""}:${chosen()}`;
  const selectedDay = () => {
    const day = selected();
    const displayed = current();
    return day && displayed && day >= displayed.from && day <= displayed.to ? day : displayed?.to;
  };
  const prior = () => !!range() && range()?.from !== shiftDay(clock.day(), -365);
  const later = () => offset() > 0;
  const dailyRows = computed(() => [...rows()].sort((a, b) => b.day.localeCompare(a.day)));
  // The trend may be mounted in the day's own tab. Push a leaf detail so
  // the same date can be inspected without stacking duplicate tab pages.
  function inspectDay(day: string) {
    actions.run({ type: "open-page", route: "observation", params: { day } });
  }
  function changePeriod(value: Period) {
    period.set(value);
    selected.set(null);
    expanded.set(false);
  }
  function changeWindow(next: number) {
    offset.set(Math.max(0, Math.min(365, next)));
    selected.set(null);
    expanded.set(false);
  }
  return (
    <View testID="native-garmin-dashboard" style={{ gap: 20 }}>
      <If when={canRead(props)} else={<PermissionNotice />}>
        <Section>
          <Tabs
            options={TREND_OPTIONS}
            label={tr("健康指标")}
            selected={chosen()}
            onChange={(value) => {
              chosen.set(value);
              selected.set(null);
            }}
          />
          <FocusBand>
            <View
              style={{ flexDirection: "row", alignItems: "flex-start", flexWrap: "wrap", gap: 8 }}
            >
              <View style={{ flexGrow: 1, minWidth: 150 }}>
                <Measure
                  spec={spec()}
                  label={tr("平均%{label}", { label: spec().label })}
                  measured={summary().mean}
                  average
                  caption={tr("%{count} / %{days} 天有测量%{v}", {
                    count: summary().count,
                    days: points().length,
                    v: resource.previous() ? tr(" · 上次结果") : "",
                  })}
                  scale="lead"
                  testID="garmin-trend-average"
                />
              </View>
              <Action
                id="garmin-tab-day"
                variant="quiet"
                label={tr("日记录")}
                run={props.openDay}
                leading={<DesignIcon icon="calendar" size={16} tone="accent" />}
              />
            </View>
          </FocusBand>
          <InteractiveTrend
            compact
            height={158}
            observations
            health
            label={tr("%{label} · 每日观测", { label: spec().label })}
            points={points()}
            status={!current() && resource.loading() ? tr("正在读取…") : null}
            selectionKey={selectionKey()}
            onSelectionChange={(day) => selected.set(day)}
          />
          <View style={{ gap: 4, alignItems: "center" }}>
            <View style={{ flexDirection: "row", alignItems: "center", alignSelf: "stretch" }}>
              <IconAction
                id="garmin-window-prev"
                icon="back"
                label={tr("前段")}
                disabled={!prior()}
                run={() => changeWindow(offset() + Number(period()))}
              />
              <View style={{ flex: 1, minWidth: 0 }}>
                <PillSwitch
                  options={PERIODS}
                  idPrefix="garmin-period"
                  label={tr("日期范围")}
                  stretch
                  selected={period()}
                  onChange={changePeriod}
                />
              </View>
              <IconAction
                id="garmin-window-next"
                icon="chevron"
                label={tr("后段")}
                disabled={!later()}
                run={() => changeWindow(offset() - Number(period()))}
              />
            </View>
            <DesignText variant="caption" tone="muted" numeric>
              {range()?.from ?? "—"} – {range()?.to ?? "—"}
            </DesignText>
          </View>
          <Hairline />
          <ActionRow
            label={tr("查看选中日期")}
            subtitle={selectedDay()}
            id="garmin-chart-day"
            disabled={!resource.data() || !selectedDay() || actions.pending()}
            run={() => {
              const day = selectedDay();
              if (day && resource.data()) {
                inspectDay(day);
              }
            }}
          />
          <ResourceState resource={resource} />
        </Section>
        <Hairline />
        <Section title={tr("每日记录")}>
          <If when={current()}>
            <Note>{tr("%{length} 天有 Garmin 观测", { length: rows().length })}</Note>
            <If
              when={dailyRows().length > 0}
              else={<Note>{tr("这段时间没有本地 Garmin 记录。")}</Note>}
            >
              <View style={{ gap: 0 }}>
                <Each
                  of={expanded() ? dailyRows() : dailyRows().slice(0, 7)}
                  key={(day) => day.day}
                >
                  {(day, index) => (
                    <>
                      <If when={index() > 0}>
                        <Hairline />
                      </If>
                      <ActionRow
                        id={`garmin-record-${day().day}`}
                        label={civilDate(day().day, locale(), true)}
                        subtitle={day().day}
                        value={valueLabel(spec(), day()[chosen()])}
                        disabled={!resource.data() || actions.pending()}
                        run={() => inspectDay(day().day)}
                      />
                    </>
                  )}
                </Each>
              </View>
              <If when={dailyRows().length > 7}>
                <Action
                  id="garmin-show-all"
                  label={
                    expanded()
                      ? tr("收起记录")
                      : tr("查看全部 %{length} 天", { length: dailyRows().length })
                  }
                  run={() => expanded.set(!expanded())}
                />
              </If>
            </If>
          </If>
        </Section>
        <Hairline />
        <Section title={tr("数据同步")}>
          <Connection
            owner={props}
            actions={actions}
            status={status}
            today={clock.day()}
            range={range()}
            backfill
          />
        </Section>
      </If>
      {(actions.error() || clock.error()) && <Note error>{actions.error() ?? clock.error()}</Note>}
    </View>
  );
}

const VIEW_TABS = [
  { value: "day", label: tr("日记录"), id: "garmin-tab-day" },
  { value: "dashboard", label: tr("健康趋势"), id: "garmin-tab-dashboard" },
] as const;
type ViewTab = (typeof VIEW_TABS)[number]["value"];

export function Page(props: NativePageProps) {
  const clock = useDay();
  if (props.scope.type === "feature" && props.scope.route === "observation") {
    return (
      <DayPage
        extension={props.extension}
        scope={props.scope}
        active={props.active}
        granted={props.granted}
        initialDay={String(props.scope.params.day)}
      />
    );
  }
  const routeDay =
    props.scope.type === "feature" && props.scope.route === "day"
      ? props.scope.params.day
      : undefined;
  const isDayRoute = typeof routeDay === "string";
  const initialDay = typeof routeDay === "string" ? routeDay : "";
  const view = signal<ViewTab>(isDayRoute ? "day" : "dashboard");
  const day = () => initialDay || clock.day();
  return (
    <View style={{ gap: 16 }}>
      <If when={view() === "day"}>
        <Tabs options={VIEW_TABS} label={tr("视图")} selected={view()} onChange={view.set} />
        <If when={day()}>
          {(target) => (
            <DayPage
              extension={props.extension}
              active={props.active}
              scope={props.scope}
              granted={props.granted}
              initialDay={target()}
            />
          )}
        </If>
      </If>
      <If when={view() === "dashboard"}>
        <Dashboard
          openDay={() => view.set("day")}
          extension={props.extension}
          active={props.active}
          scope={props.scope}
          granted={props.granted}
        />
      </If>
    </View>
  );
}

export function Contribution(props: NativePageProps) {
  switch (props.scope.type) {
    case "today":
      return (
        <TodayContribution
          extension={props.extension}
          active={props.active}
          scope={props.scope}
          granted={props.granted}
        />
      );
    case "review":
      return (
        <ReviewContribution
          extension={props.extension}
          active={props.active}
          scope={props.scope}
          granted={props.granted}
        />
      );
    case "settings":
      return (
        <SettingsContribution
          extension={props.extension}
          active={props.active}
          scope={props.scope}
          granted={props.granted}
        />
      );
    default:
      return null;
  }
}

export { integrationTask } from "./service";
