import { displayAmount } from "naviwealth-sdk/assets/money";
import { civilDate } from "naviwealth-sdk/format";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ActionRow,
  DesignIcon,
  DesignText,
  Hairline,
  Metric,
  Tabs,
  type Tone,
} from "naviwealth-sdk/ui";
import { computed, effect, reduceMotion, signal, View } from "nsh";
import { Button } from "nsh/base";
import { DailyPlot, dayIndex, type Observation } from "./daily";

import { eventAmount } from "./event-format";
import { short, weight } from "./format";
import { tr } from "./i18n";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { ReadingOverview } from "./reading";
import { MoreLink, PageStack, Panel, Resource, Rows } from "./ui";

type Summary = NaviExtension.ReviewSummary;
type Open = (route: string, params?: Record<string, NaviExtension.Json>) => void;

const kcal = (value: number) => Math.round(value).toLocaleString("en-US");

/** A signed relative change, or null when there is no prior base. */
function percent(current: bigint, previous: bigint): number | null {
  if (previous <= 0n) {
    return null;
  }
  return Number(((current - previous) * 1000n) / previous) / 10;
}

type Card = {
  id: string;
  action: string;
  label: string;
  route: string;
  value?: string;
  tone?: Tone;
  note?: string | null;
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

function cards({ finance, health, selection }: Summary): Card[] {
  const items: Card[] = [];
  const versus = selection.period === "week" ? tr("较前一周") : tr("较前一月");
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
      note: spending.previous_records
        ? comparison(
            percent(BigInt(spending.current_minor), BigInt(spending.previous_minor)),
            "%",
            versus,
          )
        : tr("对比期无记录"),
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
        worth.status === "complete"
          ? comparison(
              percent(BigInt(worth.end_minor), BigInt(worth.start_minor)),
              "%",
              tr("较期初"),
            )
          : null,
    });
  }
  if (health) {
    const { daily, current, previous, goal_kcal: goal } = health;
    const avg = current.average?.kcal;
    const energy = (v: number) => `${kcal(v)} kcal`;
    const kg = (v: number) => `${v.toFixed(1)} kg`;
    const latest = [...daily].reverse().find((d) => d.weight_kg !== null);
    items.push(
      {
        id: "intake",
        action: "open-intake",
        route: "body",
        label: tr("日均摄入"),
        value: avg === undefined ? undefined : energy(avg),
        note:
          avg === undefined
            ? null
            : [
                tr("已记录 %{days} 天", { days: current.logged_days }),
                goal !== null
                  ? comparison(avg - goal, "\u00a0kcal", tr("较目标"))
                  : previous.average
                    ? comparison(avg - previous.average.kcal, "\u00a0kcal", versus)
                    : null,
              ]
                .filter(Boolean)
                .join(" · "),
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
        note:
          current.weight_change_kg === null
            ? latest && civilDate(latest.day)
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

function Metrics(props: { summary: Summary; open: Open; run: PageProps["run"] }) {
  const day = signal("");
  const period = computed(() => `${props.summary.current.from}:${props.summary.current.to}`);
  effect(() => {
    period();
    day.set("");
  });
  const choice = signal("");
  const expanded = signal(false);
  const all = computed(() => cards(props.summary));
  const series = computed(() => all().filter((c) => c.value && c.points?.length));
  const lead = computed(() => series().find((c) => c.id === choice()) ?? series()[0]);
  const inactive = computed(() => all().filter((c) => !c.value));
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
  const row = (c: Card) => (
    <View testID={`review-metric-${c.id}`}>
      <ActionRow
        id={c.action}
        label={c.label}
        value={c.value ?? tr("未记录")}
        valueTone={c.value ? c.tone : "muted"}
        subtitle={c.value ? (c.note ?? undefined) : undefined}
        accessibilityLabel={[c.label, c.value ?? tr("本期无记录"), c.value && c.note]
          .filter(Boolean)
          .join(" · ")}
        run={() => props.open(c.route)}
      />
    </View>
  );
  return (
    <View>
      {series().length > 1 && (
        <Tabs
          label={tr("逐日对比")}
          options={series().map((c) => ({ value: c.id, id: `show-${c.id}`, label: c.label }))}
          selected={lead()?.id ?? ""}
          onChange={(v) => choice.set(v)}
        />
      )}
      <If when={!!lead()}>
        <Button
          testID={`extension-action-${lead()?.action}`}
          accessibilityLabel={[lead()?.label, lead()?.value, lead()?.note, tr("查看明细")]
            .filter(Boolean)
            .join(" · ")}
          onPress={openLead}
          activeStyle={{ opacity: 0.65 }}
          style={{
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
            paddingVertical: 12,
            backgroundColor: "transparent",
          }}
        >
          <View testID={`review-metric-${lead()?.id}`} style={{ flex: 1, minWidth: 0 }}>
            <Metric
              label={series().length === 1 ? lead()?.label : undefined}
              value={lead()?.value ?? ""}
              scale="report"
              caption={lead()?.note ?? undefined}
            />
          </View>
          <DesignIcon icon="chevron" size={16} tone="muted" />
        </Button>
        <DailyPlot
          points={lead()?.points ?? []}
          day={day()}
          onInspect={day.set}
          onDay={openDay}
          dots={lead()?.id === "weight"}
          goal={lead()?.id === "intake" ? props.summary.health?.goal_kcal : null}
        />
        <Hairline />
      </If>
      {() =>
        all()
          .filter((c) => c.value && c !== lead())
          .map(row)
      }
      {() => inactive().length === 1 && row(inactive()[0])}
      {inactive().length > 1 && (
        <View>
          {inactive().length === all().length &&
            !props.summary.notes?.items.length &&
            !props.summary.events?.items.some((e) => Number(e.current) !== 0) &&
            !props.summary.finance?.income.current_records &&
            !props.summary.health?.current.recovery.measured_days &&
            !props.summary.health?.current.recovery.burned_days && (
              <DesignText variant="title">{tr("本期暂无可比较的指标")}</DesignText>
            )}
          <Button
            testID="extension-action-toggle-unrecorded"
            accessibilityLabel={
              expanded()
                ? tr("收起未记录的指标")
                : tr("查看未记录的指标 · %{n}", { n: inactive().length })
            }
            style={{
              minHeight: 48,
              flexDirection: "row",
              alignItems: "center",
              gap: 8,
              backgroundColor: "transparent",
            }}
            activeStyle={{ opacity: 0.68 }}
            onPress={() => expanded.set(!expanded())}
          >
            <View style={{ flex: 1, minWidth: 0 }}>
              <DesignText variant="subhead" tone="muted">
                {expanded()
                  ? tr("未记录")
                  : tr("未记录：%{names}", {
                      names: inactive()
                        .map((c) => c.label)
                        .join(tr("、")),
                    })}
              </DesignText>
            </View>
            <View
              style={{
                transform: [{ rotate: expanded() ? "-90deg" : "90deg" }],
                transitionProperty: "transform",
                transitionDuration: reduceMotion() ? 0 : 180,
              }}
            >
              <DesignIcon icon="chevron" size={15} tone="muted" />
            </View>
          </Button>
          {expanded() && inactive().map(row)}
        </View>
      )}
    </View>
  );
}

type Highlight = { id: string; label: string; sub?: string; value: string; onPress: () => void };

/** Exact facts computed from the period's own numbers; never prose. */
function highlights(summary: Summary, open: Open): Highlight[] {
  const items: Highlight[] = [];
  const { finance, health, selection } = summary;
  const currency = selection.currency;
  const versus = selection.period === "week" ? tr("前一周") : tr("前一月");
  const comparable = (finance?.spending.previous_records ?? 0) > 0;
  const categories = finance?.spending.categories ?? [];
  const breakdown = () => open("finance-breakdown", { kind: "spending-categories", category: "" });
  const top = [...categories].sort((a, b) =>
    BigInt(b.current_minor) > BigInt(a.current_minor) ? 1 : -1,
  )[0];
  if (top && BigInt(top.current_minor) > 0n) {
    items.push({
      id: "top-category",
      label: tr("最大支出 · %{name}", { name: top.name }),
      value: displayAmount(top.current_minor, currency),
      sub: comparable ? `${versus} ${displayAmount(top.previous_minor, currency)}` : undefined,
      onPress: breakdown,
    });
  }
  const rise = categories
    .map((category) => ({
      category,
      change: BigInt(category.current_minor) - BigInt(category.previous_minor),
    }))
    .filter((item) => item.change > 0n && item.category !== top)
    .sort((a, b) => (b.change > a.change ? 1 : -1))[0];
  if (comparable && rise) {
    items.push({
      id: "rising-category",
      label: tr("增加最多 · %{name}", { name: rise.category.name }),
      value: displayAmount(rise.change.toString(), currency, true),
      onPress: breakdown,
    });
  }
  const peak = (health?.daily ?? [])
    .filter((day) => day.kcal !== null)
    .sort((a, b) => (b.kcal ?? 0) - (a.kcal ?? 0))[0];
  if (peak?.kcal != null) {
    items.push({
      id: "peak-intake",
      label: tr("摄入最高"),
      value: `${civilDate(peak.day)} · ${kcal(peak.kcal)} kcal`,
      onPress: () => open("body", { day: peak.day }),
    });
  }
  const sleep = health?.current.recovery.sleep_seconds ?? null;
  const priorSleep = health?.previous.recovery.sleep_seconds ?? null;
  if (sleep !== null) {
    const minutes = Math.round(sleep / 60);
    const change = priorSleep === null ? 0 : Math.round((sleep - priorSleep) / 60);
    const versusSleep =
      change === 0
        ? ""
        : change > 0
          ? tr("（多 %{minutes} 分）", { minutes: change })
          : tr("（少 %{minutes} 分）", { minutes: -change });
    items.push({
      id: "sleep",
      label: tr("平均睡眠"),
      value: tr("%{v} 小时 %{v1} 分%{versusSleep}", {
        v: Math.floor(minutes / 60),
        v1: minutes % 60,
        versusSleep,
      }),
      onPress: () => open("body"),
    });
  }
  return items;
}

function Highlights(props: { summary: Summary; open: Open }) {
  const items = computed(() => highlights(props.summary, props.open));
  return () =>
    items().length ? (
      <Panel
        first
        title={props.summary.selection.period === "week" ? tr("周报要点") : tr("月报要点")}
      >
        <Rows
          items={items().map(({ id, label, value, sub, onPress }) => ({
            id: `highlight-${id}`,
            title: label,
            value,
            sub,
            accessibilityLabel: [label, value, sub].filter(Boolean).join(" · "),
            onPress,
          }))}
        />
      </Panel>
    ) : null;
}

function Journal(props: { summary: Summary; open: Open }) {
  const note = () => props.summary.notes?.items.at(-1);
  const events = () => props.summary.events?.items ?? [];
  return (
    <>
      {() =>
        props.summary.notes ? (
          <Panel
            first
            title={tr("笔记")}
            trailing={
              <MoreLink
                id="open-notes"
                label={note() ? tr("全部笔记") : tr("写下本期观察")}
                text={note() ? tr("全部") : tr("写一条")}
                onPress={() => props.open("notes")}
              />
            }
          >
            {note() ? (
              <View style={{ gap: 4 }}>
                <DesignText variant="body">{short(note()?.text ?? "", 120)}</DesignText>
                <DesignText variant="caption" tone="muted">
                  {civilDate(note()?.day ?? "")}
                </DesignText>
              </View>
            ) : null}
          </Panel>
        ) : null
      }
      {() =>
        events().length ? (
          <Panel
            first
            title={tr("事件")}
            trailing={
              <MoreLink
                id="open-events"
                label={tr("全部事件")}
                text={tr("全部")}
                onPress={() => props.open("events")}
              />
            }
          >
            {() => {
              // Zero counts are noise in a summary; the full page keeps them.
              const happened = events().filter((item) => Number(item.current) !== 0);
              return happened.length ? (
                <DesignText variant="body">
                  {short(
                    happened
                      .slice(0, 3)
                      .map((item) => `${item.name} ${eventAmount(item.current, item.unit)}`)
                      .join(" · "),
                    150,
                  )}
                </DesignText>
              ) : (
                <DesignText variant="subhead" tone="muted">
                  {tr("本期没有事件记录。")}
                </DesignText>
              );
            }}
          </Panel>
        ) : null
      }
    </>
  );
}

export function Overview(
  props: PageProps & {
    onChange: (value: PageProps["selection"]) => void;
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
  return (
    <View style={{ gap: 8 }}>
      <Period
        headerSwitch={props.headerSwitch}
        selection={props.selection}
        summary={summary.display()}
        pending={summary.previous()}
        updating={summary.loading()}
        onChange={props.onChange}
      />
      <Resource {...summary}>
        {(value) => {
          const open: Open = (route, params) =>
            openPage(
              props.run,
              route,
              value().selection,
              params ?? (["finance", "body", "weight"].includes(route) ? { day: "" } : {}),
            );
          return (
            <PageStack>
              <Metrics summary={value()} open={open} run={props.run} />
              <Highlights summary={value()} open={open} />
              <Journal summary={value()} open={open} />
              <ReadingOverview {...props} active={props.active} selection={value().selection} />
              {props.contributions?.(value().selection)}
            </PageStack>
          );
        }}
      </Resource>
    </View>
  );
}
