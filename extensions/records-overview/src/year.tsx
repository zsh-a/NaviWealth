import { Sparkline } from "naviwealth-sdk/assets/trend";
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
} from "naviwealth-sdk/ui";
import { computed, locale, signal, View } from "nsh";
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
  weightsOnly: boolean;
  earliest: string;
  latest: string;
  onDay: (day: string) => void;
  close: () => void;
}) {
  const year = signal(Number(props.latest.slice(0, 4)));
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
    }),
    props.active,
  );
  const points = computed(() =>
    (query.display()?.index.days ?? []).map((d) => ({ day: d.day, value: d.records || null })),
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
  const monthTotal = () => selected().days.reduce((n, p) => n + (p.value ?? 0), 0);
  function step(by: number) {
    month.set(null);
    year.set(year() + by);
  }
  return (
    <View testID="record-year" style={{ gap: 8, paddingVertical: 8 }}>
      <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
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
              variant="quiet"
              size="compact"
              run={() => month.set(null)}
            />
          </If>
          <IconAction id="close-year" icon="close" label={tr("收起")} run={props.close} />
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
                  {count()
                    ? `${tr("记录 %{n} 天", { n: count() })} · ${tr("每月记录天数")}`
                    : tr("这一年没有匹配的记录")}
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
                          caption={info().days.length ? tr("%{n} 天", { n: info().count }) : "–"}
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
              unit={tr("%{records} 条记录", { records: monthTotal() })}
              points={selected().days.map((p) => ({
                ...p,
                label: p.value ? tr("%{records} 条记录", { records: p.value }) : undefined,
              }))}
              max={max()}
              actionPrefix="year-day"
              onDay={props.onDay}
            />
          </If>
        )}
      />
    </View>
  );
}
