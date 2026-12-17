import { NativePages } from "naviwealth/native";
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
  InfoRow,
  Metric,
  Note,
  PillSwitch,
  Section,
  SettingsGroup,
  Tabs,
  useLoadingHint,
} from "naviwealth-sdk/ui";
import { computed, Loading, type Signal, signal, View } from "nsh";
import { accountName, cadence, type Draft, Editor } from "./editor";
import { tr } from "./i18n";
import { type Bill, dayNumber, hash, snapshot, yuan } from "./model";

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
export function readSuggestions(data: NativeData): NaviExtension.Suggestion[] {
  const lead =
    leadOptions.find((option) => option.value === leadChoice(data.storage.leadDays ?? null))
      ?.days ?? 3;
  return snapshot(data)
    .active.map((item) => ({ ...item, days: dayNumber(item.due) - dayNumber(data.today) }))
    .filter((item) => item.days >= 0 && item.days <= lead)
    .sort((a, b) => a.days - b.days)
    .slice(0, 12)
    .map((item) => ({
      key: `due-${item.due}-${hash([item.name, item.minor, item.account, item.due])}`,
      title:
        item.days === 0
          ? tr("%{name} 预计今天扣款", { name: item.name })
          : tr("%{name} 预计 %{days} 天后扣款", { name: item.name, days: item.days }),
      subtitle: `${yuan(item.minor)} · ${item.due}`,
    }));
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

function detail(b: Bill) {
  const status =
    b.status === "candidate"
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
  return [status, cadence(b.cycle), b.account ? accountName(b.account) : ""]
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
function Overview(
  props: Props & {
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
      ? tr("只列出候选、变价和已过期的计划。确认前不计入合计。")
      : current() === "inactive"
        ? tr("暂停和忽略的项目不会提醒或计入合计。")
        : tr("还没有生效的计划，可手动添加房租、保险或会员费。");
  const limit = props.limit;
  const open = (bill: Bill | null) => props.edit({ bill, data: props.data });
  return (
    <View style={{ gap: 16 }}>
      <FocusBand gap={12}>
        <Metric
          label={tr("月均固定支出")}
          value={yuan(report().monthly)}
          scale="lead"
          caption={tr("全年 %{v} · %{n} 项生效", {
            v: yuan(report().annual),
            n: report().active.length,
          })}
        />
      </FocusBand>
      <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
        <DesignText variant="headline">{tr("支出计划")}</DesignText>
        <Action
          label={tr("新增")}
          id="add-plan"
          variant="quiet"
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
                  bill().status === "paused" || bill().status === "ignored" ? undefined : bill().due
                }
                run={() => open(bill())}
              />
            </View>
          )}
        </Each>
        <If when={items().length > limit()}>
          <Action
            id="more"
            variant="quiet"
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
  const filter = signal<Filter | null>(null);
  const limit = signal(12);
  const draft = signal<Draft | null>(null);
  return (
    <If when={resource.data()} else={resource.error() && <Note error>{resource.error()}</Note>}>
      {(data) => (
        <If
          when={draft()}
          else={
            <Overview {...props} data={data()} filter={filter} limit={limit} edit={draft.set} />
          }
        >
          {(editing) => (
            <Editor
              {...props}
              draft={editing()}
              close={() => {
                draft.set(null);
              }}
            />
          )}
        </If>
      )}
    </If>
  );
}

function Summary(props: Props) {
  const report = useReport(props);
  if (props.scope.type === "today") {
    const next = computed(() => report().active[0]?.due);
    const pending = computed(() => report().pending.length);
    return (
      <If when={!!next() || pending() > 0}>
        <OpenPlans
          extension={props.extension}
          label={next() ? tr("月均固定支出") : tr("固定支出")}
          subtitle={
            pending()
              ? tr("%{n} 项待确认", { n: pending() })
              : tr("下次扣款 %{date}", { date: next() ?? "" })
          }
          value={next() ? yuan(report().monthly) : undefined}
        />
      </If>
    );
  }
  if (props.scope.type === "account") {
    const bills = computed(() => [...report().active, ...report().pending, ...report().history]);
    return (
      <If when={bills().length > 0}>
        <Section title={tr("固定支出")}>
          <If when={report().active.length > 0}>
            <Note>{tr("月均 %{v}", { v: yuan(report().monthly) })}</Note>
          </If>
          <Each of={bills()} key={(bill) => bill.key}>
            {(bill) => (
              <InfoRow
                label={bill().name}
                subtitle={report().history.includes(bill()) ? tr("此前扣款") : detail(bill())}
                value={yuan(bill().minor)}
              />
            )}
          </Each>
          <OpenPlans extension={props.extension} label={tr("管理固定支出")} />
        </Section>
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
