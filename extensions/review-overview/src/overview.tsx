import { displayMoneyLabel } from "naviwealth-sdk/assets/money";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Hairline, Metric } from "naviwealth-sdk/ui";
import { computed, fontScale, signal, View, windowSize } from "nsh";
import { eventAmount } from "./event-format";
import { flowAmount, measured, short, signedMoney, weight } from "./format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { ReadingOverview } from "./reading";
import { PageStack, Panel, Resource, Rows } from "./ui";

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
        label: "净资产变化",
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
  // A 2×2 figure grid gives the four review metrics a clear typographic anchor
  // on phones; narrow widths, large accessibility scales, or long exact amounts
  // fall back to a single column instead of clipping.
  const columns = computed(() => {
    const width = windowSize().width - 40;
    const scale = fontScale();
    if (
      scale > 1.25 ||
      width < 260 ||
      values().some((item) => [...item.value].length * 10.5 * scale > (width - 16) / 2)
    ) {
      return 1;
    }
    return 2;
  });
  return (
    <View style={{ gap: 0 }}>
      {() =>
        Array.from({ length: Math.ceil(4 / columns()) }, (_, row) => (
          <View style={{ gap: 0 }}>
            {row > 0 && <Hairline />}
            <View
              style={{
                flexDirection: "row",
                alignItems: "flex-start",
                gap: 16,
                paddingVertical: 12,
              }}
            >
              {Array.from({ length: columns() }, (_, i) => {
                const index = row * columns() + i;
                const item = () => values()[index];
                return (
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <Metric
                      label={item().label}
                      value={item().value}
                      scale="tile"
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
          </View>
        ))
      }
    </View>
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
    const rows: { title: string; sub: string; id: string; onPress: () => void }[] = [];
    if (finance) {
      rows.push({
        title: "财务",
        sub: financeSummary(finance, selection),
        id: "open-finance",
        onPress: () => props.open("finance"),
      });
    }
    if (health) {
      rows.push({
        title: "身体",
        sub: bodySummary(health),
        id: "open-body",
        onPress: () => props.open("body"),
      });
    }
    if (events) {
      rows.push({
        title: "事件",
        sub: events.items.length
          ? short(
              events.items
                .slice(0, 2)
                .map((item) => `${item.name} ${eventAmount(item.current, item.unit)}`)
                .join(" · "),
              150,
            )
          : "本期没有事件记录",
        id: "open-events",
        onPress: () => props.open("events"),
      });
    }
    if (notes) {
      rows.push({
        title: "笔记",
        sub: notes.items.length
          ? short(notes.items[notes.items.length - 1].text, 140)
          : "写下本期观察",
        id: "open-notes",
        onPress: () => props.open("notes"),
      });
    }
    return rows;
  });
  return (
    <If when={rows().length > 0}>
      <Panel title="本期明细">
        <Rows items={rows()} />
      </Panel>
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
    <PageStack>
      <Period
        overview
        currencies
        selection={selection()}
        summary={summary.display()}
        pending={summary.previous()}
        updating={summary.loading()}
        onChange={selection.set}
      />
      <Resource {...summary}>
        {(value) => (
          <PageStack>
            <Figures summary={value()} />
            <Topics
              summary={value()}
              open={(route) => openPage(props.run, route, value().selection)}
            />
            {props.contributions?.(value().selection)}
          </PageStack>
        )}
      </Resource>
      <ReadingOverview
        {...props}
        active={props.active}
        selection={summary.display()?.selection ?? selection()}
      />
    </PageStack>
  );
}
