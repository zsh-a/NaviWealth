import { displayMoneyLabel } from "naviwealth-sdk/assets/money";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignIcon, Hairline, Metric } from "naviwealth-sdk/ui";
import { computed, fontScale, signal, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { eventAmount } from "./event-format";
import { flowAmount, short, signedMoney, weight } from "./format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { ReadingOverview } from "./reading";
import { PageStack, Panel, Resource, Rows, Segments } from "./ui";

function Figures(props: {
  summary: NaviExtension.ReviewSummary;
  open: (route: string) => void;
  setCurrency: (currency: NaviExtension.ReviewSelection["currency"]) => void;
}) {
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
  const budgetCaption = () => {
    const finance = props.summary.finance;
    if (!finance?.budget_minor || BigInt(finance.budget_minor) <= 0n) {
      return undefined;
    }
    const budget = BigInt(finance.budget_minor);
    const total = BigInt(finance.spending.current_minor);
    const used = total > 0n ? (total * 100n + budget / 2n) / budget : 0n;
    return `预算 ${used}%`;
  };
  // A 2×2 figure grid gives the four review metrics a clear typographic anchor
  // on phones; narrow widths, large accessibility scales, or long exact amounts
  // fall back to a single column instead of clipping.
  const columns = computed(() => {
    const width = windowSize().width - 40;
    const scale = fontScale();
    if (
      scale > 1.25 ||
      width < 260 ||
      values().some((item) => [...item.value].length * 10.5 * scale > (width - 16) / 2 - 20)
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
                  <Button
                    testID={`extension-action-${item().id === "spending" ? "open-finance" : item().id === "weight" ? "open-body" : `open-${item().id}`}`}
                    accessibilityLabel={`${item().label} · ${item().value} · 查看明细`}
                    disabled={index < 2 ? !props.summary.finance : !props.summary.health}
                    onPress={() => props.open(index < 2 ? "finance" : "body")}
                    activeStyle={{ opacity: 0.7 }}
                    style={{
                      flex: 1,
                      minWidth: 0,
                      flexDirection: "row",
                      alignItems: "flex-start",
                      gap: 4,
                      backgroundColor: "transparent",
                      minHeight: 48,
                    }}
                  >
                    <Metric
                      label={item().label}
                      value={item().value}
                      scale="tile"
                      caption={item().id === "spending" ? budgetCaption() : undefined}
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
                    {(index < 2 ? props.summary.finance : props.summary.health) && (
                      <DesignIcon icon="chevron" size={14} tone="muted" />
                    )}
                  </Button>
                );
              })}
            </View>
            {row === Math.ceil(2 / columns()) - 1 && props.summary.finance && (
              <Segments
                label="金额币种"
                alignment="start"
                selected={props.summary.selection.currency}
                options={(["CNY", "HKD", "USD"] as const).map((value) => ({ value, label: value }))}
                onChange={props.setCurrency}
              />
            )}
          </View>
        ))
      }
    </View>
  );
}

function Topics(props: { summary: NaviExtension.ReviewSummary; open: (route: string) => void }) {
  const rows = computed(() => {
    const { events, notes } = props.summary;
    const rows: { title: string; sub: string; id: string; onPress: () => void }[] = [];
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
        selection={selection()}
        summary={summary.display()}
        pending={summary.previous()}
        updating={summary.loading()}
        onChange={selection.set}
      />
      <Resource {...summary}>
        {(value) => (
          <PageStack>
            <Figures
              summary={value()}
              open={(route) => openPage(props.run, route, value().selection)}
              setCurrency={(currency) => selection.set({ ...selection(), currency })}
            />
            <ReadingOverview {...props} active={props.active} selection={value().selection} />
            <Topics
              summary={value()}
              open={(route) => openPage(props.run, route, value().selection)}
            />
            {props.contributions?.(value().selection)}
          </PageStack>
        )}
      </Resource>
    </PageStack>
  );
}
