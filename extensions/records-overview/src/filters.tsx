import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate, civilRange } from "naviwealth-sdk/format";
import { useQuery } from "naviwealth-sdk/queries";
import type { PageScope } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  Calendar,
  DesignIcon,
  DesignText,
  LineInput,
  Note,
  PillSwitch,
  TaskSheet,
} from "naviwealth-sdk/ui";
import { batch, cleanup, computed, effect, fontScale, signal, View, windowSize } from "nsh";
import { tr } from "./i18n";
import { ID, type Kind, queryKinds } from "./queries";

export const HISTORY_DAYS = 3660;
export type Money = NonNullable<Extract<NaviExtension.Query, { type: "records" }>["money"]>;
export type Selection = { period: number; start?: string; end?: string; money?: Money };
function decimal(value?: string) {
  if (!value) {
    return "";
  }
  const n = value.padStart(3, "0");
  return `${n.slice(0, -2)}.${n.slice(-2)}`;
}
function minor(raw: string) {
  if (!raw.trim()) {
    return undefined;
  }
  if (!/^\d{1,17}(?:\.\d{1,2})?$/.test(raw.trim())) {
    return null;
  }
  const [whole, fraction = ""] = raw.trim().split(".");
  const value = BigInt(whole + fraction.padEnd(2, "0"));
  return value > 9223372036854775808n ? null : String(value);
}

export function FilterSheet(props: {
  initial: Selection;
  kind: Kind;
  focus: boolean;
  today: string;
  scope: PageScope;
  search: string;
  weightsOnly: boolean;
  close: () => void;
  apply: (value: Selection) => void;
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
  function preset(days: number) {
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
  const account = signal(props.initial.money?.account ?? "");
  const category = signal(props.initial.money?.category ?? "");
  const currency = signal<Money["currency"]>(props.initial.money?.currency);
  const low = signal(decimal(props.initial.money?.min_minor));
  const high = signal(decimal(props.initial.money?.max_minor));
  const earliest = () => shiftDay(props.today, 1 - HISTORY_DAYS);
  const to = () => end() ?? props.today;
  const from = () => {
    if (props.focus) {
      return to();
    }
    const first = start() ?? shiftDay(to(), 1 - period());
    // biome-ignore lint/complexity/useMathMinMax: ISO dates are strings.
    return first < earliest() ? earliest() : first;
  };
  const money = computed<Money | null | undefined>(() => {
    const min = minor(low()),
      max = minor(high());
    if (min === null || max === null || (min && max && BigInt(min) > BigInt(max))) {
      return null;
    }
    if (!min && !max && !account().trim() && !category().trim() && !currency()) {
      return undefined;
    }
    return {
      account: account().trim() || undefined,
      category: category().trim() || undefined,
      currency: currency() ?? (min || max ? "CNY" : undefined),
      min_minor: min,
      max_minor: max,
    };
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
    account.set("");
    category.set("");
    low.set("");
    high.set("");
    currency.set(undefined);
  }
  const stacked = () => windowSize().width / fontScale() < 330;
  const field = (id: string, label: string, value: typeof low, numeric = false) => (
    <View style={{ flex: stacked() ? undefined : 1, minWidth: 0, gap: 8 }}>
      <DesignText variant="subhead" tone="muted">
        {label}
      </DesignText>
      <LineInput
        testID={`filter-${id}`}
        label={label}
        value={value()}
        onChange={value.set}
        maxLength={numeric ? 20 : 120}
        placeholder={numeric ? tr("不限") : tr("名称关键词")}
        numeric={numeric}
      />
    </View>
  );
  return (
    <TaskSheet
      closeLabel={tr("关闭")}
      mode="compact"
      id="filter-panel"
      open
      title={tr("筛选")}
      close={props.close}
      onBack={expanded() ? closeCalendar : undefined}
      footer={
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
              run={() =>
                props.apply({
                  period: period(),
                  start: start(),
                  end: end(),
                  money: money() ?? undefined,
                })
              }
            />
          </View>
        </View>
      }
    >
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
                    : tr("自定义")
              }
              variant="inline"
              leading={!expanded() && <DesignIcon icon="calendar" size={17} tone="accent" />}
              run={() => (expanded() ? closeCalendar() : expanded.set(true))}
            />
          </View>
          <PillSwitch
            label={tr("日期范围")}
            idPrefix="period"
            stretch
            options={[HISTORY_DAYS, 7, 30, 90, 365].map((days) => ({
              value: days === HISTORY_DAYS ? "all" : String(days),
              label: days === HISTORY_DAYS ? tr("全部") : tr("%{days}天", { days }),
              accessibilityLabel:
                days === HISTORY_DAYS ? tr("全部日期") : tr("近 %{days} 天", { days }),
            }))}
            selected={custom() ? "custom" : period() === HISTORY_DAYS ? "all" : String(period())}
            onChange={(v) => preset(v === "all" ? HISTORY_DAYS : Number(v))}
          />
          <If when={expanded()}>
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
      {(props.kind === "all" || props.kind === "transaction") && (
        <>
          <DesignText variant="headline">{tr("收支筛选")}</DesignText>
          <View style={{ flexDirection: stacked() ? "column" : "row", gap: 12 }}>
            {field("account", tr("账户"), account)}
            {field("category", tr("分类"), category)}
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
          <View style={{ flexDirection: stacked() ? "column" : "row", gap: 12 }}>
            {field("min", tr("最低金额"), low, true)}
            {field("max", tr("最高金额"), high, true)}
          </View>
          {money() === null && (
            <Note error>{tr("金额最多两位小数，最低金额不能大于最高金额。")}</Note>
          )}
        </>
      )}
      {matches.error() && <Note error>{matches.error()}</Note>}
    </TaskSheet>
  );
}
