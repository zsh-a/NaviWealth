import type { NativePageProps } from "naviwealth-sdk/runtime";
import { type NativeData, setPreference } from "naviwealth-sdk/storage";
import {
  Action,
  DateField,
  DesignText,
  FocusBand,
  Note,
  outcomeHaptic,
  palette,
  Tabs,
  textStyle,
} from "naviwealth-sdk/ui";
import { signal, View } from "nsh";
import { Input } from "nsh/base";
import { tr } from "./i18n";
import {
  type Bill,
  type Cycle,
  decimal,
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
export function Editor(props: NativePageProps & { draft: Draft; close: () => void }) {
  const { bill, data } = props.draft;
  const p = palette();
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
  const title = !bill ? tr("新增固定支出") : candidate ? tr("确认固定支出") : tr("编辑计划");
  const fieldStyle = () => ({
    ...textStyle("body"),
    minHeight: 48,
    paddingHorizontal: 14,
    paddingVertical: 10,
    borderRadius: 14,
    backgroundColor: p().track,
    color: p().ink,
    placeholderColor: p().muted,
    caretColor: p().accentInk,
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
    if (!label || label.length > 80 || /\p{Cc}/u.test(label)) {
      failed(tr("请填写名称，最多 80 个字符。"));
      return;
    }
    if (minor === null) {
      failed(tr("请输入大于零的人民币金额，最多两位小数。"));
      return;
    }
    if (due() < data.today) {
      failed(tr("请选择今天或之后的扣款日。"));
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
    let key = bill?.key;
    if (!key) {
      let index = 0;
      do {
        key = `bill-${hash(["manual", label, index++])}`;
      } while (Object.hasOwn(existing, key));
    }
    store(key, {
      name: label,
      minor,
      cycle: cycle(),
      due: due(),
      anchor: anchor(),
      state: "active",
      payee: bill?.payee ?? null,
      account: bill?.account ?? null,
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
      <View style={{ gap: 6 }}>
        <Note>{tr("名称")}</Note>
        <Input
          accessibilityLabel={tr("支出名称")}
          value={name()}
          maxLength={80}
          placeholder={tr("例如房租、视频会员")}
          onChange={(e) => name.set(e.value)}
          style={fieldStyle()}
        />
      </View>
      <View style={{ gap: 6 }}>
        <Note>{tr("每次金额（元）")}</Note>
        <Input
          accessibilityLabel={tr("每次金额")}
          value={amount()}
          maxLength={16}
          placeholder="0.00"
          onChange={(e) => amount.set(e.value)}
          style={{ ...fieldStyle(), fontVariant: ["tabular-nums"] }}
        />
      </View>
      <Tabs
        label={tr("扣款周期")}
        selected={String(cycle())}
        options={([1, 3, 12] as const).map((n) => ({
          value: String(n),
          id: `cycle-${n}`,
          label: cadence(n),
        }))}
        onChange={(v) => cycle.set(Number(v) as Cycle)}
      />
      <View style={{ gap: 6 }}>
        <Note>{tr("下次扣款日")}</Note>
        <DateField
          testID="bill-date"
          label={tr("下次扣款日")}
          value={due()}
          earliest={data.today}
          onChange={(date) => {
            due.set(date);
            anchor.set(Number(date.slice(8)));
          }}
        />
        {bill && due() < data.today && (
          <Action
            label={tr("顺延至下期")}
            id="advance"
            variant="quiet"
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
      </View>
      {!!problem() && <Note error>{problem()}</Note>}
      <Action
        primary
        feedback="none"
        id="save-plan"
        label={candidate ? tr("确认加入") : inactive ? tr("恢复计划") : tr("保存计划")}
        disabled={busy()}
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
