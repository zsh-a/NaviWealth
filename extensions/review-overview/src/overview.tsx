import { displayMoneyLabel } from "naviwealth-sdk/assets/money";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline, Metric } from "naviwealth-sdk/ui";
import { computed, fontScale, signal, View, windowSize } from "nsh";
import { eventAmount } from "./event-format";
import { flowAmount, measured, short, signedMoney, weight } from "./format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period, PeriodControls } from "./period";
import { ReadingOverview } from "./reading";
import { Resource, Row, Stack } from "./ui";

function Figures(props: { summary: NaviExtension.ReviewSummary }) {
  const change = computed(() => {
    const worth = props.summary.finance?.net_worth;
    return worth?.status === "complete" ? worth.change_minor : null;
  });
  const values = computed(() => {
    const { finance, health, selection } = props.summary;
    const delta = change();
    return [
      {
        id: "spending",
        label: "支出",
        value: finance
          ? displayMoneyLabel(
              flowAmount(
                finance.spending.current_minor,
                finance.spending.current_records,
                selection.currency,
              ),
            )
          : "—",
      },
      {
        id: "net-worth",
        label: "净资产",
        value: delta === null ? "—" : displayMoneyLabel(signedMoney(delta, "CNY")),
      },
      { id: "weight", label: "体重", value: weight(health?.current.weight_change_kg ?? null) },
      {
        id: "intake",
        label: "日均 kcal",
        value: health?.current.average
          ? health.current.average.kcal.toFixed(0).replace(/\B(?=(\d{3})+(?!\d))/g, ",")
          : "—",
      },
    ];
  });
  // Four independent values fit an ordinary phone; a longer exact amount or
  // accessibility font scale chooses two columns rather than clipping or
  // silently shortening monetary values. A very narrow viewport stacks.
  const columns = computed(() => {
    const width = windowSize().width - 40;
    const scale = fontScale();
    if (
      width < 240 ||
      values().some((item) => [...item.value].length * 8 * scale > (width - 12) / 2)
    ) {
      return 1;
    }
    if (
      scale > 1.2 ||
      width < 300 ||
      values().some((item) => [...item.value].length * 7.6 * scale > (width - 24) / 4)
    ) {
      return 2;
    }
    return 4;
  });
  return (
    <Stack gap={10}>
      {() =>
        Array.from({ length: Math.ceil(4 / columns()) }, (_, row) => (
          <View style={{ flexDirection: "row", alignItems: "flex-start", gap: 8 }}>
            {Array.from({ length: columns() }, (_, i) => {
              const index = row * columns() + i;
              const item = () => values()[index];
              return (
                <View style={{ flex: 1, minWidth: 0 }}>
                  <Metric
                    label={item().label}
                    value={item().value}
                    labelAfter
                    scale="compact"
                    tone={
                      item().id === "net-worth" && change() !== null
                        ? BigInt(change() ?? "0") > 0n
                          ? "positive"
                          : BigInt(change() ?? "0") < 0n
                            ? "danger"
                            : "ink"
                        : "ink"
                    }
                    testID={`review-metric-${item().id}`}
                  />
                </View>
              );
            })}
          </View>
        ))
      }
    </Stack>
  );
}

function financeSummary(
  finance: NaviExtension.ReviewFinance,
  selection: NaviExtension.ReviewSelection,
): string {
  if (!finance.spending.current_records) {
    return "本期没有支出记录";
  }
  const spending = `支出 ${displayMoneyLabel(flowAmount(finance.spending.current_minor, finance.spending.current_records, selection.currency))}`;
  if (finance.budget_minor !== null && BigInt(finance.budget_minor) > 0n) {
    const budget = BigInt(finance.budget_minor);
    const total = BigInt(finance.spending.current_minor);
    const used = total > 0n ? (total * 100n + budget / 2n) / budget : 0n;
    return `${spending} · 预算 ${used}%`;
  }
  return spending;
}

function bodySummary(health: NaviExtension.ReviewHealth): string {
  const stats = health.current;
  const observations = [
    stats.weight_change_kg !== null ? `体重 ${weight(stats.weight_change_kg)}` : null,
    stats.average ? `日均 ${measured(stats.average.kcal, "kcal")}` : null,
  ].filter(Boolean);
  return observations.length ? observations.join(" · ") : "本期暂无体重变化或摄入汇总";
}

function Topics(props: { summary: NaviExtension.ReviewSummary; open: (route: string) => void }) {
  const rows = computed(() => {
    const { finance, health, events, notes, selection } = props.summary;
    const rows: { title: string; subtitle: string; route: string }[] = [];
    if (finance) {
      rows.push({ title: "财务", subtitle: financeSummary(finance, selection), route: "finance" });
    }
    if (health) {
      rows.push({ title: "身体", subtitle: bodySummary(health), route: "body" });
    }
    if (events) {
      rows.push({
        title: "事件",
        subtitle: events.items.length
          ? short(
              events.items
                .slice(0, 2)
                .map((item) => `${item.name} ${eventAmount(item.current, item.unit)}`)
                .join(" · "),
              150,
            )
          : "本期没有事件记录",
        route: "events",
      });
    }
    if (notes) {
      rows.push({
        title: "笔记",
        subtitle: notes.items.length
          ? short(notes.items[notes.items.length - 1].text, 140)
          : "写下本期观察",
        route: "notes",
      });
    }
    return rows;
  });
  return (
    <If when={rows().length > 0}>
      <Stack gap={8}>
        <Hairline />
        <DesignText variant="headline">本期明细</DesignText>
        <Stack gap={0}>
          {rows().map((row, index) => (
            <View style={{ gap: 0 }}>
              {index > 0 && <Hairline />}
              <Row
                title={row.title}
                subtitle={row.subtitle}
                id={`open-${row.route}`}
                onPress={() => props.open(row.route)}
              />
            </View>
          ))}
        </Stack>
      </Stack>
    </If>
  );
}

export function Overview(props: PageProps) {
  const selection = signal(props.selection);
  const summary = useQuery<NaviExtension.ReviewSummary>(
    ID,
    () => props.scope,
    () => ({ type: "review-summary", selection: selection() }),
    () => props.active !== false,
    () => "review-overview",
  );
  return (
    <Stack gap={16}>
      <Period
        overview
        selection={selection()}
        summary={summary.display()}
        pending={summary.previous()}
        updating={summary.loading()}
        onChange={selection.set}
      />
      <Resource {...summary}>
        {(value) => (
          <Stack gap={16}>
            <Figures summary={value()} />
            <Topics
              summary={value()}
              open={(route) => openPage(props.run, route, value().selection)}
            />
            {props.contributions?.(value().selection)}
          </Stack>
        )}
      </Resource>
      <ReadingOverview
        {...props}
        active={props.active}
        selection={summary.display()?.selection ?? selection()}
      />
      <PeriodControls currencies selection={selection()} onChange={selection.set} />
    </Stack>
  );
}
