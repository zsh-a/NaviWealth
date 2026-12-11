import { displayMoneyLabel } from "naviwealth-sdk/assets/money";
import { Sparkline } from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignIcon, DesignText, palette, Surface, type Tone } from "naviwealth-sdk/ui";
import { computed, fontScale, locale, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import type { JSX } from "nsh/types";
import { eventAmount } from "./event-format";
import { chartMinor, money, short, weight } from "./format";
import { tr } from "./i18n";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { ReadingOverview } from "./reading";
import { PageStack, Resource } from "./ui";

type Summary = NaviExtension.ReviewSummary;
type Open = (route: string, params?: Record<string, NaviExtension.Json>) => void;

const kcal = (value: number) => Math.round(value).toLocaleString("en-US");
/** A CNY amount in whole yuan for compact captions (`¥378,881`). */
const whole = (minor: string) => displayMoneyLabel(money(minor, "CNY")).replace(/\.\d+$/, "");
const dayLabel = (day: string) => civilDate(day, locale());

/** A signed relative change, or null when there is no prior base. */
function percent(current: bigint, previous: bigint): number | null {
  if (previous <= 0n) {
    return null;
  }
  return Number(((current - previous) * 1000n) / previous) / 10;
}

/** ▲ / ▼ and an amount; flat changes read as "持平". */
function delta(value: number | null, unit: string, suffix: string): string | null {
  if (value === null) {
    return null;
  }
  if (Math.abs(value) < 0.05) {
    return tr("持平 %{suffix}", { suffix });
  }
  const amount = Math.abs(value).toLocaleString("en-US", { maximumFractionDigits: 1 });
  return `${value > 0 ? "▲" : "▼"} ${amount}${unit} ${suffix}`;
}

function compareLabel(summary: Summary): string {
  const { period, back } = summary.selection;
  if (period === "week") {
    return back <= 1 ? tr("较上周") : tr("较前一周");
  }
  return back <= 1 ? tr("较上月") : tr("较前一月");
}

/** Daily bars scaled to the period's largest day; empty days as a flat track. */
function MiniBars(props: {
  values: (number | null)[];
  highlight?: (value: number) => boolean;
  /** A reference the bars are drawn against (the energy goal). */
  ceiling?: number | null;
}) {
  const p = palette();
  const max = () =>
    Math.max(1, (props.ceiling ?? 0) * 1.15, ...props.values.map((value) => value ?? 0));
  return (
    <View
      accessibilityElementsHidden
      style={{ flexDirection: "row", alignItems: "flex-end", gap: 3, height: 36 }}
    >
      {props.values.map((value) => (
        <View style={{ flex: 1, height: "100%", justifyContent: "flex-end" }}>
          <View
            style={{
              height: value === null || value === 0 ? 3 : `${Math.max(8, (value / max()) * 100)}%`,
              borderRadius: 2,
              backgroundColor:
                value === null || value === 0
                  ? p().track
                  : props.highlight?.(value)
                    ? p().caution
                    : p().accent,
            }}
          />
        </View>
      ))}
    </View>
  );
}

function MetricCard(props: {
  id: string;
  action: string;
  label: string;
  value: string;
  valueTone?: Tone;
  note?: string | null;
  noteTone?: Tone;
  chart?: JSX.Element;
  disabled?: boolean;
  onPress: () => void;
}) {
  const empty = () => props.value === "—";
  return (
    <Button
      testID={`extension-action-${props.action}`}
      accessibilityLabel={[props.label, props.value, props.note, tr("查看明细")]
        .filter(Boolean)
        .join(" · ")}
      disabled={props.disabled}
      onPress={props.onPress}
      activeStyle={{ opacity: 0.8 }}
      style={{ flex: 1, minWidth: 0, backgroundColor: "transparent" }}
    >
      <Surface kind="content" padding={14} radius={18} gap={6}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
          <View style={{ flex: 1, minWidth: 0 }}>
            <DesignText variant="subhead" tone="muted">
              {props.label}
            </DesignText>
          </View>
          <DesignIcon icon="chevron" size={13} tone="faint" />
        </View>
        <View testID={`review-metric-${props.id}`} style={{ gap: 6 }}>
          {/* Nothing recorded: one quiet line in the same card (it stays
              mounted across periods) instead of a dash and an empty chart. */}
          {() =>
            empty() ? (
              <DesignText variant="subhead" tone="muted">
                {tr("本期无记录")}
              </DesignText>
            ) : (
              <>
                <DesignText variant="figure" tone={props.valueTone}>
                  {props.value}
                </DesignText>
                <DesignText variant="caption" tone={props.noteTone ?? "muted"}>
                  {props.note ?? " "}
                </DesignText>
              </>
            )
          }
        </View>
        {() => !empty() && (props.chart ?? <View style={{ height: 36 }} />)}
      </Surface>
    </Button>
  );
}

type Card = {
  id: string;
  action: string;
  label: string;
  value: string;
  valueTone?: Tone;
  note: string | null;
  noteTone?: Tone;
  chart?: JSX.Element;
  disabled: boolean;
  route: string;
};

function financeCards(summary: Summary): Card[] {
  const { finance, selection } = summary;
  const versus = compareLabel(summary);
  const currency = selection.currency;
  const spend = finance?.spending;
  const worth = finance?.net_worth;
  const change = worth?.status === "complete" ? BigInt(worth.change_minor) : null;
  return [
    {
      id: "spending",
      action: "open-finance",
      label: currency === "CNY" ? tr("支出") : tr("支出 · %{currency}", { currency }),
      value:
        spend && spend.current_records > 0
          ? displayMoneyLabel(money(spend.current_minor, currency))
          : "—",
      note: spend
        ? spend.previous_records > 0
          ? delta(percent(BigInt(spend.current_minor), BigInt(spend.previous_minor)), "%", versus)
          : tr("对比期无记录")
        : null,
      chart: finance ? (
        <MiniBars values={finance.spending_daily.map((day) => chartMinor(day.minor))} />
      ) : undefined,
      disabled: !finance,
      route: "finance",
    },
    {
      id: "net-worth",
      action: "open-net-worth",
      label: tr("净资产变化"),
      value:
        worth?.status === "complete"
          ? `${change && change > 0n ? "+" : ""}${displayMoneyLabel(money(worth.change_minor, "CNY"))}`
          : worth?.status === "missing-rates"
            ? tr("缺少汇率")
            : "—",
      valueTone: change === null || change === 0n ? "ink" : change > 0n ? "gain" : "loss",
      note:
        worth?.status === "complete"
          ? delta(
              percent(BigInt(worth.end_minor), BigInt(worth.start_minor)),
              "%",
              tr("期初至期末"),
            )
          : null,
      chart:
        worth?.status === "complete" ? (
          <View style={{ height: 36, justifyContent: "flex-end" }}>
            <DesignText variant="caption" tone="faint">
              {`${whole(worth.start_minor)} → ${whole(worth.end_minor)}`}
            </DesignText>
          </View>
        ) : undefined,
      disabled: !finance,
      route: "finance",
    },
  ];
}

function healthCards(summary: Summary): Card[] {
  const { health } = summary;
  const versus = compareLabel(summary);
  const daily = health?.daily ?? [];
  const goal = health?.goal_kcal ?? null;
  const average = health?.current.average?.kcal ?? null;
  const previousAverage = health?.previous.average?.kcal ?? null;
  const lastWeight = [...daily].reverse().find((day) => day.weight_kg !== null)?.weight_kg ?? null;
  const weighed = daily.filter((day) => day.weight_kg !== null).length;
  const trend = health?.current.weight_change_kg ?? null;
  return [
    {
      id: "intake",
      action: "open-intake",
      label: tr("日均摄入"),
      value: average === null ? "—" : `${kcal(average)} kcal`,
      note:
        average !== null && goal !== null
          ? average > goal
            ? tr("高于目标 %{v}", { v: kcal(average - goal) })
            : tr("低于目标 %{v}", { v: kcal(goal - average) })
          : average !== null && previousAverage !== null
            ? delta(average - previousAverage, " kcal", versus)
            : null,
      noteTone: average !== null && goal !== null && average > goal ? "caution" : "muted",
      chart: health ? (
        <MiniBars
          values={daily.map((day) => day.kcal)}
          highlight={(value) => goal !== null && value > goal}
          ceiling={goal}
        />
      ) : undefined,
      disabled: !health,
      route: "body",
    },
    {
      id: "weight",
      action: "open-body",
      label: tr("体重"),
      value: lastWeight === null ? "—" : `${lastWeight.toFixed(1)} kg`,
      note: trend === null ? null : tr("%{v} 本期趋势", { v: weight(trend) }),
      chart:
        weighed >= 2 ? (
          <Sparkline
            label={tr("本期体重")}
            compact
            height={36}
            sparse
            connect_observed
            points={daily.map((day) => ({
              day: day.day,
              value: day.weight_kg,
              amount: day.weight_kg === null ? null : `${day.weight_kg} kg`,
            }))}
          />
        ) : undefined,
      disabled: !health,
      route: "body",
    },
  ];
}

function Metrics(props: { summary: Summary; open: Open }) {
  const cards = computed(() => [...financeCards(props.summary), ...healthCards(props.summary)]);
  const columns = () => (fontScale() > 1.25 || windowSize().width < 340 ? 1 : 2);
  // Four stable cards whose props follow the summary: a period change
  // updates them in place instead of remounting the grid.
  const card = (index: number) => (
    <MetricCard
      id={cards()[index].id}
      action={cards()[index].action}
      label={cards()[index].label}
      value={cards()[index].value}
      valueTone={cards()[index].valueTone}
      note={cards()[index].note}
      noteTone={cards()[index].noteTone}
      chart={cards()[index].chart}
      disabled={cards()[index].disabled}
      onPress={() => props.open(cards()[index].route)}
    />
  );
  const items = [0, 1, 2, 3].map(card);
  return (
    <View style={{ gap: 10 }}>
      {() =>
        columns() === 2 ? (
          [0, 2].map((start) => (
            <View style={{ flexDirection: "row", gap: 10 }}>
              {items[start]}
              {items[start + 1]}
            </View>
          ))
        ) : (
          <View style={{ gap: 10 }}>{items}</View>
        )
      }
    </View>
  );
}

type Highlight = { id: string; label: string; value: string; onPress: () => void };

/** Exact facts computed from the period's own numbers; never prose. */
function highlights(summary: Summary, open: Open): Highlight[] {
  const items: Highlight[] = [];
  const { finance, health, selection } = summary;
  const currency = selection.currency;
  const versus = selection.period === "week" ? tr("上周") : tr("上月");
  const categories = finance?.spending.categories ?? [];
  const breakdown = () => open("finance-breakdown", { kind: "spending-categories", category: "" });
  const top = [...categories].sort((a, b) =>
    BigInt(b.current_minor) > BigInt(a.current_minor) ? 1 : -1,
  )[0];
  if (top && BigInt(top.current_minor) > 0n) {
    items.push({
      id: "top-category",
      label: tr("最大支出 · %{name}", { name: top.name }),
      value: tr("%{v}（%{versus} %{v1}）", {
        v: displayMoneyLabel(money(top.current_minor, currency)),
        versus,
        v1: displayMoneyLabel(money(top.previous_minor, currency)),
      }),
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
  if (rise) {
    items.push({
      id: "rising-category",
      label: tr("增加最多 · %{name}", { name: rise.category.name }),
      value: `+${displayMoneyLabel(money(rise.change.toString(), currency))}`,
      onPress: breakdown,
    });
  }
  const peak = (health?.daily ?? [])
    .filter((day) => day.kcal !== null)
    .sort((a, b) => (b.kcal ?? 0) - (a.kcal ?? 0))[0];
  if (peak?.kcal) {
    items.push({
      id: "peak-intake",
      label: tr("摄入最高"),
      value: `${dayLabel(peak.day)} · ${kcal(peak.kcal)} kcal`,
      onPress: () => open("body"),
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

function Section(props: { title: string; children?: JSX.Element; trailing?: JSX.Element }) {
  return (
    <View style={{ gap: 6 }}>
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          minHeight: 32,
        }}
      >
        <DesignText variant="headline">{props.title}</DesignText>
        {props.trailing}
      </View>
      {props.children}
    </View>
  );
}

function LinkAction(props: { id: string; label: string; text: string; onPress: () => void }) {
  return (
    <Button
      testID={`extension-action-${props.id}`}
      accessibilityLabel={props.label}
      onPress={props.onPress}
      activeStyle={{ opacity: 0.65 }}
      hitSlop={8}
      style={{ minHeight: 32, justifyContent: "center", backgroundColor: "transparent" }}
    >
      <DesignText variant="callout" tone="accent">
        {props.text}
      </DesignText>
    </Button>
  );
}

function FactRow(props: Highlight & { first: boolean }) {
  const p = palette();
  const stacked = () => fontScale() > 1.25;
  return (
    <Button
      testID={`extension-action-highlight-${props.id}`}
      accessibilityLabel={`${props.label} · ${props.value}`}
      onPress={props.onPress}
      activeStyle={{ opacity: 0.65 }}
      style={{
        minHeight: 44,
        paddingVertical: 8,
        borderTopWidth: props.first ? 0 : 0.5,
        borderColor: p().line,
        flexDirection: stacked() ? "column" : "row",
        alignItems: stacked() ? "flex-start" : "center",
        gap: stacked() ? 2 : 12,
        backgroundColor: "transparent",
      }}
    >
      <View style={{ flex: stacked() ? undefined : 1, minWidth: 0 }}>
        <DesignText variant="body">{props.label}</DesignText>
      </View>
      <DesignText variant="callout" tone="muted">
        {props.value}
      </DesignText>
    </Button>
  );
}

function Highlights(props: { summary: Summary; open: Open }) {
  const items = computed(() => highlights(props.summary, props.open));
  return () =>
    items().length ? (
      <Section title={tr("本期要点")}>
        <View>
          {items().map((item, index) => (
            <FactRow {...item} first={index === 0} />
          ))}
        </View>
      </Section>
    ) : null;
}

function Journal(props: { summary: Summary; open: Open }) {
  const p = palette();
  const note = () => props.summary.notes?.items.at(-1);
  const events = () => props.summary.events?.items ?? [];
  return (
    <>
      {() =>
        props.summary.notes ? (
          <Section
            title={tr("笔记")}
            trailing={
              <LinkAction
                id="open-notes"
                label={note() ? tr("全部笔记") : tr("写下本期观察")}
                text={note() ? tr("全部 ›") : tr("写一条 ›")}
                onPress={() => props.open("notes")}
              />
            }
          >
            {note() ? (
              <View
                style={{ borderLeftWidth: 2, borderColor: p().accent, paddingLeft: 12, gap: 4 }}
              >
                <DesignText variant="body">{short(note()?.text ?? "", 120)}</DesignText>
                <DesignText variant="caption" tone="muted">
                  {dayLabel(note()?.day ?? "")}
                </DesignText>
              </View>
            ) : (
              <DesignText variant="subhead" tone="muted">
                {tr("一句话记下这一期的观察。")}
              </DesignText>
            )}
          </Section>
        ) : null
      }
      {() =>
        events().length ? (
          <Section
            title={tr("事件")}
            trailing={
              <LinkAction
                id="open-events"
                label={tr("全部事件")}
                text={tr("全部 ›")}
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
          </Section>
        ) : null
      }
    </>
  );
}

export function Overview(props: PageProps) {
  const selection = signal(props.selection);
  const summary = useQuery<Summary>(
    ID,
    () => props.scope,
    () => ({ type: "review-summary", selection: selection() }),
    () => props.active !== false,
    () => "review-overview",
  );
  return (
    <View style={{ gap: 20 }}>
      <Period
        overview
        selection={selection()}
        summary={summary.display()}
        pending={summary.previous()}
        updating={summary.loading()}
        onChange={selection.set}
      />
      <Resource {...summary}>
        {(value) => {
          const open: Open = (route, params) =>
            openPage(props.run, route, value().selection, params);
          return (
            <PageStack>
              <View style={{ gap: 28 }}>
                <ReadingOverview {...props} active={props.active} selection={value().selection} />
                <Metrics summary={value()} open={open} />
                <Highlights summary={value()} open={open} />
                <Journal summary={value()} open={open} />
                {props.contributions?.(value().selection)}
              </View>
            </PageStack>
          );
        }}
      </Resource>
    </View>
  );
}
