import { command } from "naviwealth-sdk/commands";
import { civilDate } from "naviwealth-sdk/format";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { type NativeData, setPreference } from "naviwealth-sdk/storage";
import {
  Action,
  ActionRow,
  Calendar,
  DesignText,
  LineInput,
  Note,
  outcomeHaptic,
  Tabs,
  TaskSheet,
  useDraftExit,
} from "naviwealth-sdk/ui";
import { Keyboard, linkedSignal, signal, View } from "nsh";
import { tr, yuan } from "./i18n";
import {
  accountKey,
  advance,
  type Bill,
  type Cycle,
  decimal,
  type FlowKind,
  type FundingAccount,
  hash,
  type Plan,
  parseMinor,
  readPlans,
  savedPlan,
  upcomingAnchor,
  validPlan,
} from "./model";

export function cadence(c: Cycle) {
  return c === 1 ? tr("每月") : c === 3 ? tr("每季度") : tr("每年");
}
export function accountName(s: string) {
  return s.startsWith("@") ? tr("已关联账户") : s.slice(s.indexOf(":") + 1);
}

export function billDate(day: string | null | undefined, today: string) {
  return day ? civilDate(day, undefined, false, day.slice(0, 4) !== today.slice(0, 4)) : "";
}

export type Draft = { bill: Bill | null; data: NativeData };
type Picking = "funding" | "debt";
type DateChoice = { field: "due" | "end"; day: string; anchor: number };
export function Editor(
  props: NativePageProps & {
    accounts: readonly FundingAccount[];
    cards: readonly FundingAccount[];
    moreCards: () => void;
    hasMoreCards: boolean;
    more: () => void;
    hasMore: boolean;
    draft: Draft;
    close: () => void;
  },
) {
  const { bill, data } = props.draft;
  const kind = signal<FlowKind>(bill?.kind ?? "expense");
  const reserve = signal(bill?.reserve ?? false);
  const account = signal(bill?.account ?? null);
  const debt = signal(bill?.debt ?? null);
  const picking = signal<Picking | null>(null);
  const card = () =>
    kind() === "repayment" ? props.cards.find((c) => c.id === debt()) : undefined;
  const managed = () => !!card()?.card_plan;
  const end = signal(bill?.end ?? "");
  const originalOnce = bill?.once && bill.once.day === bill.due ? decimal(bill.once.minor) : "";
  const once = signal(originalOnce);
  const adjusting = signal(!!originalOnce);
  const skipped = signal(false);
  const name = signal(bill?.name ?? "");
  const amount = signal(bill ? decimal(bill.minor) : "");
  const cycle = signal<Cycle>(bill?.cycle ?? 1);
  const due = signal(bill?.due ?? data.today);
  const proposed = signal<DateChoice | null>(null);
  const choosingDate = () => proposed() !== null;
  const backToPlan = () => proposed.set(null);
  const anchor = signal(bill?.anchor ?? Number(data.today.slice(8)));
  const problem = linkedSignal(() => {
    name();
    amount();
    kind();
    reserve();
    account();
    debt();
    end();
    once();
    cycle();
    due();
    anchor();
    return "";
  });
  const busy = signal(false);
  const deleting = signal(false);
  const candidate = bill?.status === "candidate";
  const inactive =
    bill?.state === "paused" || bill?.state === "ignored" || bill?.status === "ended";
  const title = !bill ? tr("新增计划") : candidate ? tr("确认固定支出") : tr("编辑计划");
  const nameInvalid = () =>
    !name().trim() || name().trim().length > 80 || /\p{Cc}/u.test(name().trim());
  const dirty = () =>
    name().trim() !== (bill?.name ?? "") ||
    (bill ? parseMinor(amount()) !== bill.minor : !!amount().trim()) ||
    cycle() !== (bill?.cycle ?? 1) ||
    due() !== (bill?.due ?? data.today) ||
    anchor() !== (bill?.anchor ?? Number(data.today.slice(8))) ||
    account() !== (bill?.account ?? null) ||
    debt() !== (bill?.debt ?? null) ||
    end() !== (bill?.end ?? "") ||
    once() !== originalOnce ||
    kind() !== (bill?.kind ?? "expense") ||
    (kind() === "expense" && reserve()) !== (bill?.reserve ?? false);
  const exit = useDraftExit({
    dirty,
    busy,
    close: props.close,
    title: tr("放弃未保存的修改？"),
    keep: tr("继续编辑"),
    discard: tr("放弃"),
  });
  const lastSkipped = () => skipped() && !!end() && due() > end();
  const nextLabel = () => (lastSkipped() ? tr("本期跳过后结束") : billDate(due(), data.today));
  const archived = (id: string | null) => !!id && data.archived_accounts?.includes(id);
  const canSave = () =>
    !archived(account()) &&
    (kind() !== "repayment" || !archived(debt())) &&
    !exit.blocked() &&
    (!adjusting() || parseMinor(once()) !== null) &&
    (!end() || end() >= due() || lastSkipped()) &&
    !nameInvalid() &&
    parseMinor(amount()) !== null &&
    due() >= data.today &&
    (bill?.status !== "active" || dirty());
  function failed(message: string) {
    outcomeHaptic(false);
    problem.set(message);
  }
  function store(key: string, plan: Plan | null) {
    if (busy() || props.active === false) {
      return;
    }
    const plans = { ...readPlans(data) };
    if (plan) {
      plans[key] = savedPlan(plan, data);
    } else {
      delete plans[key];
    }
    busy.set(true);
    void setPreference(
      props.extension,
      props.scope,
      "plans",
      plans,
      data.storage.plans ?? null,
    ).then(
      () => {
        Keyboard.dismiss();
        outcomeHaptic(true);
        props.close();
      },
      () => {
        busy.set(false);
        failed(tr("未能保存，请返回列表重新打开。"));
      },
    );
  }
  function save() {
    if (managed()) {
      const id = debt();
      if (!id || exit.blocked()) {
        return;
      }
      if (bill && !inactive) {
        // Explicitly retire only this manual estimate. The native card's
        // independently confirmed terms are the sole schedule from now on.
        store(bill.key, { ...bill, kind: "repayment", debt: id, state: "paused" });
      } else {
        void command(props.extension, props.scope, { type: "open-account", id }).then(
          () => props.close(),
          () => failed(tr("无法打开信用卡，请重新选择。")),
        );
      }
      return;
    }
    const label = name().trim();
    const minor = parseMinor(amount());
    if (!canSave() || minor === null) {
      return;
    }
    const existing = readPlans(data);
    if (
      !bill?.payee &&
      Object.entries(existing).some(
        ([id, plan]) => id !== bill?.key && validPlan(plan) && !plan.payee && plan.name === label,
      )
    ) {
      failed(tr("已有同名计划，请修改名称。"));
      return;
    }
    const target = kind() === "repayment" ? debt() : null;
    if (
      target &&
      Object.entries(existing).some(
        ([id, p]) =>
          id !== bill?.key &&
          validPlan(p) &&
          p.debt === accountKey(data, target) &&
          p.state === "active" &&
          (!p.end || p.end >= data.today),
      )
    ) {
      failed(tr("这张信用卡已有固定还款。"));
      return;
    }
    const payee = bill?.payee ?? (kind() === "expense" && account() ? label : null);
    if (
      payee &&
      Object.entries(existing).some(
        ([id, plan]) =>
          id !== bill?.key &&
          validPlan(plan) &&
          plan.payee === payee &&
          plan.account === accountKey(data, account()),
      )
    ) {
      failed(tr("该账户已有此商户的计划。"));
      return;
    }
    let key = bill?.key;
    if (!key) {
      let index = 0;
      do {
        key = `bill-${hash(["manual", label, index++])}`;
      } while (Object.hasOwn(existing, key));
    }
    // Editing a label or a reserve must not turn a ledger-derived advance
    // into a permanent one: undo should still restore the original due date.
    const original = existing[key];
    const currentMinor = adjusting() ? parseMinor(once()) : null;
    const preserve =
      validPlan(original) &&
      bill?.due === due() &&
      // A new override after a paid exception starts at the displayed
      // occurrence. Do not reprice the earlier receipt as a normal cycle.
      (!currentMinor || !original.once || original.once.day === bill.due) &&
      bill.cycle === cycle() &&
      bill.minor === minor &&
      original.account === accountKey(data, account()) &&
      original.payee === payee &&
      (original.kind ?? "expense") === kind() &&
      (kind() !== "income" || original.name === label);
    store(key, {
      name: label,
      ...(end() ? { end: end() } : {}),
      ...(target ? { debt: target } : {}),
      ...(currentMinor !== null
        ? { once: { day: due(), minor: currentMinor } }
        : preserve && original.once && original.once.day !== bill?.due
          ? { once: original.once }
          : {}),
      minor,
      cycle: cycle(),
      due: preserve ? original.due : due(),
      anchor: anchor(),
      state: "active",
      payee,
      account: account(),
      kind: kind(),
      reserve: kind() === "expense" && reserve(),
    });
  }
  function chooseAccount(type: Picking, item?: FundingAccount) {
    if (type === "debt") {
      const old = debt();
      debt.set(item?.id ?? null);
      if (!bill && item && (!name().trim() || name() === accountName(old ?? ""))) {
        name.set(item.name);
      }
    } else {
      account.set(item?.id ?? null);
    }
    picking.set(null);
  }
  const picker = (type: Picking) => {
    const credit = type === "debt";
    const chosen = credit ? debt : account;
    const cardsAllowed = () => credit || kind() === "expense";
    const options = () => {
      if (credit) {
        return props.cards;
      }
      const cash = props.accounts.filter(
        (a) => a.currency === "CNY" && !a.archived && a.kind === "asset",
      );
      return cardsAllowed() ? cash.concat(props.cards) : cash;
    };
    const moreCash = () => !credit && props.hasMore;
    return (
      <View style={{ gap: 2 }}>
        <ActionRow
          id={type}
          label={credit ? tr("还款对象") : kind() === "income" ? tr("收款账户") : tr("付款账户")}
          value={chosen() ? accountName(chosen() ?? "") : credit ? tr("未关联") : tr("未指定")}
          run={() => {
            Keyboard.dismiss();
            picking.set(picking() === type ? null : type);
          }}
        />
        <If when={archived(chosen())}>
          <Note error>{tr("账户已归档，请重新选择。")}</Note>
        </If>
        <If when={picking() === type}>
          <If
            when={data.permissions.includes("read-portfolio")}
            else={
              <Note>
                {tr("在「设置 → 扩展 → 固定收付」允许「账户、持仓与估值」后可选择账户。")}
              </Note>
            }
          >
            <Each of={options()} key={(a) => a.id}>
              {(item, i) => (
                <ActionRow
                  id={`${type}-${i()}`}
                  label={item().name}
                  value={
                    credit
                      ? item().card_plan
                        ? tr("按账单还款")
                        : undefined
                      : item().kind === "liability"
                        ? tr("信用卡")
                        : undefined
                  }
                  run={() => chooseAccount(type, item())}
                />
              )}
            </Each>
            <If when={moreCash() || (cardsAllowed() && props.hasMoreCards)}>
              <Action
                id={credit ? "more-cards" : "more-accounts"}
                label={tr("查看更多")}
                run={() => (moreCash() ? props.more() : props.moreCards())}
              />
            </If>
            <If when={credit && !options().length && !props.hasMoreCards}>
              <Note>{tr("还没有可关联的人民币信用卡。")}</Note>
            </If>
          </If>
          <Action
            id={credit ? "unlinked" : "unassigned"}
            variant="inline"
            label={credit ? tr("作为独立还款") : tr("不指定账户")}
            run={() => chooseAccount(type)}
          />
        </If>
      </View>
    );
  };
  const moneyField = (single: boolean) => {
    const value = single ? once : amount;
    return (
      <View style={{ gap: 4 }}>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            flexWrap: "wrap",
            columnGap: 12,
          }}
        >
          <DesignText variant="subhead" tone="muted">
            {single ? tr("本期金额（元）") : tr("每次金额（元）")}
          </DesignText>
          {!single && (
            <If when={!lastSkipped()}>
              <Action
                id="adjust-once"
                variant="inline"
                label={adjusting() ? tr("恢复每期金额") : tr("调整本期金额")}
                run={() => {
                  Keyboard.dismiss();
                  once.set("");
                  adjusting.set(!adjusting());
                }}
              />
            </If>
          )}
        </View>
        <LineInput
          label={single ? tr("本期金额") : tr("每次金额")}
          numeric
          value={value()}
          maxLength={16}
          placeholder={single ? tr("仅本期使用") : "0.00"}
          onChange={value.set}
        />
        <If when={((!single && !!bill) || !!value()) && parseMinor(value()) === null}>
          <Note error>{tr("请输入大于零的人民币金额，最多两位小数。")}</Note>
        </If>
      </View>
    );
  };
  const form = () => (
    <>
      {!bill?.payee && (
        <Tabs
          label={tr("计划类型")}
          selected={kind()}
          options={[
            { value: "expense", id: "kind-expense", label: tr("支出") },
            { value: "income", id: "kind-income", label: tr("收入") },
            { value: "repayment", id: "kind-repayment", label: tr("信用卡还款") },
          ]}
          onChange={(v) => {
            if (v !== "expense" && account()?.startsWith("负债:")) {
              account.set(null);
            }
            kind.set(v as FlowKind);
            picking.set(null);
          }}
        />
      )}
      <If when={kind() === "repayment"}>{picker("debt")}</If>
      <If
        when={!managed()}
        else={
          <Note>
            {bill && !inactive
              ? tr("该卡已有还款计划。停用这笔固定还款后，以信用卡账单为准。")
              : tr("该卡按账单还款，无需重复添加。")}
          </Note>
        }
      >
        {bill?.last && (
          <Note>
            {tr("最近扣款 %{date} · %{amount}", {
              date: billDate(bill.last, data.today),
              amount: yuan(bill.lastMinor ?? bill.minor),
            })}
          </Note>
        )}
        {bill?.previous !== undefined && (
          <Note>{tr("原金额 %{v}，请核对新金额。", { v: yuan(bill.previous) })}</Note>
        )}
        <View style={{ gap: 8 }}>
          <DesignText variant="subhead" tone="muted">
            {tr("名称")}
          </DesignText>
          <LineInput
            label={tr("计划名称")}
            value={name()}
            maxLength={80}
            placeholder={tr("例如房租、工资、信用卡")}
            onChange={name.set}
          />
          {bill?.payee && bill.payee !== bill.name && (
            <Note>{tr("匹配商户：%{name}", { name: bill.payee })}</Note>
          )}
          <If when={(!!bill || !!name()) && nameInvalid()}>
            <Note error>{tr("请填写名称，最多 80 个字符。")}</Note>
          </If>
        </View>
        {moneyField(false)}
        <If when={adjusting()}>{moneyField(true)}</If>
        {picker("funding")}
        <If when={kind() === "repayment" && !debt()}>
          <Note>{tr("未关联信用卡的还款单独计算，不与账单合并。")}</Note>
        </If>
        <If when={kind() === "expense"}>
          <Tabs
            label={tr("预算预留")}
            selected={reserve() ? "yes" : "no"}
            options={[
              { value: "no", id: "reserve-no", label: tr("不预留") },
              { value: "yes", id: "reserve-yes", label: tr("从预算预留") },
            ]}
            onChange={(v) => reserve.set(v === "yes")}
          />
          <If when={reserve()}>
            <Note>{tr("只预留本月待扣金额。需允许读取交易、为今天和回顾提供数字。")}</Note>
          </If>
        </If>
        <Tabs
          label={tr("重复周期")}
          selected={String(cycle())}
          options={([1, 3, 12] as const).map((n) => ({
            value: String(n),
            id: `cycle-${n}`,
            label: cadence(n),
          }))}
          onChange={(v) => cycle.set(Number(v) as Cycle)}
        />
        <View style={{ gap: 2 }}>
          <ActionRow
            id="bill-date"
            label={tr("下次收付日")}
            value={nextLabel()}
            accessibilityLabel={[tr("下次收付日"), nextLabel()].join(" · ")}
            run={() => {
              Keyboard.dismiss();
              proposed.set({ field: "due", day: due(), anchor: anchor() });
            }}
          />
          <If when={due() < data.today}>
            <Note error>{tr("请选择今天或之后的收付日。")}</Note>
          </If>
          <ActionRow
            id="plan-end"
            label={tr("结束日期")}
            value={end() ? billDate(end(), data.today) : tr("不限")}
            run={() => {
              Keyboard.dismiss();
              const day = end() || due();
              proposed.set({ field: "end", day, anchor: Number(day.slice(8)) });
            }}
          />
          <If when={!!end() && end() < due() && !lastSkipped()}>
            <Note error>{tr("结束日期不能早于下次收付日。")}</Note>
          </If>
        </View>
      </If>
      {bill &&
        (candidate ? (
          <Action
            id="ignore"
            disabled={exit.blocked() || dirty()}
            label={tr("忽略此商户的建议")}
            run={() => store(bill.key, { ...bill, state: "ignored" })}
          />
        ) : (
          <View
            style={{
              flexDirection: "row",
              justifyContent: "space-around",
              alignItems: "center",
              flexWrap: "wrap",
              columnGap: 20,
              rowGap: 4,
            }}
          >
            <If when={!managed() && !lastSkipped()}>
              <Action
                id="advance"
                variant="inline"
                feedback="selection"
                label={due() < data.today ? tr("顺延至下期") : tr("跳过本期")}
                run={() => {
                  Keyboard.dismiss();
                  once.set("");
                  adjusting.set(false);
                  skipped.set(true);
                  due.set(advance(due(), cycle(), anchor(), data.today));
                }}
              />
            </If>
            <If when={!inactive && !managed()}>
              <Action
                id="pause"
                variant="quiet"
                disabled={exit.blocked() || dirty()}
                label={tr("暂停计划")}
                run={() => store(bill.key, { ...bill, state: "paused" })}
              />
            </If>
            <Action
              variant="quiet"
              id="delete"
              disabled={exit.blocked() || dirty()}
              label={deleting() ? tr("确认移除，不影响账本") : tr("移除计划")}
              run={() => (deleting() ? store(bill.key, null) : deleting.set(true))}
            />
          </View>
        ))}
    </>
  );
  return (
    <TaskSheet
      id="plan-editor"
      open
      mode={choosingDate() || managed() ? "compact" : "editor"}
      step={choosingDate()}
      title={
        choosingDate() ? (proposed()?.field === "end" ? tr("结束日期") : tr("下次收付日")) : title
      }
      closeLabel={choosingDate() ? tr("返回") : tr("取消")}
      close={choosingDate() ? backToPlan : exit.cancel}
      footer={
        <If
          when={proposed()}
          else={
            <View style={{ gap: 8 }}>
              <If when={problem()}>{(message) => <Note error>{message()}</Note>}</If>
              <Action
                primary
                feedback="none"
                id="save-plan"
                label={
                  managed()
                    ? bill && !inactive
                      ? tr("改用账单并停用固定还款")
                      : tr("查看信用卡")
                    : lastSkipped()
                      ? tr("确认结束计划")
                      : candidate
                        ? tr("确认加入")
                        : inactive
                          ? tr("恢复计划")
                          : tr("保存计划")
                }
                disabled={managed() ? exit.blocked() : !canSave()}
                run={save}
              />
            </View>
          }
        >
          {(choice) => (
            <Action
              primary
              id="confirm-bill-date"
              label={tr("选择 %{date}", { date: billDate(choice().day, data.today) })}
              disabled={
                choice().day < data.today || (choice().field === "end" && choice().day < due())
              }
              run={() => {
                if (choice().field === "end") {
                  end.set(choice().day);
                } else {
                  due.set(choice().day);
                  anchor.set(choice().anchor);
                  skipped.set(false);
                }
                backToPlan();
              }}
            />
          )}
        </If>
      }
    >
      <If when={choosingDate()} else={form()}>
        <If
          when={proposed()?.field === "due"}
          else={
            <Action
              id="clear-end"
              label={tr("不设结束日期")}
              variant="inline"
              run={() => {
                end.set("");
                backToPlan();
              }}
            />
          }
        >
          <View style={{ flexDirection: "row", justifyContent: "space-around" }}>
            {([1, 15, 31] as const).map((n) => (
              <Action
                id={`anchor-${n}`}
                variant="inline"
                label={n === 31 ? tr("月末") : n === 15 ? tr("15 日") : tr("1 日")}
                run={() =>
                  proposed.set({ field: "due", day: upcomingAnchor(data.today, n), anchor: n })
                }
              />
            ))}
          </View>
        </If>
        <Calendar
          mode="day"
          earliest={proposed()?.field === "end" && due() > data.today ? due() : data.today}
          value={proposed()?.day}
          onChange={(day) =>
            proposed.set({ field: proposed()?.field ?? "due", day, anchor: Number(day.slice(8)) })
          }
        />
      </If>
    </TaskSheet>
  );
}
