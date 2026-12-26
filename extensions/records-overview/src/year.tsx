import { calendarMonth } from "naviwealth-sdk/format";
import { displayAmount } from "naviwealth-sdk/money";
import { useQuery } from "naviwealth-sdk/queries";
import type { PageScope } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignIcon,
  DesignText,
  Heatmap,
  type HeatPoint,
  IconAction,
  MonthTile,
  QueryContent,
  TaskSheet,
} from "naviwealth-sdk/ui";
import { batch, computed, signal, View } from "nsh";
import type { Money } from "./filter-model";
import { tr } from "./i18n";
import { ID, type Kind, queryKinds } from "./queries";

function monthIndex(day: string) {
  return Number(day.slice(0, 4)) * 12 + Number(day.slice(5, 7)) - 1;
}

export function RecordYear(props: {
  scope: PageScope;
  active: () => boolean;
  kind: Kind;
  search: string;
  money?: Money;
  selected: string;
  initialYear: number;
  weightsOnly: boolean;
  earliest: string;
  latest: string;
  onDay: (day: string) => void;
  close: () => void;
}) {
  const year = signal(props.initialYear);
  const month = signal<number | null>(null);
  const query = useQuery<NaviExtension.RecordDaysResult>(
    ID,
    () => props.scope,
    () => ({
      type: "record-days",
      from: [props.earliest, `${year()}-01-01`].sort()[1],
      to: [props.latest, `${year()}-12-31`].sort()[0],
      kinds: queryKinds(props.kind),
      search: props.search.trim() || null,
      weights_only: props.weightsOnly,
      money: props.money,
    }),
    props.active,
  );
  const unit = () => props.money?.currency ?? "CNY";
  const points = computed<HeatPoint[]>(() =>
    (query.display()?.index.days ?? []).map((d) => {
      if (!d.records) {
        return { day: d.day, value: null };
      }
      const count = tr("%{records} 条记录", { records: d.records });
      if (props.kind === "meal" && d.kcal !== null) {
        return {
          day: d.day,
          value: Math.max(1, Math.round(d.kcal)),
          label: `${Math.round(d.kcal)} kcal`,
        };
      }
      if (props.kind === "transaction") {
        const amount = d.spending.find((s) => s.currency === unit());
        // A single currency determines intensity; never add unlike units.
        const value = amount
          ? Math.max(1, Number(BigInt(amount.minor) > 0n ? BigInt(amount.minor) : 0n))
          : 1;
        return {
          day: d.day,
          value,
          label: [count, ...d.spending.map((s) => displayAmount(s.minor, s.currency))].join(" · "),
        };
      }
      return {
        day: d.day,
        value: ["weight", "body", "garmin"].includes(props.kind) ? 1 : d.records,
        label: count,
      };
    }),
  );
  const max = computed(() => Math.max(1, ...points().map((p) => p.value ?? 0)));
  const months = computed(() => {
    const groups = Array.from({ length: 12 }, () => [] as HeatPoint[]);
    for (const p of points()) {
      groups[Number(p.day.slice(5, 7)) - 1].push(p);
    }
    return groups.map((days) => ({ days, count: days.filter((p) => p.value !== null).length }));
  });
  const count = computed(() => months().reduce((n, m) => n + m.count, 0));
  const monthly = () => month() !== null;
  const selected = () => months()[month() ?? 0];
  const legend = () =>
    props.kind === "transaction"
      ? tr("净支出 · %{unit}", { unit: unit() })
      : props.kind === "meal"
        ? tr("摄入 · kcal")
        : tr("记录 %{n} 天", { n: selected().count });
  const name = (i: number, full = false) =>
    calendarMonth(`${year()}-${String(i + 1).padStart(2, "0")}-01`, full);
  const title = () => (monthly() ? name(month() ?? 0, true) : tr("%{year}年", { year: year() }));
  const page = () => (monthly() ? year() * 12 + (month() ?? 0) : year());
  const bound = (day: string) => (monthly() ? monthIndex(day) : Number(day.slice(0, 4)));
  function step(by: number) {
    const next = page() + by;
    if (next < bound(props.earliest) || next > bound(props.latest)) {
      return;
    }
    if (!monthly()) {
      year.set(next);
      return;
    }
    batch(() => {
      year.set(Math.floor(next / 12));
      month.set(next % 12);
    });
  }
  const allMonths = () => month.set(null);
  return (
    <TaskSheet
      closeLabel={tr("关闭")}
      mode="compact"
      open
      title={monthly() ? title() : tr("年度热力图")}
      id="year"
      close={props.close}
      onBack={monthly() ? allMonths : undefined}
      heading={
        <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
          <IconAction
            id={monthly() ? "previous-month" : "previous-year"}
            icon="back"
            feedback="selection"
            label={monthly() ? tr("上个月") : tr("上年")}
            disabled={page() <= bound(props.earliest)}
            run={() => step(-1)}
          />
          <View style={{ minWidth: 0, flex: 1, alignItems: "center" }}>
            <DesignText numeric variant="headline" fit>
              {title()}
            </DesignText>
          </View>
          <IconAction
            id={monthly() ? "next-month" : "next-year"}
            icon="chevron"
            feedback="selection"
            label={monthly() ? tr("下个月") : tr("下年")}
            disabled={page() >= bound(props.latest)}
            run={() => step(1)}
          />
        </View>
      }
    >
      <View testID="record-year" style={{ minHeight: 390 }}>
        <QueryContent
          query={query}
          compact
          render={() => (
            <If
              when={monthly()}
              else={
                <View style={{ gap: 8 }}>
                  <DesignText variant="subhead" tone="muted">
                    {count() ? tr("记录 %{n} 天", { n: count() }) : tr("这一年没有匹配的记录")}
                  </DesignText>
                  {Array.from({ length: 4 }, (_, row) => (
                    <View style={{ flexDirection: "row" }}>
                      {Array.from({ length: 3 }, (_, col) => {
                        const i = row * 3 + col;
                        const info = () => months()[i];
                        return (
                          <MonthTile
                            id={`year-month-${i + 1}`}
                            label={name(i)}
                            caption={info().count ? tr("%{n} 天", { n: info().count }) : ""}
                            accessibilityLabel={`${name(i)} · ${tr("记录 %{n} 天", { n: info().count })}`}
                            points={info().days}
                            max={max()}
                            onPress={() => month.set(i)}
                          />
                        );
                      })}
                    </View>
                  ))}
                </View>
              }
            >
              <View style={{ gap: 6 }}>
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 8,
                    flexWrap: "wrap",
                  }}
                >
                  <Action
                    id="all-months"
                    label={tr("全年")}
                    variant="inline"
                    leading={<DesignIcon icon="back" size={16} tone="accent" />}
                    feedback="selection"
                    run={allMonths}
                  />
                  <DesignText variant="subhead" tone="muted">
                    {legend()}
                  </DesignText>
                </View>
                <Heatmap
                  label=""
                  unit=""
                  selected={props.selected}
                  points={selected().days}
                  max={max()}
                  actionPrefix="year-day"
                  onDay={props.onDay}
                />
              </View>
            </If>
          )}
        />
      </View>
    </TaskSheet>
  );
}
