import { NativePages } from "naviwealth/native";
import { HistoryDisclosure } from "naviwealth-sdk/assets/ui";
import { command } from "naviwealth-sdk/commands";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilRange } from "naviwealth-sdk/format";
import { usePageGroup, useQuery } from "naviwealth-sdk/queries";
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
  TaskSheet,
  useLoadingHint,
} from "naviwealth-sdk/ui";
import { computed, Loading, type Signal, signal, untracked, View } from "nsh";
import { accountName, billDate, cadence, type Draft, Editor } from "./editor";
import { tr, yuan } from "./i18n";
import {
  amountOn,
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
      subtitle: `${yuan(amountOn(item))} · ${billDate(item.due, data.today)}`,
    }));
  if (sharing(data)) {
    return { suggestions: due, lead_days: lead, plans: publishPlans(active, data.today) };
  }
  return [...alerts, ...due].slice(0, 12);
}

function PlanSettings(props: NativePageProps) {
  const source = usePreference(props.extension, () => props.scope, "leadDays");
  const pinned = usePreference(props.extension, () => props.scope, "pinToday");
  const pending = signal(false);
  const error = signal<string | null>(null);
  const choice = () => leadChoice(source.data() ?? null);

  function choose(key: "leadDays" | "pinToday", value: LeadChoice | boolean) {
    const current = (key === "leadDays" ? source : pinned).data();
    if (pending() || props.active === false || current === undefined || current === value) {
      return;
    }
    pending.set(true);
    error.set(null);
    void setPreference(props.extension, props.scope, key, value, current)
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
        onChange={(v) => choose("leadDays", v as LeadChoice)}
      />
      <Hairline />
      <DesignText variant="headline">{tr("今天页")}</DesignText>
      <Tabs
        label={tr("今天页")}
        options={[
          { value: "only-pending", label: tr("仅待确认") },
          { value: "pin-today", label: tr("常驻显示") },
        ].map((option) => ({ ...option, disabled: pending() || props.active === false }))}
        selected={pinned.data() === true ? "pin-today" : "only-pending"}
        onChange={(v) => choose("pinToday", v === "pin-today")}
      />
      {pinned.error() && <Note error>{pinned.error()}</Note>}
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
        accessibilityLabel={[props.label, props.subtitle, props.value, tr("查看固定收付")]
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

function signedAmount(b: Bill) {
  return yuan(b.kind === "income" ? amountOn(b) : -amountOn(b), true);
}
function detail(b: Bill, scoped = false) {
  const status = {
    overlap: tr("商户计划重叠"),
    candidate: scoped ? tr("待确认") : "",
    overdue: tr("已过期"),
    changed: tr("金额变化"),
    paused: tr("已暂停"),
    ignored: tr("已忽略"),
    ended: tr("已结束"),
    active: "",
  }[b.status];
  const card = b.debt && accountName(b.debt);
  return [
    status,
    b.archived ? tr("账户已归档") : "",
    b.kind === "repayment"
      ? card && card !== b.name
        ? card
        : tr("信用卡还款")
      : b.reserve
        ? tr("从预算预留")
        : "",
    b.once?.day === b.due ? tr("本期已调整") : "",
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
    const { leadDays: _, pinToday: _pin, ...storage } = props.data.storage;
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
        value={flow().calendar.length ? yuan(flow().net, true) : undefined}
        subtitle={
          flow().income && flow().outgoing
            ? tr("预计收入 %{inc} · 流出 %{out}", {
                inc: yuan(flow().income),
                out: yuan(flow().outgoing),
              })
            : undefined
        }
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
                    value={yuan(i().amount, true)}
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
    cards: readonly FundingAccount[];
    hasMore: boolean;
    more: () => void;
    limit: Signal<number>;
    filter: Signal<Filter | null>;
    edit: (draft: Draft) => void;
  },
) {
  const report = useReport(props);
  const reviewFirst = untracked(
    () =>
      report().active.length > 0 &&
      report().pending.length > 0 &&
      !report().active.some((b) => b.archived),
  );
  const current = computed<Filter>(() => {
    const selected = props.filter();
    if (selected) {
      return selected;
    }
    const { active, pending, inactive } = report();
    if (reviewFirst && pending.length) {
      return "pending";
    }
    return active.length
      ? "active"
      : pending.length
        ? "pending"
        : inactive.length
          ? "inactive"
          : "active";
  });
  const items = section(() => {
    const list = report()[current()];
    return current() === "active" && list.some((b) => b.archived)
      ? [...list].sort((a, b) => Number(!!b.archived) - Number(!!a.archived))
      : list;
  });
  const hasPlans = () =>
    !!(report().active.length + report().pending.length + report().inactive.length);
  const byStatement = (b: Bill) =>
    b.status === "active" && b.debt && props.cards.some((c) => c.id === b.debt && c.card_plan);
  const scheduled = computed(() => report().active.filter((b) => !byStatement(b)));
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
              value={signedAmount(bill())}
              valueDetail={billDate(bill().due, props.data.today)}
              run={() => open(bill())}
            />
          )}
        </Each>
        <If when={!bills().length}>
          <Note>{tr("这条提醒对应的计划已变更。")}</Note>
        </If>
        <Hairline />
        <OpenPlans extension={props.extension} label={tr("管理固定收付")} />
      </View>
    );
  }
  return (
    <View style={{ gap: 16 }}>
      <If when={report().expenses.length > 0}>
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
      </If>
      <If when={report().active.length > 0}>
        <If when={scheduled().length > 0}>
          <Calendar
            active={scheduled()}
            today={props.data.today}
            accounts={props.accounts}
            shared={sharing(props.data)}
          />
        </If>
        <If when={sharing(props.data) && props.granted.includes("read-portfolio")}>
          <ActionRow
            id="open-forecast"
            label={tr("账户现金流预测")}
            run={() =>
              command(props.extension, props.scope, { type: "open-asset-tool", tool: "cash-flow" })
            }
          />
        </If>
        {props.hasMore && !sharing(props.data) && (
          <Action
            id="more-balances"
            variant="inline"
            label={tr("读取更多账户余额")}
            run={props.more}
          />
        )}
      </If>
      <If
        when={hasPlans()}
        else={<Action primary id="add-plan" label={tr("新增收付计划")} run={() => open(null)} />}
      >
        <View
          style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}
        >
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
            {
              value: "pending",
              label: report().pending.length
                ? tr("待确认 %{n}", { n: report().pending.length })
                : tr("待确认"),
            },
            { value: "inactive", label: tr("已停用") },
          ]}
          onChange={(v) => {
            props.filter.set(v as Filter);
            limit.set(12);
          }}
        />
        <If when={!items().length}>
          <Note>
            {current() === "pending"
              ? tr("没有待确认的计划。")
              : current() === "inactive"
                ? tr("没有已停用的计划。")
                : tr("还没有生效的计划。")}
          </Note>
        </If>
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
                  subtitle={byStatement(bill()) ? undefined : detail(bill())}
                  value={byStatement(bill()) ? tr("按账单还款") : signedAmount(bill())}
                  valueDetail={
                    current() === "inactive" || byStatement(bill())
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
      </If>
      <If when={!report().granted}>
        <Note>{tr("仅显示已保存的计划。允许读取交易后，可发现周期扣款并核对金额。")}</Note>
      </If>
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
  return (
    <If when={resource.data()} else={resource.error() && <Note error>{resource.error()}</Note>}>
      {(data) => <PlanContent {...props} data={data()} />}
    </If>
  );
}

function PlanContent(props: Props) {
  const first = { offset: 0, limit: 16 };
  const request = (
    accounts: NaviExtension.PageRequest,
    debts: NaviExtension.PageRequest,
  ): NaviExtension.Query => ({
    type: "portfolio",
    accounts,
    debts,
    holdings: { offset: 0, limit: 1 },
  });
  const portfolio = usePageGroup<NaviExtension.PortfolioSummary>(
    props.extension,
    () => props.scope,
    () => request(first, first),
    () => props.active !== false && props.granted.includes("read-portfolio"),
    first.limit,
  );
  const funds = portfolio.collection(
    (d) => d.accounts,
    (p) => request(p, first),
  );
  const debts = portfolio.collection(
    (d) => d.debts,
    (p) => request(first, p),
  );
  const cards = computed(() =>
    debts.items().filter((c) => c.currency === "CNY" && !c.archived && c.purpose !== "loan"),
  );
  const filter = signal<Filter | null>(null);
  const limit = signal(12);
  const dismissed = signal(0);
  const direct =
    props.scope.type === "feature" && props.scope.route === "edit-plan"
      ? String(props.scope.params.key)
      : null;
  // Freeze the same source snapshot as a row tap. Storage writes still
  // compare against this version, even if the ledger changes mid-edit.
  const draft = signal<Draft | null>(
    direct
      ? untracked(() => {
          const data = props.data;
          const bill = sharing(data) && reminderBills(snapshot(data).active, direct)[0];
          return bill ? { bill, data } : null;
        })
      : null,
  );
  if (direct && !draft()) {
    return (
      <View style={{ gap: 8 }}>
        <Note>{tr("这笔收付已变更，请重新选择计划。")}</Note>
        <OpenPlans extension={props.extension} label={tr("管理固定收付")} />
      </View>
    );
  }
  return (
    <>
      {!direct && (
        <Overview
          {...props}
          accounts={funds.items()}
          cards={cards()}
          hasMore={funds.hasMore()}
          more={funds.loadMore}
          filter={filter}
          limit={limit}
          edit={draft.set}
        />
      )}
      <If when={draft()}>
        {(editing) => (
          <Editor
            {...props}
            accounts={funds.items()}
            cards={cards()}
            hasMoreCards={debts.hasMore()}
            moreCards={debts.loadMore}
            hasMore={funds.hasMore()}
            more={funds.loadMore}
            draft={editing()}
            close={() => (direct ? NativePages.back() : draft.set(null))}
          />
        )}
      </If>
      <TaskSheet
        id="payment-settings"
        mode="compact"
        title={tr("固定收付设置")}
        closeLabel={tr("关闭")}
        open={
          props.active !== false &&
          props.input?.action === "settings" &&
          props.input.revision !== dismissed()
        }
        close={() => dismissed.set(props.input?.revision ?? 0)}
      >
        <PlanSettings {...props} />
      </TaskSheet>
    </>
  );
}

function Summary(props: Props) {
  const report = useReport(props);
  if (props.scope.type === "today") {
    const relink = computed(() => report().active.filter((b) => b.archived).length);
    const pending = () => report().pending.length;
    const pinned = () => props.data.storage.pinToday === true && report().active.length > 0;
    const average = () => pinned() && report().expenses.length > 0;
    return (
      <If when={pinned() || relink() > 0 || pending() > 0}>
        <OpenPlans
          extension={props.extension}
          label={average() ? tr("月均固定支出") : tr("固定收付")}
          subtitle={
            relink()
              ? tr("%{n} 项需更换账户", { n: relink() })
              : pending()
                ? tr("%{n} 项待确认", { n: pending() })
                : undefined
          }
          value={average() ? yuan(report().monthly) : undefined}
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
          title={tr("固定收付")}
          id="account-plans"
          value={
            report().expenses.length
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
                value={signedAmount(bill())}
              />
            )}
          </Each>
          <OpenPlans extension={props.extension} label={tr("管理固定收付")} />
        </HistoryDisclosure>
      </If>
    );
  }
  return null;
}

export function Contribution(props: NativePageProps) {
  if (props.scope.type === "settings") {
    return (
      <SettingsGroup title={tr("固定收付设置")}>
        <OpenPlans extension={props.extension} label={tr("管理固定收付")} />
        <Hairline />
        <PlanSettings {...props} />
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
