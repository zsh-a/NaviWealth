import type { NativePageProps } from "naviwealth-sdk/runtime";
import { type NativeData, setPreference } from "naviwealth-sdk/storage";
import {
  Action,
  DateField,
  DesignText,
  FocusBand,
  fieldStyle,
  Hairline,
  Note,
  outcomeHaptic,
  palette,
  Tabs,
} from "naviwealth-sdk/ui";
import { fontScale, signal, View, windowSize } from "nsh";
import { Input } from "nsh/base";
import { tr } from "./i18n";
import {
  type Bill,
  type Cycle,
  decimal,
  type FlowKind,
  type FundingAccount,
  hash,
  nextDate,
  type Plan,
  parseMinor,
  readPlans,
  savedPlan,
  validPlan,
  yuan,
} from "./model";

export function cadence(c: Cycle) {
  return c === 1 ? tr("每月") : c === 3 ? tr("每季度") : tr("每年");
}
export function accountName(s: string) {
  return s.slice(s.indexOf(":") + 1);
}

export type Draft = { bill: Bill | null; data: NativeData };
export function Editor(
  props: NativePageProps & {
    accounts: readonly FundingAccount[];
    more: () => void;
    hasMore: boolean;
    draft: Draft;
    close: () => void;
  },
) {
  const { bill, data } = props.draft;
  const p = palette();
  const kind = signal<FlowKind>(bill?.kind ?? "expense");
  const reserve = signal(bill?.reserve ?? false);
  const account = signal(bill?.account ?? null);
  const picking = signal(false);
  const name = signal(bill?.name ?? "");
  const amount = signal(bill ? decimal(bill.minor) : "");
  const cycle = signal<Cycle>(bill?.cycle ?? 1);
  const due = signal(bill?.due ?? data.today);
  const anchor = signal(bill?.anchor ?? Number(data.today.slice(8)));
  const problem = signal("");
  const busy = signal(false);
  const deleting = signal(false);
  const candidate = bill?.status === "candidate";
  const inactive = bill?.state === "paused" || bill?.state === "ignored";
  const title = !bill ? tr("新增计划") : candidate ? tr("确认固定支出") : tr("编辑计划");
  const attempted = signal(false);
  const nameInvalid = () =>
    !name().trim() || name().trim().length > 80 || /\p{Cc}/u.test(name().trim());
  const unchanged = () =>
    bill?.status === "active" &&
    name().trim() === bill.name &&
    parseMinor(amount()) === bill.minor &&
    cycle() === bill.cycle &&
    due() === bill.due &&
    anchor() === bill.anchor &&
    account() === bill.account &&
    kind() === (bill.kind ?? "expense") &&
    (kind() === "expense" && reserve()) === (bill.reserve ?? false);
  const narrow = () => windowSize().width / fontScale() < 350;
  const input = (numeric = false) => ({
    ...fieldStyle(p(), numeric),
    flex: 1,
    minWidth: 0,
    paddingHorizontal: 0,
    backgroundColor: "transparent",
    textAlign: numeric || !narrow() ? ("right" as const) : ("left" as const),
  });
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
      plans[key] = savedPlan(plan);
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
    const label = name().trim();
    const minor = parseMinor(amount());
    attempted.set(true);
    problem.set("");
    if (nameInvalid() || minor === null || due() < data.today) {
      outcomeHaptic(false);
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
    const payee = bill?.payee ?? (kind() === "expense" && account() ? label : null);
    if (
      payee &&
      Object.entries(existing).some(
        ([id, plan]) =>
          id !== bill?.key && validPlan(plan) && plan.payee === payee && plan.account === account(),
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
    const preserve =
      validPlan(original) &&
      bill?.due === due() &&
      bill.cycle === cycle() &&
      bill.minor === minor &&
      original.account === account() &&
      original.payee === payee;
    store(key, {
      name: label,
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
  return (
    <View style={{ gap: 16 }}>
      <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
        <DesignText variant="title">{title}</DesignText>
        <Action
          id="cancel"
          label={tr("取消")}
          variant="quiet"
          run={props.close}
          disabled={busy()}
        />
      </View>
      {!bill?.payee && (
        <Tabs
          label={tr("计划类型")}
          selected={kind()}
          options={[
            { value: "expense", id: "kind-expense", label: tr("支出") },
            { value: "income", id: "kind-income", label: tr("收入") },
            { value: "repayment", id: "kind-repayment", label: tr("信用卡还款") },
          ]}
          onChange={(v) => kind.set(v as FlowKind)}
        />
      )}
      {bill?.payee && (
        <FocusBand gap={6}>
          <DesignText variant="callout">
            {[bill.payee, bill.account ? accountName(bill.account) : ""]
              .filter(Boolean)
              .join(" · ")}
          </DesignText>
          {bill.last && (
            <Note>
              {tr("最近扣款 %{date} · %{amount}", { date: bill.last, amount: yuan(bill.minor) })}
            </Note>
          )}
          {bill.previous !== undefined && (
            <Note>{tr("原金额 %{v}，请核对新金额。", { v: yuan(bill.previous) })}</Note>
          )}
        </FocusBand>
      )}
      <View style={{ gap: 4 }}>
        <View
          style={{
            flexDirection: narrow() ? "column" : "row",
            alignItems: narrow() ? "stretch" : "center",
            columnGap: 10,
          }}
        >
          <DesignText tone="muted">{tr("名称")}</DesignText>
          <Input
            accessibilityLabel={tr("计划名称")}
            value={name()}
            maxLength={80}
            placeholder={tr("例如房租、工资、信用卡")}
            onChange={(e) => {
              name.set(e.value);
              problem.set("");
            }}
            style={{ ...input(), flex: narrow() ? undefined : 1 }}
          />
        </View>
        <Hairline />
        <If when={attempted() && nameInvalid()}>
          <Note error>{tr("请填写名称，最多 80 个字符。")}</Note>
        </If>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 10 }}>
          <DesignText tone="muted">{tr("每次金额（元）")}</DesignText>
          <Input
            accessibilityLabel={tr("每次金额")}
            value={amount()}
            maxLength={16}
            placeholder="0.00"
            onChange={(e) => {
              amount.set(e.value);
              problem.set("");
            }}
            keyboardType="decimal-pad"
            style={input(true)}
          />
        </View>
        <Hairline />
        <If when={attempted() && parseMinor(amount()) === null}>
          <Note error>{tr("请输入大于零的人民币金额，最多两位小数。")}</Note>
        </If>
      </View>
      {!bill?.payee && (
        <View style={{ gap: 4 }}>
          <Action
            id="funding"
            variant="inline"
            label={account() ? accountName(account() ?? "") : tr("关联收付账户")}
            run={() => picking.set(!picking())}
          />
          <If when={picking()}>
            <Action
              id="unassigned"
              label={tr("不指定账户")}
              run={() => {
                account.set(null);
                picking.set(false);
              }}
            />
            <Each
              of={props.accounts.filter(
                (a) => a.currency === "CNY" && !a.archived && a.kind === "asset",
              )}
              key={(a) => a.id}
            >
              {(a, i) => (
                <Action
                  id={`funding-${i()}`}
                  label={a().name}
                  run={() => {
                    account.set(a().id);
                    picking.set(false);
                  }}
                />
              )}
            </Each>
            {props.hasMore && <Action id="more-accounts" label={tr("查看更多")} run={props.more} />}
            {!data.permissions.includes("read-portfolio") && (
              <Note>{tr("允许读取资产后可选择账户。")}</Note>
            )}
          </If>
          <If when={kind() === "expense" && !!account()}>
            <Note>{tr("按名称与账户匹配扣款日前后 3 天的支出。")}</Note>
          </If>
        </View>
      )}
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
      <View style={{ gap: 6 }}>
        <Note>{tr("下次收付日")}</Note>
        <DateField
          testID="bill-date"
          label={tr("下次收付日")}
          value={due()}
          earliest={data.today}
          onChange={(date) => {
            due.set(date);
            anchor.set(Number(date.slice(8)));
          }}
        />
        <If when={attempted() && due() < data.today}>
          <Note error>{tr("请选择今天或之后的收付日。")}</Note>
        </If>
        {bill && !candidate && (
          <Action
            label={due() < data.today ? tr("顺延至下期") : tr("本期已处理，顺延一次")}
            id="advance"
            variant="inline"
            feedback="selection"
            run={() => {
              let day = due();
              do {
                day = nextDate(day, cycle(), anchor());
              } while (day < data.today);
              due.set(day);
            }}
          />
        )}
        <Note>{tr("只管理计划和提醒，不会自动记账。")}</Note>
        <If when={kind() !== "expense" || (!account() && !bill?.payee)}>
          <Note>{tr("收付完成后，请手动顺延计划。")}</Note>
        </If>
      </View>
      {!!problem() && <Note error>{problem()}</Note>}
      <Action
        primary
        feedback="none"
        id="save-plan"
        label={candidate ? tr("确认加入") : inactive ? tr("恢复计划") : tr("保存计划")}
        disabled={busy() || unchanged()}
        run={save}
      />
      {bill &&
        (candidate ? (
          <Action
            id="ignore"
            label={tr("忽略此商户的建议")}
            run={() => store(bill.key, { ...bill, state: "ignored" })}
          />
        ) : (
          <View style={{ gap: 4 }}>
            {!inactive && (
              <Action
                id="pause"
                label={tr("暂停计划")}
                run={() => store(bill.key, { ...bill, state: "paused" })}
              />
            )}
            <Action
              id="delete"
              label={deleting() ? tr("确认移除，不影响账本") : tr("移除计划")}
              run={() => (deleting() ? store(bill.key, null) : deleting.set(true))}
            />
          </View>
        ))}
    </View>
  );
}
