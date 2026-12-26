import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate, civilRange } from "naviwealth-sdk/format";
import { useQuery } from "naviwealth-sdk/queries";
import type { PageScope } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  Calendar,
  DesignIcon,
  DesignText,
  LineInput,
  Note,
  PillSwitch,
  TaskSheet,
} from "naviwealth-sdk/ui";
import { batch, cleanup, computed, effect, fontScale, signal, View, windowSize } from "nsh";
import { Choices, SavedFilters } from "./filter-choices";
import { dates, periodName } from "./filter-labels";
import {
  bounds,
  type Comparison,
  type Field,
  fieldName,
  HISTORY_DAYS,
  inputs,
  type Money,
  type Period,
  type Preset,
  rolling,
  type Selection,
} from "./filter-model";
import { tr } from "./i18n";
import { ID, type Kind, queryKinds } from "./queries";

export function FilterSheet(props: {
  initial: Selection;
  kind: Kind;
  focus: boolean;
  today: string;
  scope: PageScope;
  search: string;
  weightsOnly: boolean;
  close: () => void;
  apply: (value: Preset) => void;
}) {
  const period = signal(props.initial.period);
  const start = signal(props.initial.start);
  const end = signal(props.initial.end);
  const expanded = signal(false);
  // Keep the last complete interval until the second endpoint is chosen.
  const pending = signal<string | undefined>(undefined);
  const custom = () => expanded() || !!start();
  const incomplete = () => expanded() && (!start() || !!pending());
  function closeCalendar() {
    expanded.set(false);
    pending.set(undefined);
  }
  function preset(days: Period) {
    closeCalendar();
    start.set(undefined);
    end.set(undefined);
    period.set(days);
  }
  const pickRange = (day: string) => {
    const first = pending();
    if (!first) {
      pending.set(day);
      return;
    }
    batch(() => {
      const [from, to] = [first, day].sort();
      start.set(from);
      end.set(to);
      pending.set(undefined);
    });
  };
  const rangeLabel = () => {
    const first = pending() ?? start();
    if (!first) {
      return tr("选择开始日期");
    }
    const last = end();
    if (pending() || !last) {
      return `${civilDate(first, undefined, false, !first.startsWith(props.today.slice(0, 4)))} – ${tr("选择结束日期")}`;
    }
    return civilRange({ from: first, to: last }, !last.startsWith(props.today.slice(0, 4)));
  };
  const picker = signal<Field | null>(null);
  const accountId = signal(props.initial.money?.account_id);
  const categoryId = signal(props.initial.money?.category_id);
  const account = signal(props.initial.money?.account ?? "");
  const category = signal(props.initial.money?.category ?? "");
  const currency = signal<Money["currency"]>(props.initial.money?.currency);
  const amounts = inputs(props.initial);
  const comparison = signal<Comparison>(props.initial.comparison ?? "range");
  const low = signal(amounts.low);
  const high = signal(amounts.high);
  const earliest = () => shiftDay(props.today, 1 - HISTORY_DAYS);
  const interval = computed(() => dates(props.today, period()));
  const to = () => end() ?? interval().to;
  const from = () => {
    if (props.focus) {
      return to();
    }
    const first = start() ?? interval().from;
    // biome-ignore lint/complexity/useMathMinMax: ISO dates are strings.
    return first < earliest() ? earliest() : first;
  };
  const money = computed<Money | null | undefined>(() => {
    const range = bounds(comparison(), low(), high());
    if (range === null) {
      return null;
    }
    const amount = !!(range.min_minor || range.max_minor);
    if (
      !amount &&
      !accountId() &&
      !categoryId() &&
      !account().trim() &&
      !category().trim() &&
      !currency()
    ) {
      return undefined;
    }
    return {
      account_id: accountId(),
      category_id: categoryId(),
      account: account().trim() || undefined,
      category: category().trim() || undefined,
      currency: currency() ?? (amount ? "CNY" : undefined),
      ...range,
    };
  });
  const selection = (): Preset => ({
    period: period(),
    start: start(),
    end: end(),
    money: money() ?? undefined,
    comparison: money()?.min_minor || money()?.max_minor ? comparison() : undefined,
    kind: money() ? "transaction" : props.kind,
    search: props.search,
    weightsOnly: props.weightsOnly,
  });
  const preview = () => ({
    incomplete: incomplete(),
    from: from(),
    to: to(),
    money: money(),
    kind: props.kind,
    search: props.search,
  });
  const settled = signal(preview());
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  effect(() => {
    const next = preview();
    clearTimeout(timer);
    timer = setTimeout(() => settled.set(next), 180);
  });
  const matches = useQuery<NaviExtension.RecordsResult>(
    ID,
    () => props.scope,
    () => {
      const q = settled();
      if (q.money === null || q.incomplete) {
        return null;
      }
      return {
        type: "records",
        kinds: q.money ? ["transaction"] : queryKinds(q.kind),
        from: q.from,
        to: q.to,
        search: q.search || null,
        weights_only: props.weightsOnly,
        money: q.money,
        page: { offset: 0, limit: 1 },
      };
    },
  );
  const count = () =>
    JSON.stringify(preview()) === JSON.stringify(settled())
      ? matches.data()?.page.total
      : undefined;
  function reset() {
    if (!props.focus) {
      preset(HISTORY_DAYS);
    }
    accountId.set(undefined);
    categoryId.set(undefined);
    comparison.set("range");
    account.set("");
    category.set("");
    low.set("");
    high.set("");
    currency.set(undefined);
  }
  const stacked = () => windowSize().width / fontScale() < 330;
  const field = (id: string, label: string, value: typeof low) => (
    <View style={{ flex: stacked() ? undefined : 1, minWidth: 0, gap: 8 }}>
      <DesignText variant="subhead" tone="muted">
        {label}
      </DesignText>
      <LineInput
        testID={`filter-${id}`}
        label={label}
        value={value()}
        onChange={value.set}
        maxLength={20}
        placeholder={tr("不限")}
        numeric
      />
    </View>
  );
  return (
    <TaskSheet
      step={!!picker()}
      closeLabel={picker() ? tr("返回") : tr("关闭")}
      mode="compact"
      id="filter-panel"
      open
      title={
        picker() === "account" ? tr("账户") : picker() === "category" ? tr("分类") : tr("筛选")
      }
      close={picker() ? () => picker.set(null) : props.close}
      onBack={picker() ? () => picker.set(null) : expanded() ? closeCalendar : undefined}
      footer={
        !picker() && (
          <View
            style={{
              flexDirection: "row",
              gap: 12,
              alignItems: "center",
            }}
          >
            <Action label={tr("重置")} variant="inline" id="reset-filters" run={reset} />
            <View style={{ flex: 1 }}>
              <Action
                primary
                id="apply-filters"
                disabled={incomplete() || money() === null}
                label={
                  incomplete() || count() === undefined
                    ? tr("应用筛选")
                    : tr("查看 %{n} 条记录", { n: count() })
                }
                run={() => props.apply(selection())}
              />
            </View>
          </View>
        )
      }
    >
      <If when={picker()}>
        {(type) => (
          <Choices
            scope={props.scope}
            field={type()}
            from={from()}
            to={to()}
            id={type() === "account" ? accountId() : categoryId()}
            keyword={type() === "account" ? account() : category()}
            choose={(id, keyword) =>
              batch(() => {
                const bank = type() === "account";
                (bank ? accountId : categoryId).set(id);
                (bank ? account : category).set(keyword ?? "");
                picker.set(null);
              })
            }
          />
        )}
      </If>
      <If when={!picker()}>
        {!props.focus && !expanded() && (
          <SavedFilters
            scope={props.scope}
            earliest={earliest()}
            today={props.today}
            selection={incomplete() || money() === null ? null : selection()}
            choose={props.apply}
          />
        )}
        {!props.focus && (
          <>
            <View
              style={{
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "space-between",
                flexWrap: "wrap",
                gap: 8,
              }}
            >
              <DesignText variant="headline">{tr("日期范围")}</DesignText>
              <Action
                id="period-custom"
                label={
                  expanded()
                    ? incomplete()
                      ? tr("取消")
                      : tr("收起")
                    : start()
                      ? rangeLabel()
                      : typeof period() === "number" && period() !== HISTORY_DAYS
                        ? periodName(period())
                        : tr("更多日期")
                }
                variant="inline"
                leading={!expanded() && <DesignIcon icon="calendar" size={17} tone="accent" />}
                run={() => (expanded() ? closeCalendar() : expanded.set(true))}
              />
            </View>
            <If when={!expanded()}>
              <PillSwitch
                label={tr("日期范围")}
                idPrefix="period"
                stretch
                options={([HISTORY_DAYS, "week", "month", "last-month"] as const).map((v) => ({
                  value: v === HISTORY_DAYS ? "all" : String(v),
                  label: periodName(v),
                  accessibilityLabel: v === HISTORY_DAYS ? tr("全部日期") : periodName(v),
                }))}
                selected={
                  custom() ? "custom" : period() === HISTORY_DAYS ? "all" : String(period())
                }
                onChange={(v) => preset(v === "all" ? HISTORY_DAYS : (v as Period))}
              />
            </If>
            <If when={expanded()}>
              <PillSwitch
                label={tr("最近")}
                idPrefix="period"
                stretch
                options={rolling.map((days) => ({
                  value: String(days),
                  label: tr("%{days}天", { days }),
                  accessibilityLabel: tr("近 %{days} 天", { days }),
                }))}
                selected={custom() ? "custom" : String(period())}
                onChange={(v) => preset(Number(v))}
              />
              <View testID="filter-range" style={{ gap: 4 }}>
                <DesignText variant="callout" tone={incomplete() ? "muted" : "accent"} numeric>
                  {rangeLabel()}
                </DesignText>
                <Calendar
                  mode="range"
                  value={pending() ?? start()}
                  through={pending() ? undefined : end()}
                  earliest={earliest()}
                  latest={props.today}
                  onChange={pickRange}
                />
              </View>
            </If>
          </>
        )}
        {!expanded() && (props.kind === "all" || props.kind === "transaction") && (
          <>
            <View>
              <ActionRow
                label={tr("账户")}
                value={accountId() ? fieldName(accountId() ?? "") : account() || tr("不限")}
                id="filter-account"
                run={() => picker.set("account")}
              />
              <ActionRow
                label={tr("分类")}
                value={categoryId() ? fieldName(categoryId() ?? "") : category() || tr("不限")}
                id="filter-category"
                run={() => picker.set("category")}
              />
            </View>
            <PillSwitch
              label={tr("币种")}
              idPrefix="filter-currency"
              stretch
              options={["all", "CNY", "USD", "HKD"].map((code) => ({
                value: code,
                label: code === "all" ? tr("全部") : code,
              }))}
              selected={currency() ?? (low() || high() ? "CNY" : "all")}
              onChange={(code) => {
                if (code === "all") {
                  low.set("");
                  high.set("");
                  currency.set(undefined);
                } else {
                  currency.set(code as Money["currency"]);
                }
              }}
            />
            <PillSwitch
              label={tr("金额")}
              idPrefix="amount"
              stretch
              selected={comparison()}
              options={[
                { value: "range", label: tr("区间") },
                { value: "exact", label: tr("等于") },
                { value: "above", label: tr("大于") },
                { value: "below", label: tr("小于") },
              ]}
              onChange={(v) => {
                comparison.set(v as Comparison);
                high.set("");
              }}
            />
            <View style={{ flexDirection: stacked() ? "column" : "row", gap: 12 }}>
              {field("min", comparison() === "range" ? tr("最低金额") : tr("金额"), low)}
              {comparison() === "range" && field("max", tr("最高金额"), high)}
            </View>
            {money() === null && (
              <Note error>
                {comparison() === "range"
                  ? tr("金额最多两位小数，最低金额不能大于最高金额。")
                  : tr("请输入有效金额，最多两位小数。")}
              </Note>
            )}
          </>
        )}
        {matches.error() && <Note error>{matches.error()}</Note>}
      </If>
    </TaskSheet>
  );
}
