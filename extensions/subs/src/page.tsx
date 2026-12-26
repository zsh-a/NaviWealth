import { NativePages } from "naviwealth/native";
import { HistoryDisclosure } from "naviwealth-sdk/assets/ui";
import { command } from "naviwealth-sdk/commands";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilRange } from "naviwealth-sdk/format";
import { useInfiniteQuery, useQuery } from "naviwealth-sdk/queries";
import { type NativePageProps, section } from "naviwealth-sdk/runtime";
import {
  type NativeData,
  setPreference,
  useExtensionData,
  usePreference,
} from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  DesignIcon,
  DesignText,
  FocusBand,
  Hairline,
  Heatmap,
  InfoRow,
  Metric,
  Note,
  PillSwitch,
  SettingsGroup,
  Tabs,
  useLoadingHint,
} from "naviwealth-sdk/ui";
import { computed, Loading, type Signal, signal, View } from "nsh";
import { accountName, billDate, cadence, type Draft, Editor } from "./editor";
import { tr, yuan } from "./i18n";
import {
  type Bill,
  cashFlow,
  dayNumber,
  type FundingAccount,
  publishPlans,
  reminderBills,
  reminderKey,
  sharing,
  snapshot,
} from "./model";

export { assistantTool, readFacts } from "./assistant-tool";
export { importCommitted as onImportCommitted } from "./import-hook";

const leadOptions = [
  { value: "d1", label: tr("1 天"), days: 1 },
  { value: "d3", label: tr("3 天"), days: 3 },
  { value: "d7", label: tr("7 天"), days: 7 },
] as const;
type LeadChoice = (typeof leadOptions)[number]["value"];

function leadChoice(stored: NaviExtension.Json): LeadChoice | null {
  if (stored === null) {
    return "d3";
  }
  return stored === "d1" || stored === "d3" || stored === "d7" ? stored : null;
}

/** Dismissals remain in the host; this projection only computes current candidates. */
export function readSuggestions(
  data: NativeData,
): NaviExtension.Suggestion[] | NaviExtension.CashPublication {
  const lead =
    leadOptions.find((option) => option.value === leadChoice(data.storage.leadDays ?? null))
      ?.days ?? 3;
  const active = snapshot(data).active;
  const accounts = (data.funding ?? []).map((a) => ({
    ...a,
    kind: "asset" as const,
    archived: false,
  }));
  // Include the seventh day ahead, in addition to today.
  // When shared, only the native projection can see all debits. Never
  // announce an isolated gap that may be covered by another source.
  const flow = cashFlow(active, data.today, 7, sharing(data) ? [] : accounts);
  const covered = new Set<string>();
  const alerts: NaviExtension.Suggestion[] = [];
  for (const [account, { day, gap, bills }] of flow.shortages) {
    if (dayNumber(day) - dayNumber(data.today) > lead) {
      continue;
    }
    for (const bill of bills) {
      covered.add(bill.key);
    }
    const name = bills.length === 1 ? bills[0].name : tr("%{n} 笔扣款", { n: bills.length });
    alerts.push({
      route: "payment-reminder",
      key: reminderKey(day, account, bills, true),
      covers: bills.map((b) => reminderKey(day, account, [b], false)),
      title: tr("%{name} · 预计缺 %{gap}", { name, gap: yuan(gap) }),
      subtitle: `${accountName(account)} · ${billDate(day, data.today)}`,
    });
  }
  const due = active
    .filter((item) => !covered.has(item.key))
    .map((item) => ({ ...item, days: dayNumber(item.due) - dayNumber(data.today) }))
    .filter((item) => item.days >= 0 && item.days <= lead)
    .sort((a, b) => a.days - b.days)
    .slice(0, 12)
    .map((item) => ({
      route: "payment-reminder",
      key: reminderKey(item.due, item.account, [item], false),
      title:
        item.kind === "income"
          ? tr("%{name} 预计到账", { name: item.name })
          : item.kind === "repayment"
            ? tr("%{name} 预计还款", { name: item.name })
            : item.days === 0
              ? tr("%{name} 预计今天扣款", { name: item.name })
              : tr("%{name} 预计 %{days} 天后扣款", { name: item.name, days: item.days }),
      subtitle: `${yuan(item.minor)} · ${billDate(item.due, data.today)}`,
    }));
  if (sharing(data)) {
    return { suggestions: due, lead_days: lead, plans: publishPlans(active, data.today) };
  }
  return [...alerts, ...due].slice(0, 12);
}

function LeadControl(props: NativePageProps) {
  const source = usePreference(props.extension, () => props.scope, "leadDays");
  const pending = signal(false);
  const error = signal<string | null>(null);
  const choice = () => leadChoice(source.data() ?? null);

  function choose(value: LeadChoice) {
    if (pending() || props.active === false || value === choice()) {
      return;
    }
    const current = source.data();
    if (current === undefined) {
      return;
    }
    pending.set(true);
    error.set(null);
    void setPreference(props.extension, props.scope, "leadDays", value, current)
      .catch((problem: unknown) => error.set(String(problem)))
      .finally(() => pending.set(false));
  }

  return (
    <View testID="extension-control-leadDays" style={{ gap: 6 }}>
      <DesignText variant="headline">{tr("提前提醒")}</DesignText>
      {choice() === null && <Note error>{tr("保存的提前提醒设置无效，请重新选择。")}</Note>}
      {source.error() && <Note error>{source.error()}</Note>}
      <Tabs
        label={tr("提前提醒")}
        options={leadOptions.map((option) => ({
          ...option,
          disabled: pending() || props.active === false,
        }))}
        selected={choice() ?? "d3"}
        onChange={choose}
      />
      <Note>{tr("打开应用时提醒即将到期的扣款。")}</Note>
      {error() && <Note error>{error()}</Note>}
    </View>
  );
}

function OpenPlans(props: { extension: string; label: string; subtitle?: string; value?: string }) {
  const error = signal<string | null>(null);
  return (
    <View style={{ gap: 4 }}>
      <ActionRow
        id="subscription-page"
        label={props.label}
        subtitle={props.subtitle}
        value={props.value}
        accessibilityLabel={[props.label, props.subtitle, props.value, tr("查看固定支出")]
          .filter(Boolean)
          .join(" · ")}
        run={() => {
          error.set(null);
          void NativePages.openExtension(props.extension).catch((problem: unknown) =>
            error.set(String(problem)),
          );
        }}
      />
      {error() && <Note error>{error()}</Note>}
    </View>
  );
}

function detail(b: Bill, scoped = false) {
  const status =
    b.status === "overlap"
      ? tr("商户计划重叠")
      : b.status === "candidate"
        ? tr("待确认")
        : b.status === "overdue"
          ? tr("已过期")
          : b.status === "changed"
            ? tr("金额变化")
            : b.status === "paused"
              ? tr("已暂停")
              : b.status === "ignored"
                ? tr("已忽略")
                : "";
  return [
    status,
    b.kind === "income"
      ? tr("收入")
      : b.kind === "repayment"
        ? tr("信用卡还款")
        : b.reserve
          ? tr("从预算预留")
          : "",
    cadence(b.cycle),
    !scoped && b.account ? accountName(b.account) : "",
  ]
    .filter(Boolean)
    .join(" · ");
}

type Filter = "active" | "pending" | "inactive";
type Props = NativePageProps & { data: NativeData };
// Changing a reminder does not change the ledger, plans or matching rules.
function useReport(props: Props) {
  const input = section(() => {
    const { leadDays: _, ...storage } = props.data.storage;
    return { ...props.data, storage };
  });
  return computed(() => snapshot(input()));
}
function Outlook(props: { flow: ReturnType<typeof cashFlow>; today: string }) {
  return (
    <View style={{ gap: 6 }}>
      <Each of={props.flow.projections} key={(p) => p.account ?? "unknown"}>
        {(p) => (
          <InfoRow
            label={
              p().account
                ? [
                    accountName(p().account ?? ""),
                    p().basis
                      ? tr("余额依据 %{date}", { date: billDate(p().basis, props.today) })
                      : null,
                  ]
                    .filter(Boolean)
                    .join(" · ")
                : tr("未指定账户")
            }
            subtitle={
              p().gap > 0n
                ? tr("%{date} 预计缺口 %{gap}", {
                    date: billDate(p().lowDay, props.today),
                    gap: yuan(p().gap),
                  })
                : tr("预计期末余额")
            }
            value={p().closing === null ? tr("余额未知") : yuan(p().closing ?? 0n)}
          />
        )}
      </Each>
    </View>
  );
}

function Calendar(props: {
  active: Bill[];
  today: string;
  accounts: readonly FundingAccount[];
  shared: boolean;
}) {
  const days = signal<7 | 30 | 90>(7);
  const flow = computed(() =>
    cashFlow(props.active, props.today, days(), props.shared ? [] : props.accounts),
  );
  const show = signal(false);
  const selection = signal<string | null>(null);
  const chosen = () => flow().calendar.find((g) => g.day === selection());
  const points = computed(() => {
    const groups = new Map(flow().calendar.map((g) => [g.day, g.net]));
    const abs = (n: bigint) => (n < 0n ? -n : n);
    let peak = 1n;
    for (const net of groups.values()) {
      if (abs(net) > peak) {
        peak = abs(net);
      }
    }
    return Array.from({ length: days() + 1 }, (_, i) => {
      const day = shiftDay(props.today, i);
      const net = groups.get(day);
      return net === undefined
        ? { day, value: null, label: tr("无预计收付") }
        : {
            day,
            value: net === 0n ? 0 : 25 + Number((abs(net) * 75n) / peak),
            label: yuan(net),
            caution: net < 0n,
          };
    });
  });
  return (
    <View style={{ gap: 8 }}>
      <ActionRow
        id="calendar"
        label={
          props.shared
            ? tr("固定收付 · 未来 %{days} 天", { days: days() })
            : tr("未来 %{days} 天", { days: days() })
        }
        value={yuan(flow().net)}
        subtitle={tr("预计收入 %{inc} · 流出 %{out}", {
          inc: yuan(flow().income),
          out: yuan(flow().outgoing),
        })}
        run={() => show.set(!show())}
      />
      <If when={show()}>
        <Tabs
          label={tr("现金流日历")}
          selected={String(days())}
          options={[
            { id: "week", value: "7", label: tr("7 天") },
            { id: "month", value: "30", label: tr("30 天") },
            { id: "quarter", value: "90", label: tr("90 天") },
          ]}
          onChange={(v) => {
            selection.set(null);
            days.set(v === "7" ? 7 : v === "30" ? 30 : 90);
          }}
        />
        <If when={flow().calendar.length > 0}>
          <View
            style={{
              flexDirection: "row",
              alignItems: "center",
              alignContent: "center",
              columnGap: 10,
              rowGap: 2,
              minHeight: 48,
              flexWrap: "wrap",
            }}
          >
            <View style={{ flexGrow: 1, maxWidth: "100%" }}>
              <DesignText numeric variant="headline">
                {chosen()
                  ? `${billDate(chosen()?.day, props.today)} · ${yuan(chosen()?.net ?? 0n)}`
                  : civilRange({ from: props.today, to: shiftDay(props.today, days()) })}
              </DesignText>
            </View>
            <If
              when={!!chosen()}
              else={
                <View style={{ flexDirection: "row", gap: 8 }}>
                  <DesignText tone="accent" variant="caption">
                    {tr("净流入")}
                  </DesignText>
                  <DesignText tone="caution" variant="caption">
                    {tr("净流出")}
                  </DesignText>
                </View>
              }
            >
              <Action
                id="clear-flow"
                variant="inline"
                size="compact"
                label={tr("全部日期")}
                run={() => selection.set(null)}
              />
            </If>
          </View>
          <Heatmap
            label=""
            unit=""
            rolling
            points={points()}
            max={100}
            selected={chosen()?.day}
            actionPrefix="flow"
            onDay={(day) => selection.set(selection() === day ? null : day)}
          />
        </If>

        <If when={!flow().calendar.length}>
          <Note>{tr("期间没有预计收付。")}</Note>
        </If>
        <Each
          of={flow().calendar.filter((g) => !chosen() || g.day === chosen()?.day)}
          key={(g) => g.day}
        >
          {(g) => (
            <View style={{ gap: 4 }}>
              <Hairline />
              <If when={!chosen()}>
                <DesignText variant="callout">{`${billDate(g().day, props.today)} · ${yuan(g().net)}`}</DesignText>
              </If>
              <Each of={g().items} key={(i) => i.bill.key}>
                {(i) => (
                  <InfoRow
                    label={i().bill.name}
                    subtitle={detail(i().bill)}
                    value={yuan(i().amount)}
                  />
                )}
              </Each>
            </View>
          )}
        </Each>
        <If when={!props.shared}>
          <Outlook flow={flow()} today={props.today} />
          <Note>{tr("仅按生效计划估算日终余额。信用消费在还款时计入现金流。")}</Note>
        </If>
      </If>
    </View>
  );
}

function Overview(
  props: Props & {
    accounts: readonly FundingAccount[];
    hasMore: boolean;
    more: () => void;
    limit: Signal<number>;
    filter: Signal<Filter | null>;
    edit: (draft: Draft) => void;
  },
) {
  const report = useReport(props);
  const current = computed<Filter>(() => {
    const selected = props.filter();
    if (selected) {
      return selected;
    }
    const { active, pending, inactive } = report();
    return active.length
      ? "active"
      : pending.length
        ? "pending"
        : inactive.length
          ? "inactive"
          : "active";
  });
  const items = section(() => report()[current()]);
  const note = () =>
    current() === "pending"
      ? tr("候选、变价、重叠和过期计划暂不计入合计。")
      : current() === "inactive"
        ? tr("暂停和忽略的项目不会提醒或计入合计。")
        : tr("还没有生效的计划，可手动添加房租、保险或会员费。");
  const limit = props.limit;
  const open = (bill: Bill | null) => props.edit({ bill, data: props.data });
  if (props.scope.type === "feature" && props.scope.route === "payment-reminder") {
    const key = String(props.scope.params.key);
    const bills = computed(() => reminderBills(report().active, key));
    const gap = computed(() => {
      const account = bills()[0]?.account;
      if (!key.startsWith("gap-") || !account) {
        return null;
      }
      const flow = cashFlow(report().active, props.data.today, 7, props.accounts);
      const current = flow.shortages.get(account);
      if (!current || reminderKey(current.day, account, current.bills, true) !== key) {
        return null;
      }
      return {
        amount: current.gap,
        basis: props.accounts.find((a) => a.id === account)?.checked_day,
      };
    });
    return (
      <View style={{ gap: 12 }} testID="payment-reminder">
        <If when={gap()}>
          {(gap) => (
            <View style={{ gap: 4 }}>
              <Metric label={tr("预计缺口")} value={yuan(gap().amount)} scale="lead" />
              <Note>
                {tr("余额依据 %{date}", { date: billDate(gap().basis, props.data.today) })}
              </Note>
            </View>
          )}
        </If>
        <Each of={bills()} key={(bill) => bill.key}>
          {(bill) => (
            <ActionRow
              id={`plan-${bill().key}`}
              label={bill().name}
              subtitle={detail(bill())}
              value={yuan(bill().minor)}
              valueDetail={billDate(bill().due, props.data.today)}
              run={() => open(bill())}
            />
          )}
        </Each>
        <If when={!bills().length}>
          <Note>{tr("这条提醒对应的计划已变更。")}</Note>
        </If>
        <Hairline />
        <OpenPlans extension={props.extension} label={tr("管理固定支出")} />
      </View>
    );
  }
  return (
    <View style={{ gap: 16 }}>
      <FocusBand gap={12}>
        <Metric
          label={tr("月均固定支出")}
          value={yuan(report().monthly)}
          scale="lead"
          caption={tr("全年 %{v} · 支出 %{n} 项", {
            v: yuan(report().annual),
            n: report().expenses.length,
          })}
        />
        <If when={report().reserved > 0n && props.data.permissions.includes("publish-facts")}>
          <Note>{`${tr("本月待扣预留")} · ${yuan(report().reserved)}`}</Note>
        </If>
      </FocusBand>
      <If when={report().active.length > 0}>
        <Calendar
          active={report().active}
          today={props.data.today}
          accounts={props.accounts}
          shared={sharing(props.data)}
        />
        <If when={sharing(props.data) && props.granted.includes("read-portfolio")}>
          <ActionRow
            id="open-forecast"
            label={tr("账户现金流预测")}
            run={() =>
              command(props.extension, props.scope, { type: "open-asset-tool", tool: "cash-flow" })
            }
          />
        </If>
        {props.hasMore && (
          <Action
            id="more-balances"
            variant="inline"
            label={tr("读取更多账户余额")}
            run={props.more}
          />
        )}
      </If>
      <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
        <DesignText variant="headline">{tr("收付计划")}</DesignText>
        <Action
          label={tr("新增")}
          id="add-plan"
          variant="inline"
          leading={<DesignIcon icon="plus" size={16} tone="accent" />}
          run={() => open(null)}
        />
      </View>
      <PillSwitch
        idPrefix="plans"
        label={tr("计划状态")}
        stretch
        selected={current()}
        options={[
          { value: "active", label: tr("生效中") },
          { value: "pending", label: tr("待确认 %{n}", { n: report().pending.length }) },
          { value: "inactive", label: tr("已停用") },
        ]}
        onChange={(v) => {
          props.filter.set(v as Filter);
          limit.set(12);
        }}
      />
      {!report().granted && (
        <Note>{tr("仅显示已保存的计划。允许读取交易后，可发现周期扣款并核对金额。")}</Note>
      )}
      {(current() !== "active" || !items().length) && <Note>{note()}</Note>}
      <View>
        <Each of={items().slice(0, limit())} key={(bill) => bill.key}>
          {(bill, index) => (
            <View>
              <If when={index() > 0}>
                <Hairline />
              </If>
              <ActionRow
                id={`plan-${bill().key}`}
                label={bill().name}
                subtitle={detail(bill())}
                value={yuan(bill().minor)}
                valueDetail={
                  bill().status === "paused" || bill().status === "ignored"
                    ? undefined
                    : billDate(bill().due, props.data.today)
                }
                run={() => open(bill())}
              />
            </View>
          )}
        </Each>
        <If when={items().length > limit()}>
          <Action
            id="more"
            variant="inline"
            label={tr("查看更多")}
            run={() => limit.set(limit() + 12)}
          />
        </If>
      </View>
      <Hairline />
      <LeadControl {...props} />
    </View>
  );
}

function Pending() {
  const show = useLoadingHint(() => true);
  return (
    <If when={show()}>
      <Note>{tr("正在读取…")}</Note>
    </If>
  );
}

export function Page(props: NativePageProps) {
  return (
    <Loading fallback={() => <Pending />}>
      <Plans {...props} />
    </Loading>
  );
}

function Plans(props: NativePageProps) {
  const resource = useExtensionData(props.extension, () => props.scope);
  const first = { offset: 0, limit: 1 };
  const funds = useInfiniteQuery<NaviExtension.PortfolioSummary, FundingAccount>(
    props.extension,
    () => props.scope,
    (page) => ({ type: "portfolio", accounts: page, holdings: first, debts: first }),
    () => props.active !== false && props.granted.includes("read-portfolio"),
    16,
    (result) => result.accounts,
  );
  const filter = signal<Filter | null>(null);
  const limit = signal(12);
  const draft = signal<Draft | null>(null);
  return (
    <If when={resource.data()} else={resource.error() && <Note error>{resource.error()}</Note>}>
      {(data) => (
        <>
          <Overview
            {...props}
            accounts={funds.items()}
            hasMore={funds.hasMore()}
            more={funds.loadMore}
            data={data()}
            filter={filter}
            limit={limit}
            edit={draft.set}
          />
          <If when={draft()}>
            {(editing) => (
              <Editor
                {...props}
                accounts={funds.items()}
                hasMore={funds.hasMore()}
                more={funds.loadMore}
                draft={editing()}
                close={() => {
                  draft.set(null);
                }}
              />
            )}
          </If>
        </>
      )}
    </If>
  );
}

function Summary(props: Props) {
  const report = useReport(props);
  if (props.scope.type === "today") {
    const next = computed(() => report().expenses[0]?.due);
    const pending = computed(() => report().pending.length);
    return (
      <If when={report().active.length > 0 || pending() > 0}>
        <OpenPlans
          extension={props.extension}
          label={next() ? tr("月均固定支出") : tr("固定支出")}
          subtitle={pending() ? tr("%{n} 项待确认", { n: pending() }) : tr("现金流日历")}
          value={next() ? yuan(report().monthly) : undefined}
        />
      </If>
    );
  }
  if (props.scope.type === "account") {
    const id = props.scope.id;
    const one = { offset: 0, limit: 1 };
    const balance = useQuery<NaviExtension.AccountDetailResult>(
      props.extension,
      () => props.scope,
      () => ({ type: "account-detail", id, period: "month", transactions: one, checks: one }),
      () =>
        props.active !== false &&
        props.granted.includes("read-portfolio") &&
        props.granted.includes("read-account-details"),
    );
    const projection = computed(() => {
      const a = balance.data()?.account;
      return cashFlow(report().active, props.data.today, 30, a ? [a] : []);
    });
    const bills = computed(() => [...report().active, ...report().pending, ...report().history]);
    const expanded = signal(false);
    const gap = () =>
      sharing(props.data) ? undefined : projection().projections.find((p) => p.gap > 0n);
    return (
      <If when={bills().length > 0}>
        <HistoryDisclosure
          title={tr("固定支出")}
          id="account-plans"
          value={
            report().active.length
              ? tr("月均 %{v}", { v: yuan(report().monthly) })
              : String(bills().length)
          }
          subtitle={
            !expanded() && gap()
              ? tr("%{date} 预计缺口 %{gap}", {
                  date: billDate(gap()?.lowDay, props.data.today),
                  gap: yuan(gap()?.gap ?? 0n),
                })
              : undefined
          }
          expanded={expanded()}
          toggle={() => expanded.set(!expanded())}
        >
          <If when={!sharing(props.data) && projection().projections.length > 0}>
            <Note>{tr("未来 %{days} 天", { days: 30 })}</Note>
            <Outlook flow={projection()} today={props.data.today} />
          </If>
          <Each of={bills()} key={(bill) => bill.key}>
            {(bill) => (
              <InfoRow
                label={bill().name}
                subtitle={report().history.includes(bill()) ? tr("此前扣款") : detail(bill(), true)}
                value={yuan(bill().minor)}
              />
            )}
          </Each>
          <OpenPlans extension={props.extension} label={tr("管理固定支出")} />
        </HistoryDisclosure>
      </If>
    );
  }
  return null;
}

export function Contribution(props: NativePageProps) {
  if (props.scope.type === "settings") {
    return (
      <SettingsGroup title={tr("固定支出设置")}>
        <OpenPlans extension={props.extension} label={tr("管理固定支出")} />
        <Hairline />
        <LeadControl {...props} />
      </SettingsGroup>
    );
  }
  const resource = useExtensionData(props.extension, () => props.scope);
  return (
    <If when={resource.data()} else={resource.error() && <Note error>{resource.error()}</Note>}>
      {(data) => <Summary {...props} data={data()} />}
    </If>
  );
}
