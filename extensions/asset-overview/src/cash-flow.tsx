import { type AssetPageProps, actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import {
  ActionRow,
  assetDate,
  Caption,
  HistoryDisclosure,
  InfoRow,
  MoneyMetric,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { ChartRange } from "naviwealth-sdk/charts/range";
import { ReadoutSlot } from "naviwealth-sdk/charts/readout";
import { type Inspection, InteractiveTrend } from "naviwealth-sdk/charts/trend";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/money";
import { useInfiniteQuery, usePageGroup } from "naviwealth-sdk/queries";
import type { NaviExtension as N } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignText,
  Hairline,
  QueryContent,
  TaskSheet,
} from "naviwealth-sdk/ui";
import { computed, effect, linkedSignal, type Signal, signal, View } from "nsh";
import { chartAmount } from "./account";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";
import { useForecastPeriod } from "./layout";

const EXT = "asset-overview";
const periods = [
  { value: "7", label: tr("7 天") },
  { value: "30", label: tr("30 天") },
  { value: "90", label: tr("90 天") },
] as const;
const providerLabel: Record<N.CashProvider, string> = {
  ready: tr("管理固定收付"),
  pending: tr("正在核对收付计划…"),
  missing: tr("从扩展商店添加固定收付"),
  disabled: tr("启用固定收付"),
  permission: tr("允许固定收付计入预测"),
  update: tr("更新固定收付"),
  failed: tr("检查固定收付扩展"),
  conflict: tr("请选择一个收付计划来源"),
};

const eventKind: Record<N.CashEventKind, string> = {
  income: tr("固定收入"),
  expense: tr("固定支出"),
  repayment: tr("计划还款"),
  debt: tr("到期还款"),
  "card-purchase": tr("信用卡消费 · 待设还款计划"),
  unbilled: tr("未出账预估"),
};

function eventAmount(event: N.CashEvent) {
  return event.minor === null
    ? tr("待核对")
    : formatNativeAmount(event.minor, event.currency, true);
}
function destination(event: N.CashEvent, unassigned: boolean): N.Command {
  if (event.plan_key) {
    return { type: "open-cash-plan", key: event.plan_key };
  }
  if (event.debt) {
    return unassigned || event.kind === "card-purchase"
      ? { type: "account-action", id: event.debt, target: { type: "manage-plan" } }
      : { type: "open-account", id: event.debt };
  }
  return { type: "open-asset-tool", tool: "fixed-plans" };
}

function Events(props: {
  data: AssetPages<N.CashEvent>;
  today: string;
  id: "flow-event" | "unassigned-event";
  day?: string;
}) {
  const visible = () =>
    props.day
      ? props.data
          .items()
          .filter(
            (item) =>
              item.day === props.day || (props.day === props.today && item.day < props.today),
          )
      : props.data.items();
  return (
    <ContinuousList
      testID={props.id}
      items={visible()}
      resource={props.data}
      empty={props.day ? <Caption text={tr("当天没有预计收付。")} /> : undefined}
      autoLoad={false}
      keyExtractor={(e, i) => `${i}:${e.day}:${e.name}`}
    >
      {(row, i) => (
        <ActionRow
          id={`${props.id}-${i()}`}
          label={row().name}
          subtitle={
            row().day < props.today
              ? `${assetDate(row().day)} · ${tr("已到期")}`
              : props.day
                ? eventKind[row().kind]
                : `${assetDate(row().day)} · ${eventKind[row().kind]}`
          }
          value={eventAmount(row())}
          run={destination(row(), props.id === "unassigned-event")}
        />
      )}
    </ContinuousList>
  );
}

function AccountPicker(props: {
  data: AssetPages<N.CashAccount>;
  selected: string;
  open: Signal<boolean>;
  choose: (id: string) => void;
}) {
  const value = (row: N.CashAccount) =>
    row.closing_minor === null ? row.currency : formatNativeAmount(row.closing_minor, row.currency);
  const detail = (row: N.CashAccount) =>
    row.gap
      ? tr("%{date} 预计缺 %{gap}", {
          date: assetDate(row.gap.day),
          gap: displayAmount(String(-BigInt(row.gap.minor)), row.currency),
        })
      : !row.checked_day
        ? tr("待核对余额")
        : row.closing_minor === null
          ? tr("有待核对的还款金额")
          : tr("预计期末余额");
  return (
    <TaskSheet
      open={props.open()}
      id="flow-picker"
      mode="compact"
      closeLabel={tr("关闭")}
      title={tr("选择资金账户")}
      close={() => props.open.set(false)}
    >
      <ContinuousList
        items={props.data.items()}
        resource={props.data}
        autoLoad={false}
        testID="flow-account-options"
        keyExtractor={(a) => a.id}
      >
        {(a, i) => (
          <ActionRow
            label={a().name}
            id={`flow-account-${i()}`}
            value={value(a())}
            subtitle={detail(a())}
            disabled={props.selected === a().id}
            run={() => {
              props.open.set(false);
              props.choose(a().id);
            }}
          />
        )}
      </ContinuousList>
    </TaskSheet>
  );
}

function Projection(props: {
  row: N.CashAccount;
  data: N.CashFlowResult;
  cursor: Signal<Inspection | null>;
  selectedDay?: string;
  period: string;
  change: (v: string) => void;
}) {
  const key = () => `${props.row.id}/${props.data.today}/${props.data.through}`;
  const cursor = props.cursor;
  const index = computed(() => props.data.points.findIndex((p) => p.day === props.selectedDay));
  const selected = () => props.data.points[index()];
  const prior = () =>
    index() === 0 ? props.row.opening_minor : props.data.points[index() - 1]?.minor;
  const amount = (minor: string) => formatNativeAmount(minor, props.row.currency);
  const headline = () => {
    const point = selected();
    return point
      ? tr("%{day} 日终余额", { day: assetDate(point.day) })
      : tr("%{day} 预计余额", { day: assetDate(props.data.through) });
  };
  const plot = computed(() =>
    props.data.points.map(({ day, minor }) => ({
      day,
      value: chartAmount(minor),
      amount: amount(minor),
    })),
  );
  const safe = () => plot().every((p) => p.value !== null);
  const showCurve = () => props.row.count > 0 && props.row.closing_minor !== null && safe();
  const inspect = (day: string) => cursor.set({ key: key(), day });
  const gapAtLow = () => props.row.gap?.day === props.row.low?.day;
  return (
    <Stack gap={4}>
      <If
        when={!!props.row.checked_day}
        else={
          <ActionRow
            id="forecast-check"
            label={tr("核对余额后查看预测")}
            run={{ type: "account-action", id: props.row.id, target: { type: "check-balance" } }}
          />
        }
      >
        <ReadoutSlot variant="subhead">
          <DesignText variant="subhead" tone="muted">
            {headline()}
          </DesignText>
        </ReadoutSlot>
        <ReadoutSlot variant="display">
          <MoneyMetric
            scale="display"
            testID="forecast-amount"
            currency={props.row.currency}
            minor={selected()?.minor ?? props.row.closing_minor}
          />
        </ReadoutSlot>
        <If when={showCurve()}>
          <InteractiveTrend
            height={164}
            compact
            points={plot()}
            label={tr("预计日终余额")}
            resetLabel={tr("回到期末")}
            headline={cursor}
            selectionKey={key()}
            reference={
              props.row.low && BigInt(props.row.low.minor) < 0n
                ? { value: 0, label: tr("零余额") }
                : undefined
            }
          />
        </If>
        <If when={props.row.closing_minor === null}>
          <Caption text={tr("有待核对的还款金额")} />
        </If>
      </If>
      <ChartRange
        controlKey="flow-days"
        label={tr("预测周期")}
        options={periods}
        value={props.period}
        onChange={props.change}
      />
      <If
        when={selected()}
        else={
          <>
            <If when={props.row.gap}>
              {(gap) => (
                <ActionRow
                  label={gapAtLow() ? tr("最低日终余额") : tr("首次缺口")}
                  id="flow-gap"
                  subtitle={
                    gapAtLow()
                      ? tr("%{day} · 首次缺口", { day: assetDate(gap().day) })
                      : assetDate(gap().day)
                  }
                  value={amount(gapAtLow() ? gap().minor : String(-BigInt(gap().minor)))}
                  valueTone="caution"
                  run={() => inspect(gap().day)}
                  disabled={!showCurve()}
                />
              )}
            </If>
            <If
              when={
                props.row.count > 0 && props.row.low?.day !== props.row.gap?.day
                  ? props.row.low
                  : null
              }
            >
              {(low) => (
                <ActionRow
                  id="flow-low"
                  label={tr("最低日终余额")}
                  subtitle={assetDate(low().day)}
                  value={amount(low().minor)}
                  valueTone={BigInt(low().minor) < 0n ? "caution" : undefined}
                  run={() => inspect(low().day)}
                  disabled={!showCurve()}
                />
              )}
            </If>
            <If when={props.row.opening_minor}>
              {(opening) => (
                <ActionRow
                  id="flow-start"
                  label={props.row.count > 0 ? tr("当前余额") : tr("余额依据")}
                  value={
                    props.row.count > 0
                      ? amount(opening())
                      : props.row.checked_day
                        ? assetDate(props.row.checked_day)
                        : undefined
                  }
                  subtitle={
                    props.row.count > 0 && props.row.checked_day
                      ? tr("余额依据 %{day}", { day: assetDate(props.row.checked_day) })
                      : undefined
                  }
                  run={{ type: "open-account", id: props.row.id }}
                />
              )}
            </If>
            <If when={props.row.reserved_minor !== "0"}>
              <InfoRow
                label={tr("资金预留")}
                value={amount(props.row.reserved_minor)}
                subtitle={tr("预留不从日终余额扣除")}
              />
            </If>
          </>
        }
      >
        <InfoRow
          label={index() === 0 ? tr("当前余额") : tr("上日余额")}
          value={prior() ? amount(String(prior())) : "—"}
        />
      </If>
      <If when={!safe()}>
        <Caption text={tr("金额超出图形精确范围，以下保留每日完整金额。")} />
        <Each of={props.data.points} key={(p) => p.day}>
          {(p) => <InfoRow label={assetDate(p().day)} value={amount(p().minor)} />}
        </Each>
      </If>
    </Stack>
  );
}

export function CashFlowScreen(props: AssetPageProps & { id: string; day: string }) {
  const account = signal(props.id);
  const picker = signal(false);
  const other = signal(false);
  const native = useCommand(EXT, props);
  const { value: days, set: changePeriod, ready } = useForecastPeriod(() => props.scope);
  const first = { offset: 0, limit: 8 };
  const request = (part: "accounts" | "events" | "unassigned", page: N.PageRequest): N.Query => ({
    type: "cash-flow",
    id: account(),
    days: Number(days()),
    accounts: part === "accounts" ? page : first,
    events: part === "events" ? page : first,
    unassigned: part === "unassigned" ? page : first,
  });
  const data = usePageGroup<N.CashFlowResult>(
    EXT,
    () => props.scope,
    () => request("events", first),
    () => props.active !== false && ready(),
    first.limit,
    account,
  );
  // The priority order picks one initial account. A period or balance
  // change must never switch wallets on the owner.
  effect(() => {
    const result = data.data();
    if (!account() && result?.selected && result.provider !== "pending") {
      account.set(result.selected.id);
    }
  });
  const series = computed(() => {
    const result = data.display();
    return result?.selected ? `${result.selected.id}/${result.today}/${result.through}` : undefined;
  });
  let initialDay = props.day;
  const cursor = linkedSignal<Inspection | null>(() => {
    const key = series();
    if (!key || !initialDay) {
      return null;
    }
    const day = initialDay;
    initialDay = "";
    return { key, day };
  });
  const selectedDay = computed(() => {
    const point = cursor();
    const result = data.display();
    return point &&
      point.key === series() &&
      result?.selected?.closing_minor != null &&
      result.selected.count > 0 &&
      result.points.some((p) => p.day === point.day)
      ? point.day
      : undefined;
  });
  const accounts = data.collection(
    (d) => d.accounts,
    (p) => request("accounts", p),
  );
  const events = data.collection(
    (d) => d.events,
    (p) => request("events", p),
  );
  const unassigned = data.collection(
    (d) => d.unassigned,
    (p) => request("unassigned", p),
  );
  // Most periods are already fully loaded. For longer schedules ask for
  // the selected day, never filter a partial page into a false empty state.
  const remoteDay = () => (selectedDay() && events.hasMore() ? selectedDay() : undefined);
  const byDay = useInfiniteQuery<N.CashFlowResult, N.CashEvent>(
    EXT,
    () => props.scope,
    (page) =>
      remoteDay()
        ? {
            type: "cash-flow",
            id: account(),
            days: Number(days()),
            event_day: remoteDay(),
            accounts: first,
            events: page,
            unassigned: first,
          }
        : null,
    () => props.active !== false && !!remoteDay(),
    first.limit,
    (d) => d.events,
  );
  const attention = (state: N.CashProvider) => state !== "ready" && state !== "missing";
  const Source = (props: { state: N.CashProvider }) => (
    <ActionRow
      id="flow-fixed"
      label={providerLabel[props.state]}
      disabled={props.state === "pending"}
      run={{ type: "open-asset-tool", tool: "fixed-plans" }}
    />
  );
  return actionOwner(props, native, () => (
    <QueryContent
      query={data}
      render={(result) => (
        <Stack gap={14} testID="native-assets-forecast">
          <If when={attention(result().provider)}>
            <Source state={result().provider} />
          </If>
          <If when={result().provider !== "pending"}>
            <If
              when={result().selected}
              else={
                <ActionRow
                  id="flow-choose"
                  label={result().accounts.total ? tr("选择资金账户") : tr("新建账户")}
                  run={
                    result().accounts.total
                      ? () => picker.set(true)
                      : { type: "open-asset-tool", tool: "create-account" }
                  }
                />
              }
            >
              {(row) => (
                <Stack gap={8}>
                  <If
                    when={result().accounts.total > 1}
                    else={
                      <DesignText variant="headline">
                        {row().name} · {row().currency}
                      </DesignText>
                    }
                  >
                    <ActionRow
                      id="flow-choose"
                      label={row().name}
                      value={row().currency}
                      run={() => picker.set(true)}
                    />
                  </If>
                  <Projection
                    row={row()}
                    data={result()}
                    period={days()}
                    cursor={cursor}
                    selectedDay={selectedDay()}
                    change={(v) => void changePeriod(v, native.error.set)}
                  />
                </Stack>
              )}
            </If>
            <If
              when={
                result().accounts.total > 1 && result().selected?.gap ? result().selected : null
              }
            >
              {(row) => (
                <ActionRow
                  id="flow-transfer"
                  label={tr("记录转入")}
                  run={{ type: "fund-account", id: row().id, days: Number(days()) }}
                />
              )}
            </If>
            <If when={result().unassigned.total > 0}>
              <HistoryDisclosure
                title={tr("%{n} 笔收付未计入预测", { n: result().unassigned.total })}
                id="flow-unassigned"
                expanded={other()}
                toggle={() => other.set(!other())}
              >
                <Events id="unassigned-event" data={unassigned} today={result().today} />
              </HistoryDisclosure>
            </If>
            <If when={result().selected}>
              {(row) => (
                <Stack gap={2}>
                  <Hairline />
                  <If when={row().count > 0} else={<Caption text={tr("期间没有预计收付。")} />}>
                    <View
                      style={{
                        flexDirection: "row",
                        alignItems: "center",
                        justifyContent: "space-between",
                        flexWrap: "wrap",
                        gap: 8,
                      }}
                    >
                      <DesignText variant="headline">
                        {selectedDay() ? tr("当日收付") : tr("预计收付")}
                      </DesignText>
                      <If when={data.data() && selectedDay()}>
                        {(day) => (
                          <Action
                            id="ask-forecast"
                            variant="inline"
                            label={tr("问问这一天")}
                            run={() =>
                              native.run({
                                type: "ask-asset",
                                question: {
                                  type: "forecast",
                                  id: row().id,
                                  day: day(),
                                  days: Number(days()),
                                },
                                from: result().today,
                                to: result().today,
                                currency: row().currency,
                              })
                            }
                          />
                        )}
                      </If>
                    </View>
                    <If
                      when={!!remoteDay()}
                      else={
                        <Events
                          id="flow-event"
                          data={events}
                          today={result().today}
                          day={selectedDay()}
                        />
                      }
                    >
                      <QueryContent
                        query={byDay}
                        render={() => (
                          <Events
                            id="flow-event"
                            data={byDay}
                            today={result().today}
                            day={selectedDay()}
                          />
                        )}
                      />
                    </If>
                  </If>
                </Stack>
              )}
            </If>
            <Stack gap={2}>
              <Hairline />
              <If when={!attention(result().provider)}>
                <Source state={result().provider} />
              </If>
              <If
                when={
                  result().accounts.total > 1 && !result().selected?.gap ? result().selected : null
                }
              >
                {(row) => (
                  <ActionRow
                    id="flow-transfer"
                    label={tr("转账")}
                    run={{ type: "fund-account", id: row().id, days: Number(days()) }}
                  />
                )}
              </If>
            </Stack>
          </If>
          <AccountPicker
            data={accounts}
            open={picker}
            selected={result().selected?.id ?? ""}
            choose={account.set}
          />
        </Stack>
      )}
    />
  ));
}
