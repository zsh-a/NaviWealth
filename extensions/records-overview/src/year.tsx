import { Sparkline } from "naviwealth-sdk/charts/trend";
import { displayAmount } from "naviwealth-sdk/money";
import { useQuery } from "naviwealth-sdk/queries";
import type { PageScope } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignText,
  Heatmap,
  type HeatPoint,
  IconAction,
  MonthTile,
  QueryContent,
  TaskSheet,
} from "naviwealth-sdk/ui";
import { computed, locale, signal, View } from "nsh";
import type { Money } from "./filters";
import { tr } from "./i18n";
import { monthsEn } from "./presentation";
import { ID, type Kind, queryKinds } from "./queries";

function monthName(month: number) {
  return locale().toLowerCase().startsWith("zh") ? `${month + 1}月` : monthsEn[month];
}
export function RecordYear(props: {
  scope: PageScope;
  active: () => boolean;
  kind: Kind;
  search: string;
  money?: Money;
  selected: string;
  weightsOnly: boolean;
  earliest: string;
  latest: string;
  onDay: (day: string) => void;
  close: () => void;
}) {
  const year = signal(Number(props.selected.slice(0, 4)));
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
  const series = computed(() =>
    months()
      .filter((m) => m.days.length)
      .map((m) => ({ day: m.days[0].day, value: m.count, amount: String(m.count) })),
  );
  const count = computed(() => series().reduce((n, m) => n + m.value, 0));
  const selected = () => months()[month() ?? 0];
  const legend = () =>
    props.kind === "transaction"
      ? tr("净支出 · %{unit}", { unit: unit() })
      : props.kind === "meal"
        ? tr("摄入 · kcal")
        : tr("记录 %{n} 天", { n: selected().count });
  function step(by: number) {
    month.set(null);
    year.set(year() + by);
  }
  return (
    <TaskSheet
      closeLabel={tr("关闭")}
      mode="editor"
      open
      title={tr("年度热力图")}
      id="year"
      close={props.close}
    >
      <View testID="record-year" style={{ gap: 8, paddingVertical: 8 }}>
        <View
          style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}
        >
          <View style={{ flexDirection: "row", alignItems: "center" }}>
            <IconAction
              id="previous-year"
              icon="back"
              feedback="selection"
              label={tr("上年")}
              disabled={year() <= Number(props.earliest.slice(0, 4))}
              run={() => step(-1)}
            />
            <DesignText numeric variant="title">
              {String(year())}
            </DesignText>
            <IconAction
              id="next-year"
              icon="chevron"
              feedback="selection"
              label={tr("下年")}
              disabled={year() >= Number(props.latest.slice(0, 4))}
              run={() => step(1)}
            />
          </View>
          <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
            <If when={month() !== null}>
              <Action
                id="all-months"
                label={tr("全年")}
                variant="inline"
                size="compact"
                run={() => month.set(null)}
              />
            </If>
          </View>
        </View>
        <QueryContent
          query={query}
          compact
          render={() => (
            <If
              when={month() !== null}
              else={
                <View style={{ gap: 4 }}>
                  <DesignText variant="subhead" tone="muted">
                    {count() ? tr("记录 %{n} 天", { n: count() }) : tr("这一年没有匹配的记录")}
                  </DesignText>
                  <If when={count() > 0 && series().length > 1}>
                    <Sparkline label={tr("每月记录天数")} height={48} points={series()} />
                  </If>
                  {Array.from({ length: 4 }, (_, row) => (
                    <View style={{ flexDirection: "row" }}>
                      {Array.from({ length: 3 }, (_, col) => {
                        const i = row * 3 + col;
                        const info = () => months()[i];
                        return (
                          <MonthTile
                            id={`year-month-${i + 1}`}
                            label={monthName(i)}
                            caption={info().count ? tr("%{n} 天", { n: info().count }) : ""}
                            accessibilityLabel={`${monthName(i)} · ${tr("记录 %{n} 天", { n: info().count })}`}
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
              <Heatmap
                label={monthName(month() ?? 0)}
                unit={legend()}
                selected={props.selected}
                points={selected().days}
                max={max()}
                actionPrefix="year-day"
                onDay={props.onDay}
              />
            </If>
          )}
        />
      </View>
    </TaskSheet>
  );
}
