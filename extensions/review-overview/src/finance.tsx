import { FlowChart } from "naviwealth-sdk/assets/flow";
import { today, useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, palette } from "naviwealth-sdk/ui";
import { computed, effect, fontScale, signal, View } from "nsh";
import { chartMinor, flowAmount, money, short, signedMoney, span } from "./format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import {
  type Feature,
  type FinanceKind,
  monthBack,
  periodLabel,
  type Selection,
} from "./selection";
import { Action, Bars, Figure, Label, Pager, Panel, Resource, Row, Rows, Stack } from "./ui";

type Currency = NaviExtension.CurrencyCode;
type FinanceTarget = NaviExtension.ReviewFinanceTarget;
const PAGE_SIZE = 8;

function Budget(props: { summary: NaviExtension.ReviewSummary; open: () => void }) {
  return () => {
    const { finance, selection, current } = props.summary;
    if (!finance || finance.budget_minor === null) {
      return (
        <Panel
          title="月预算"
          trailing={<Action label="设置月预算" quiet id="open-budget" onPress={props.open} />}
        >
          <Label muted>尚未设置月预算。</Label>
        </Panel>
      );
    }
    const budget = BigInt(finance.budget_minor);
    const spent = BigInt(finance.spending.current_minor);
    const diff = budget - spent;
    const positive = spent < 0n ? 0n : spent;
    const pct = budget > 0n ? (positive * 100n + budget / 2n) / budget : 0n;
    const geometry =
      budget > 0n ? Number(positive > budget ? 10000n : (positive * 10000n) / budget) : 0;
    const elapsed = Number(current.to.slice(8, 10));
    const days = new Date(
      Date.UTC(Number(current.from.slice(0, 4)), Number(current.from.slice(5, 7)), 0),
    ).getUTCDate();
    const pace = (budget * BigInt(elapsed) + BigInt(Math.floor(days / 2))) / BigInt(days);
    return (
      <Panel
        title="月预算"
        trailing={<Action label="修改月预算" quiet id="open-budget" onPress={props.open} />}
      >
        <Figure value={money(finance.budget_minor, "CNY")} />
        <Bars items={[{ label: "预算使用", value: geometry, max: 10000, display: `${pct}%` }]} />
        {selection.back === 0 && (
          <Label small muted>
            第 {elapsed}/{days} 天 · 日历节奏参考 {money(pace.toString(), "CNY")}
          </Label>
        )}
        <Label>
          {diff < 0n ? "已超预算" : "预算剩余"}{" "}
          {money((diff < 0n ? -diff : diff).toString(), "CNY")}
        </Label>
      </Panel>
    );
  };
}

function NetWorth(props: {
  net: NaviExtension.ReviewNetWorth;
  breakdown: (kind: FinanceKind) => void;
  utility: (target: FinanceTarget) => void;
}) {
  return () => {
    const net = props.net;
    if (net.status !== "complete") {
      return (
        <Panel title="净资产变化（CNY）">
          <Label>
            {net.status === "missing-rates"
              ? `缺少汇率：${net.currencies.join("、")}`
              : net.status === "no-records"
                ? "没有足够的资产记录。"
                : "当前区间无法估值。"}
          </Label>
          {net.status === "missing-rates" &&
            net.currencies
              .filter((currency): currency is "USD" | "HKD" => currency !== "CNY")
              .map((currency) => (
                <Action
                  label={`查看 ${currency} 汇率`}
                  id={`open-fx-${currency.toLowerCase()}`}
                  onPress={() => props.utility({ type: "exchange-rate", currency })}
                />
              ))}
        </Panel>
      );
    }
    const c = net.contributions;
    const group = (rows: { title: string; minor: string; kind?: FinanceKind; id?: string }[]) => ({
      total: signedMoney(rows.reduce((sum, row) => sum + BigInt(row.minor), 0n).toString(), "CNY"),
      rows: rows.map((row) => ({
        title: row.title,
        value: signedMoney(row.minor, "CNY"),
        valueTone: (BigInt(row.minor) > 0n
          ? "positive"
          : BigInt(row.minor) < 0n
            ? "danger"
            : "muted") as "positive" | "danger" | "muted",
        id: row.id,
        onPress: row.kind
          ? () => {
              if (row.kind) {
                props.breakdown(row.kind);
              }
            }
          : undefined,
      })),
    });
    const economic = group([
      { title: "收入", minor: c.income_minor, kind: "income-records", id: "net-income-records" },
      {
        title: "支出",
        minor: c.spending_minor,
        kind: "spending-records",
        id: "open-spending-records",
      },
      { title: "投资收益", minor: c.investment_minor, kind: "investment", id: "open-investment" },
      { title: "汇率", minor: c.exchange_minor },
    ]);
    const bookkeeping = group([
      { title: "期初录入", minor: c.openings_minor, kind: "openings", id: "open-openings" },
      {
        title: "余额调整",
        minor: c.adjustments_minor,
        kind: "adjustments",
        id: "open-adjustments",
      },
    ]);
    return (
      <Panel title="净资产变化（CNY）">
        <Figure value={signedMoney(net.change_minor, "CNY")} large />
        <Label small muted>
          {money(net.start_minor, "CNY")} → {money(net.end_minor, "CNY")}
        </Label>
        <DesignText variant="subhead" tone="muted">
          经济变化 {economic.total}
        </DesignText>
        <Rows items={economic.rows} />
        <DesignText variant="subhead" tone="muted">
          账务调整 {bookkeeping.total}
        </DesignText>
        <Rows items={bookkeeping.rows} />
        <Label small muted>
          期初录入与余额调整是账务变化，不是投资收益。
        </Label>
        <Row
          title="查看净资产趋势"
          id="open-trend"
          onPress={() => props.utility({ type: "trend" })}
        />
      </Panel>
    );
  };
}

function CategoryFlow(props: {
  title: string;
  spending: boolean;
  flow: NaviExtension.ReviewFlow;
  currency: Currency;
  breakdown: (kind: FinanceKind) => void;
  utility: (target: FinanceTarget) => void;
}) {
  const flow = () => props.flow;
  const rows = computed(() => flow().categories.slice(0, 5));
  const p = palette();
  const values = computed(() =>
    rows().flatMap((row) => [chartMinor(row.current_minor), chartMinor(row.previous_minor)]),
  );
  const safe = () => values().every((value) => value !== null);
  const max = () => Math.max(1, ...values().map((value) => value ?? 0));
  return (
    <Panel title={props.title}>
      <Figure value={flowAmount(flow().current_minor, flow().current_records, props.currency)} />
      <Label small muted>
        前期 {flowAmount(flow().previous_minor, flow().previous_records, props.currency)} · 本期{" "}
        {flow().current_records} 笔 / 前期 {flow().previous_records} 笔
      </Label>
      {rows().map((row, index) => {
        const delta = BigInt(row.current_minor) - BigInt(row.previous_minor);
        const tone =
          delta === 0n
            ? "muted"
            : (props.spending ? delta < 0n : delta > 0n)
              ? "positive"
              : "caution";
        return (
          <View
            style={{
              borderTopWidth: index ? 0.5 : 0,
              borderColor: p().line,
              paddingVertical: 8,
              gap: 4,
            }}
          >
            <View
              style={{ flexDirection: "row", alignItems: "baseline", flexWrap: "wrap", gap: 8 }}
            >
              <View style={{ flex: 1, minWidth: 0 }}>
                <DesignText>{row.name}</DesignText>
              </View>
              <DesignText variant="callout">{money(row.current_minor, props.currency)}</DesignText>
              <DesignText variant="subhead" tone={tone}>
                {signedMoney(delta.toString(), props.currency)}
              </DesignText>
            </View>
            <View
              style={{
                flexDirection: fontScale() > 1.2 ? "column" : "row",
                alignItems: fontScale() > 1.2 ? "stretch" : "center",
                gap: 8,
              }}
            >
              {safe() && (
                <View
                  style={{ flex: 1, minHeight: 12, justifyContent: "center", position: "relative" }}
                  accessibilityLabel="本期长度，前期标记"
                >
                  <View style={{ height: 4, borderRadius: 2, backgroundColor: p().line }}>
                    <View
                      style={{
                        height: 4,
                        borderRadius: 2,
                        width: `${((values()[index * 2] ?? 0) / max()) * 100}%`,
                        backgroundColor: p().ink,
                      }}
                    />
                  </View>
                  <View
                    style={{
                      position: "absolute",
                      height: 10,
                      width: 1,
                      left: `${((values()[index * 2 + 1] ?? 0) / max()) * 100}%`,
                      backgroundColor: p().muted,
                    }}
                  />
                </View>
              )}
              <Label small muted>
                前期 {money(row.previous_minor, props.currency)}
              </Label>
            </View>
          </View>
        );
      })}
      {rows().length > 0 && safe() && (
        <Label small muted>
          实线：本期 · 竖线：前期
        </Label>
      )}
      {rows().some(
        (row) => row.current_minor.startsWith("-") || row.previous_minor.startsWith("-"),
      ) && (
        <Label small muted>
          条形长度表示绝对值；负号保留退款或冲回净额。
        </Label>
      )}
      {!safe() && (
        <Label small muted>
          金额超出图形精确范围，以上保留完整金额。
        </Label>
      )}
      {rows().length > 0 && (
        <Label small muted>
          这里显示分类净额；全部分类区分无记录与记录净额为零。
        </Label>
      )}
      <Row
        title={props.spending ? "查看全部支出分类" : "查看全部收入分类"}
        subtitle={
          flow().category_count > rows().length
            ? `已列 ${rows().length} / ${flow().category_count} 类`
            : undefined
        }
        id={props.spending ? "open-spending-categories" : "open-income-categories"}
        onPress={() =>
          props.breakdown(props.spending ? "spending-categories" : "income-categories")
        }
      />
      {props.spending ? (
        flow().current_records > 0 && (
          <Row
            title="查看本期支出记录"
            id="open-spending"
            onPress={() => props.utility({ type: "spending" })}
          />
        )
      ) : (
        <Row
          title="查看普通收入记录"
          id="open-income-records"
          onPress={() => props.breakdown("income-records")}
        />
      )}
    </Panel>
  );
}

function CashFlow(props: {
  summary: NaviExtension.ReviewSummary;
  today: string;
  onSelection: (selection: Selection) => void;
  breakdown: (kind: FinanceKind) => void;
}) {
  const focus = signal<string | null>(null);
  const summary = () => props.summary;
  const flow = () => summary().finance?.cash_flow ?? null;
  const currency = () => summary().selection.currency;
  const monthly = () => summary().selection.period === "month";
  const complete = () => flow()?.status === "complete";
  // Focus is local to a period. A changed period must not accidentally
  // inspect another category at the same index.
  const period = computed(() => JSON.stringify(summary().selection));
  effect(() => {
    period();
    focus.set(null);
  });
  const model = computed(() => {
    const flow = summary().finance?.cash_flow;
    if (flow?.status !== "complete") {
      return null;
    }
    const currency = summary().selection.currency;
    const sources = [...flow.sources],
      uses = [...flow.uses];
    if (flow.drawn_minor !== "0") {
      sources.push({ label: "动用结余", minor: flow.drawn_minor, count: 1 });
    }
    if (flow.buys_minor !== "0") {
      uses.push({ label: "买入持仓", minor: flow.buys_minor, count: 1 });
    }
    if (flow.kept_minor !== "0") {
      uses.push({ label: "留存", minor: flow.kept_minor, count: 1 });
    }
    const total = chartMinor(flow.total_minor);
    const sourceRows = sources.map((row) => ({
      title: row.label,
      value: money(row.minor, currency),
      sub: row.count > 1 ? `${row.count} 类归并` : undefined,
    }));
    const useRows = uses.map((row) => ({
      title: row.label,
      value: money(row.minor, currency),
      sub: row.count > 1 ? `${row.count} 类归并` : undefined,
    }));
    // All labels are exact integral minor units; geometry is available only for
    // bounded values. The middle node represents pooled monthly funds, not a
    // claim that one particular receipt financed a particular purchase.
    const geometry =
      total !== null && total > 0
        ? {
            columns: [
              sources.map((row, i) => ({
                key: `source-${i}`,
                label: row.label,
                value: Number(row.minor),
                color: i,
              })),
              [{ key: "month", label: "本月", value: total, color: 0 }],
              uses.map((row, i) => ({
                key: `use-${i}`,
                label: row.label,
                value: Number(row.minor),
                color: i,
              })),
            ],
            links: [
              ...sources.map((row, i) => ({
                from: `source-${i}`,
                to: "month",
                value: Number(row.minor),
              })),
              ...uses.map((row, i) => ({
                from: "month",
                to: `use-${i}`,
                value: Number(row.minor),
              })),
            ],
          }
        : null;
    return { flow, geometry, sourceRows, useRows };
  });
  // These accessors are evaluated by the mounted branch only while the model
  // exists. Do not substitute zero amounts for a missing financial result.
  const currentModel = () => model() as NonNullable<ReturnType<typeof model>>;
  const geometry = () => model()?.geometry;
  const chart = () => geometry() as NonNullable<ReturnType<typeof geometry>>;
  const chosen = () =>
    geometry()
      ?.columns.flat()
      .find((row) => row.key === focus());
  function select(key: string) {
    focus.set(key === "month" || key === focus() ? null : key);
  }
  return (
    <Panel title="资金流向">
      <If when={!monthly()}>
        <Label>按所选周结束日期所在的月份查看资金流。</Label>
        <Action
          label="查看本周所属月份资金流"
          id="show-month-flow"
          onPress={() =>
            props.onSelection({
              ...summary().selection,
              period: "month",
              back: monthBack(props.today, summary().current.to),
            })
          }
        />
      </If>
      <If when={monthly() && !complete()}>
        <Label>
          {flow()?.status === "empty"
            ? "本月没有可归入资金流向的收支或买入。"
            : "本月资金流向暂不可用。"}
        </Label>
      </If>
      <If when={monthly() && complete()}>
        <Figure value={money(currentModel().flow.total_minor, currency())} caption="资金流向总额" />
        <Label small muted>
          收入 {money(currentModel().flow.source_minor, currency())} · 动用结余{" "}
          {money(currentModel().flow.drawn_minor, currency())}
        </Label>
        <If when={!!geometry()}>
          <FlowChart
            label="本月资金流向"
            currency={currency()}
            columns={chart().columns.map((column) =>
              column.map((node) => ({
                ...node,
                dimmed: focus() !== null && node.key !== "month" && node.key !== focus(),
              })),
            )}
            links={chart().links}
            onNodePress={select}
            onLinkPress={(link) => select(link.from === "month" ? link.to : link.from)}
          />
          {chosen() ? (
            <Stack gap={2}>
              <Row
                title={chosen()?.label ?? ""}
                value={money((chosen()?.value ?? 0).toString(), currency())}
                id="flow-reset"
                onPress={() => focus.set(null)}
                subtitle="已聚焦 · 点此恢复全部流向"
              />
              {focus()?.startsWith("source-") && chosen()?.label !== "动用结余" && (
                <Row
                  title="查看本期普通收入记录"
                  id="flow-income-records"
                  onPress={() => props.breakdown("income-records")}
                />
              )}
              {focus()?.startsWith("use-") &&
                chosen()?.label !== "留存" &&
                chosen()?.label !== "买入持仓" && (
                  <Row
                    title="查看本期支出分类"
                    id="flow-spending-categories"
                    onPress={() => props.breakdown("spending-categories")}
                  />
                )}
            </Stack>
          ) : (
            <Label small muted>
              点选节点或流向查看金额；资金在本月汇集后分配。
            </Label>
          )}
        </If>
        <If when={!geometry()}>
          <Label>金额超出图形精确范围，以下保留完整金额。</Label>
          <Label>来源（{currentModel().flow.source_count} 个分类）</Label>
          <Rows items={currentModel().sourceRows} />
          <Label>用途（{currentModel().flow.use_count} 个分类）</Label>
          <Rows items={currentModel().useRows} />
        </If>
        <Label small muted>
          来自已确认的收支及持仓买入，转账不计入。归并项包含其全部金额。
        </Label>
      </If>
    </Panel>
  );
}

export function FinancePage(props: PageProps) {
  const selection = signal(props.selection);
  const day = signal("");
  void today()
    .then(day.set)
    .catch(() => {});
  const query = useQuery<NaviExtension.ReviewSummary>(
    ID,
    () => props.scope,
    () => ({ type: "review-summary", selection: selection() }),
    () => props.active !== false,
    () => "review-finance",
  );
  const breakdown = (kind: FinanceKind) => {
    const result = query.display();
    if (result) {
      openPage(props.run, "finance-breakdown", result.selection, { kind });
    }
  };
  const utility = (target: FinanceTarget) => {
    const result = query.display();
    if (result) {
      props.run({ type: "open-review-finance", selection: result.selection, target });
    }
  };
  return (
    <Stack>
      <Period
        currencies
        selection={selection()}
        summary={query.display()}
        pending={query.previous()}
        updating={query.loading()}
        onChange={selection.set}
      />
      <Resource {...query}>
        {(summary) => {
          const finance = () => summary().finance;
          const report = () => finance() as NaviExtension.ReviewFinance;
          return (
            <Stack>
              <If when={!finance()}>
                <Label>当前没有获得财务汇总。</Label>
              </If>
              <If when={!!finance()}>
                <Label small muted>
                  对比期间：{span(summary().previous)}
                </Label>
                <CategoryFlow
                  title="已记录支出"
                  spending
                  flow={report().spending}
                  currency={summary().selection.currency}
                  breakdown={breakdown}
                  utility={utility}
                />
                {summary().selection.period === "month" &&
                  summary().selection.currency === "CNY" && (
                    <Budget summary={summary()} open={() => utility({ type: "budget" })} />
                  )}
                <CategoryFlow
                  title="已记录收入"
                  spending={false}
                  flow={report().income}
                  currency={summary().selection.currency}
                  breakdown={breakdown}
                  utility={utility}
                />
                {day() && (
                  <CashFlow
                    summary={summary()}
                    today={day()}
                    onSelection={selection.set}
                    breakdown={breakdown}
                  />
                )}
                <NetWorth net={report().net_worth} breakdown={breakdown} utility={utility} />
              </If>
            </Stack>
          );
        }}
      </Resource>
    </Stack>
  );
}

const LABELS: Record<FinanceKind, string> = {
  "spending-categories": "支出分类",
  "income-categories": "收入分类",
  investment: "投资收益明细",
  openings: "期初录入明细",
  adjustments: "余额调整明细",
  "income-records": "收入记录",
  "spending-records": "支出记录",
};
const STATUS = {
  "no-records": "所选期间没有相应记录。",
  "missing-rates": "缺少汇率，无法计算完整分解。返回财务详情查看汇率入口。",
  unavailable: "当前区间暂无法计算这项分解。",
  complete: "所选期间没有相应记录。",
};

function BreakdownRows(
  props: PageProps & {
    result: NaviExtension.ReviewFinanceDetail;
    onOffset: (offset: number) => void;
  },
) {
  const result = () => props.result;
  const page = () => result().page;
  const kind = () => result().kind;
  const selection = () => result().selection;
  const rowAction = (row: NaviExtension.ReviewFinanceDetailRow): (() => void) | undefined => {
    const currentKind = kind();
    if (row.type === "category" && currentKind === "spending-categories" && row.current_present) {
      return () =>
        props.run({ type: "open-review-category", selection: selection(), category: row.account });
    }
    if (row.type === "holding" && row.id !== null) {
      const id = row.id;
      return () =>
        props.run({
          type: "open-review-finance",
          selection: selection(),
          target: { type: "holding", id },
        });
    }
    if (
      row.type === "transaction" &&
      (currentKind === "income-records" ||
        currentKind === "spending-records" ||
        currentKind === "openings" ||
        currentKind === "adjustments")
    ) {
      return () =>
        props.run({
          type: "open-review-finance",
          selection: selection(),
          target: {
            type: "transaction",
            kind: currentKind,
            id: row.id,
            day: row.day,
            currency: row.currency,
          },
        });
    }
    return undefined;
  };
  return (
    <Panel title={LABELS[kind()]}>
      <Label>
        {periodLabel(selection())} · {span(result().current)}
      </Label>
      {kind() === "spending-categories" || kind() === "income-categories" ? (
        <Stack gap={4}>
          <Label small muted>
            金额币种 {selection().currency} · 对比期间 {span(result().previous)}
          </Label>
          <Label small muted>
            — 表示该期没有记录；0.00 是实际记录净额为零。
          </Label>
        </Stack>
      ) : (
        <Label small muted>
          {kind() === "income-records"
            ? "各原币种普通收入记录（不含投资）；不是折算为 CNY 的净资产贡献。"
            : kind() === "spending-records"
              ? "各原币种普通支出记录（不含投资）；不是折算为 CNY 的净资产贡献。"
              : "净资产贡献 · CNY 折算金额。"}
        </Label>
      )}
      {result().status !== "complete" || page().items.length === 0 ? (
        <Label>{STATUS[result().status]}</Label>
      ) : (
        <Stack>
          {page().items.map((row, i) => {
            const onPress = rowAction(row);
            const details =
              row.type === "category"
                ? {
                    title: row.name,
                    value: row.current_present
                      ? money(row.current_minor, selection().currency)
                      : "—",
                    subtitle: `前期 ${row.previous_present ? money(row.previous_minor, selection().currency) : "—"}`,
                    id: `category-spend-${i}`,
                    actionLabel: `查看分类 · ${short(row.name, 52)}`,
                  }
                : row.type === "holding"
                  ? {
                      title: row.name,
                      value: signedMoney(row.minor, "CNY"),
                      subtitle: row.id === null ? "没有可打开的持仓对象" : undefined,
                      id: `open-holding-${i}`,
                      actionLabel: `查看持仓 · ${short(row.name, 52)}`,
                    }
                  : {
                      title: row.title,
                      value: signedMoney(row.minor, row.currency),
                      subtitle: row.day,
                      id: `open-transaction-${i}`,
                      actionLabel: `查看记录 · ${short(row.title, 46)}`,
                    };
            return (
              <Row
                title={details.title}
                value={details.value}
                subtitle={details.subtitle}
                id={onPress ? details.id : undefined}
                onPress={onPress}
                accessibilityLabel={onPress ? details.actionLabel : undefined}
              />
            );
          })}
          <Pager
            offset={page().offset}
            count={page().items.length}
            limit={page().limit}
            total={page().total}
            noun="项"
            id="finance"
            onChange={props.onOffset}
          />
        </Stack>
      )}
    </Panel>
  );
}

export function FinanceBreakdownPage(
  props: PageProps & { feature: Extract<Feature, { route: "finance-breakdown" }> },
) {
  const offset = signal(0);
  const query = useQuery<NaviExtension.ReviewFinanceDetail>(
    ID,
    () => props.scope,
    () => ({
      type: "review-finance-detail",
      selection: props.feature.selection,
      kind: props.feature.kind,
      page: { offset: offset(), limit: PAGE_SIZE },
    }),
    () => props.active !== false,
    () => "finance-breakdown",
  );
  effect(() => {
    const page = query.data()?.page;
    if (page && !query.loading() && page.offset > 0 && page.offset >= page.total) {
      offset.set(Math.max(0, Math.floor((page.total - 1) / PAGE_SIZE) * PAGE_SIZE));
    }
  });
  return (
    <Resource {...query}>
      {(result) => (
        <BreakdownRows
          {...props}
          result={result()}
          onOffset={(next) => {
            if (!query.previous()) {
              offset.set(next);
            }
          }}
        />
      )}
    </Resource>
  );
}
