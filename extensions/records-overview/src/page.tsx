import { NativePages } from "naviwealth/native";
import { command } from "naviwealth-sdk/commands";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilRange, kindNames } from "naviwealth-sdk/format";
import { useJournalActions } from "naviwealth-sdk/journal";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import { type NativePageProps, type PageScope, useDay } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignIcon,
  DesignText,
  IconAction,
  Note,
  palette,
  pressed,
  Row,
  reflowOnChange,
  Screen,
  selectionHaptic,
  Tabs,
  useReading,
} from "naviwealth-sdk/ui";
import type { Accessor } from "nsh";
import { batch, cleanup, computed, effect, reduceMotion, signal, untracked, View } from "nsh";
import { Button } from "nsh/base";
import type { ViewRef } from "nsh/types";
import { amountLabel, dates, periodName } from "./filter-labels";
import {
  type Comparison,
  fieldName,
  HISTORY_DAYS,
  type Money,
  type Period,
  type Preset,
} from "./filter-model";
import { FilterSheet } from "./filters";
import { tr } from "./i18n";
import { TimelineList } from "./list";
import { Drafts } from "./pending";
import { dateLabel } from "./presentation";
import { ID, initialDay, type Kind, kinds, queryKinds } from "./queries";
import { SearchBar } from "./search";
import { DateTitle } from "./timeline-ui";
import { RecordTools } from "./toolbar";
import { RecordYear } from "./year";

function Timeline(props: {
  scope: PageScope;
  input?: NativePageProps["input"];
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
  error?: string | null;
}) {
  const p = palette();
  const { day: current, error: clockError } = useDay();
  const focus = props.scope.type === "feature" && props.scope.route === "record-day";
  const filter =
    props.scope.type === "feature" && typeof props.scope.params.filter === "string"
      ? props.scope.params.filter
      : "all";
  const kind = signal<Kind>(
    filter === "transactions"
      ? "transaction"
      : filter === "body"
        ? "body"
        : kinds.includes(filter as Exclude<NaviExtension.RecordType, "draft">)
          ? (filter as Kind)
          : "all",
  );
  const period = signal<Period>(HISTORY_DAYS);
  const interval = computed(() => dates(current(), period()));
  const comparison = signal<Comparison | undefined>(undefined);
  const startDate = signal<string | undefined>(undefined);
  const money = signal<Money | undefined>(undefined);
  // A jump positions the continuous journal without rewriting its filter.
  const cursor = signal(initialDay(props.scope));
  const rangeEnd = signal<string | undefined>(undefined);
  const latest = () => rangeEnd() ?? interval().to;
  const bounded = () => !focus && (startDate() !== undefined || period() !== HISTORY_DAYS);
  const windowStart = () => {
    if (!current()) {
      return "";
    }
    const earliest = shiftDay(current(), 1 - HISTORY_DAYS);
    const requested = startDate() ?? interval().from;
    // biome-ignore lint/complexity/useMathMinMax: ISO dates compare as strings.
    return requested < earliest ? earliest : requested;
  };
  const to = () => cursor() ?? latest();
  const from = () => (focus ? to() : windowStart());
  const dateRange = () =>
    civilRange(
      { from: windowStart(), to: latest() },
      latest().slice(0, 4) !== current().slice(0, 4),
    );
  const searchInput = signal("");
  const search = signal("");
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(searchTimer));
  function changeSearch(value: string) {
    searchInput.set(value);
    clearTimeout(searchTimer);
    if (!value.trim()) {
      search.set("");
      return;
    }
    searchTimer = setTimeout(() => {
      // Only the settled text invalidates the native record query.
      search.set(value);
    }, 180);
  }
  const tracking = focus ? undefined : computed(async () => NativePages.trackingAvailable(ID));
  const filterOpen = signal(false);
  const rangeOpen = signal(false);

  // Only the tab has a pinned title above its filters.
  const headerHeight = signal(props.scope.type === "tab" ? 48 : 0);
  const tabsHeight = signal(48);
  const browsedYear = signal<number | undefined>(undefined);
  const toolsOpen = signal(false);
  const weightsOnly = signal(false);
  const drafts = useInfiniteQuery<NaviExtension.PendingDraftsResult, NaviExtension.RecordRow>(
    ID,
    () => props.scope,
    (page) => (focus ? null : { type: "pending-drafts", page }),
    props.active,
    4,
    (value) => value.page,
  );
  const query = useInfiniteQuery<NaviExtension.RecordsResult, NaviExtension.RecordRow>(
    ID,
    () => props.scope,
    (page) => {
      const start = from(),
        last = to();
      return start && last
        ? {
            type: "records",
            from: start,
            to: last,
            kinds: queryKinds(kind()),
            money: money(),
            search: search().trim() || null,
            weights_only: kind() === "body" && weightsOnly(),
            page,
          }
        : null;
    },
    props.active,
    16,
    (value) => value.page,
    () => "timeline",
  );
  const filtered = () => !!search().trim() || !!money() || weightsOnly();
  type TimelineFilter = { kind: Kind; filtered: boolean; day?: string };
  const shown = computed(
    (last?: TimelineFilter): TimelineFilter =>
      query.previous() && last ? last : { kind: kind(), filtered: filtered(), day: to() },
  );
  const index = () => query.display()?.index;
  let top: ViewRef | undefined;
  // Scroll the page, not just its content below the title and actions.
  function bindTop(node: ViewRef) {
    top = node;
  }
  function clearRange() {
    startDate.set(undefined);
    rangeEnd.set(undefined);
    period.set(HISTORY_DAYS);
  }
  function returnToStart() {
    if (cursor()) {
      selectionHaptic();
      cursor.set(undefined);
    }
    top?.reveal({ vertical: "start", animated: !reduceMotion() });
  }
  type Anchor = { revision: number; extension: string; year?: number } & (
    | { day: string; filter: Kind }
    | { day: null }
  );
  const navigation = focus
    ? undefined
    : computed(
        async () => NativePages.navigation() as Promise<Accessor<{ records_anchor?: Anchor }>>,
      );
  const anchorError = () => navigation?.state() === "errored";
  if (navigation) {
    let anchorRevision = 0;
    effect(() => {
      const anchor = navigation()?.()?.records_anchor;
      if (anchor && anchor.extension === ID && anchor.revision !== anchorRevision) {
        anchorRevision = anchor.revision;
        if (anchor.year) {
          filterOpen.set(false);
          rangeOpen.set(false);
          browsedYear.set(anchor.year);
          top?.reveal({ vertical: "start", animated: false });
          return;
        }
        batch(() => {
          if (anchor.day === null) {
            clearRange();
            rangeOpen.set(false);
            cursor.set(undefined);
          } else {
            kind.set(anchor.filter);
            move(anchor.day);
          }
        });
        top?.reveal({ vertical: "start", animated: false });
      }
    });
  }
  function applyFilters(value: Preset) {
    batch(() => {
      clearTimeout(searchTimer);
      searchInput.set(value.search);
      search.set(value.search);
      select(value.kind);
      weightsOnly.set(value.weightsOnly);
      comparison.set(value.comparison);
      money.set(value.money);
      period.set(value.period);
      startDate.set(value.start);
      if (!focus) {
        rangeEnd.set(value.end);
        cursor.set(undefined);
      }
      rangeOpen.set(false);
      filterOpen.set(false);
    });
    top?.reveal({ vertical: "start", animated: false });
  }
  const activeFilters = computed(() => {
    const results: { key: string; label: string; remove: () => void }[] = [];
    if (searchInput().trim()) {
      results.push({
        key: "search",
        label: tr("搜索：%{v}", { v: searchInput().trim() }),
        remove: () => {
          changeSearch("");
          search.set("");
        },
      });
    }
    const filter = money();
    if (filter) {
      const remove = (key: keyof Money) => {
        const next = { ...filter };
        delete next[key];
        if (key === "currency") {
          comparison.set(undefined);
          delete next.min_minor;
          delete next.max_minor;
        }
        money.set(Object.values(next).some(Boolean) ? next : undefined);
      };
      if (filter.account || filter.account_id) {
        results.push({
          key: "account",
          label: `${tr("账户")} · ${filter.account_id ? fieldName(filter.account_id) : filter.account}`,
          remove: () => remove(filter.account_id ? "account_id" : "account"),
        });
      }
      if (filter.category || filter.category_id) {
        results.push({
          key: "category",
          label: `${tr("分类")} · ${filter.category_id ? fieldName(filter.category_id) : filter.category}`,
          remove: () => remove(filter.category_id ? "category_id" : "category"),
        });
      }
      if (filter.currency) {
        results.push({
          key: "currency",
          label: amountLabel(filter, comparison()),
          remove: () => remove("currency"),
        });
      }
    }
    if (startDate()) {
      results.push({
        key: "custom",
        label: dateRange(),
        remove: clearRange,
      });
    } else if (period() !== HISTORY_DAYS) {
      results.push({ key: "range", label: periodName(period()), remove: clearRange });
    }
    if (cursor() && !focus) {
      results.push({
        key: "day",
        label: bounded() ? tr("完整区间") : tr("全部日期"),
        remove: () => cursor.set(undefined),
      });
    }
    if (kind() === "weight" || kind() === "garmin") {
      results.push({
        key: "kind",
        label: kind() === "weight" ? tr("只看体重记录") : kindNames.garmin,
        remove: () => select("body"),
      });
    }
    if (weightsOnly() && kind() === "body") {
      results.push({
        key: "weigh",
        label: tr("只看有称重的日子"),
        remove: () => weightsOnly.set(false),
      });
    }
    return results;
  });
  function resetFilters() {
    if (activeFilters().length) {
      selectionHaptic();
    }
    changeSearch("");
    search.set("");
    clearRange();
    money.set(undefined);
    comparison.set(undefined);
    rangeOpen.set(false);
    weightsOnly.set(false);
    if (kind() === "weight" || kind() === "garmin") {
      kind.set("body");
    }
    if (!focus) {
      cursor.set(undefined);
    }
  }
  // Warm tabs retain their scroll view and the List anchors its first visible
  // key across append and source revision changes.
  function select(value: Kind) {
    weightsOnly.set(false);
    if (value !== "transaction") {
      money.set(undefined);
      comparison.set(undefined);
    }
    kind.set(value);
  }
  function move(day?: string | null) {
    if (day) {
      cursor.set(day);
      toolsOpen.set(false);
      top?.reveal({ vertical: "start", animated: false });
    }
  }
  function toggleSearch() {
    toolsOpen.set(false);
    rangeOpen.set(false);
    filterOpen.set(!filterOpen());
    if (filterOpen() && !focus) {
      // Search replaces the timeline, so start from its first result.
      top?.reveal({ vertical: "start", animated: !reduceMotion() });
    }
  }
  function toggleTools() {
    filterOpen.set(false);
    toolsOpen.set(!toolsOpen());
  }
  if (focus) {
    let last = 0;
    effect(() => {
      const input = props.input;
      if (!input || last === input.revision) {
        return;
      }
      last = input.revision;
      untracked(() => {
        if (input.action === "search") {
          toggleSearch();
        } else if (input.action === "more") {
          toggleTools();
          return;
        } else if (typeof input.action === "object") {
          move(input.action.day);
          return;
        }
        top?.reveal({ vertical: "start", animated: false });
      });
    });
  }
  const actions = useJournalActions(props.active, query.display, props.run);
  function utility(target: NaviExtension.RecordUtilityTarget) {
    toolsOpen.set(false);
    props.run({ type: "record-utility", target });
  }
  const date = () => dateLabel(shown().day ?? "", current());
  const addLabel = () =>
    shown().day && shown().day !== current()
      ? tr("补记 %{date}", { date: date().date })
      : tr("AI 记录");
  function add() {
    const day = shown().day;
    utility(
      (focus || cursor() || rangeEnd() || day !== current()) && day
        ? { type: "new-entry-on", day }
        : { type: "new-entry" },
    );
  }
  const quickExpense = () => (
    <Action
      id="quick-expense"
      label={tr("快捷支出")}
      variant="tonal"
      size="compact"
      run={() => utility({ type: "quick-expense", day: shown().day || current() })}
    />
  );
  const tools = () => (
    <RecordTools
      focused={focus}
      open={toolsOpen()}
      close={() => toolsOpen.set(false)}
      kind={shown().kind}
      day={shown().day || current()}
      tracking={!!tracking?.()?.()}
      addLabel={addLabel()}
      add={add}
      utility={utility}
    />
  );
  function calendar() {
    browsedYear.set(undefined);
    const day = to();
    if (day) {
      clearTimeout(searchTimer);
      search.set(searchInput());
      utility({
        type: anchorError() ? "choose-day" : "choose-timeline-day",
        day,
        filter: kind(),
        within: bounded() ? { from: windowStart(), to: latest() } : undefined,
        search: search().trim() || null,
        weights_only: kind() === "body" && weightsOnly(),
        money: money(),
      });
    }
  }
  const pending = () =>
    (drafts.total() ?? 0) +
    (drafts.display()?.receipt_count ?? 0) +
    Number(drafts.display()?.statement_pending ?? false);
  const empty = () =>
    !focus &&
    pending() === 0 &&
    query.total() === 0 &&
    shown().kind === "all" &&
    activeFilters().length === 0;
  const emptyCursor = () =>
    !focus && !!cursor() && !!query.data() && query.data()?.page.items[0]?.record.day !== cursor();
  const calendarButton = () => (
    <IconAction
      icon="calendar"
      id="open-calendar"
      disabled={!to()}
      run={calendar}
      label={
        query.total() === undefined
          ? tr("记录日历")
          : [tr("记录日历"), tr("共 %{v} 条记录", { v: query.total() })].join(" · ")
      }
    />
  );
  const toolbar = () => (
    <View style={{ flexDirection: "row", alignItems: "center", gap: 2 }}>
      {!focus && calendarButton()}
      <IconAction icon="search" label={tr("搜索与筛选")} id="toggle-filters" run={toggleSearch} />
      {tools()}
    </View>
  );
  const settleTools = reflowOnChange(() => String(filterOpen()));
  const reading = useReading(focus ? undefined : "records");
  const body = () => (
    <View
      ref={settleTools}
      onMoveShouldSetResponderCapture={actions.dismissOnScroll}
      style={{ gap: 8 }}
    >
      {props.error && <Note error>{props.error}</Note>}
      {clockError() && <Note error>{clockError()}</Note>}
      {anchorError() && <Note error>{tr("暂时无法在时间线内定位日期，可以打开单日记录。")}</Note>}
      <View
        testID="records-kind-strip"
        onLayout={(e) => tabsHeight.set(e.bounds.size.height)}
        style={{
          position: "sticky",
          top: headerHeight(),
          zIndex: 3,
          paddingVertical: 4,
          // The pinned filters and day navigation can cross a full-width photo.
          ...(focus
            ? p().glass.date
            : reading()
              ? p().glass.pinned
              : { backgroundColor: "transparent" }),
          marginHorizontal: -p().gutter,
          paddingHorizontal: p().gutter,
        }}
      >
        {focus && (
          <View
            testID="record-day-navigation"
            style={{ flexDirection: "row", alignItems: "center" }}
          >
            <IconAction
              icon="back"
              label={tr("上一记录日")}
              disabled={!index()?.previous}
              id="focus-prev"
              feedback="selection"
              run={() => move(index()?.previous)}
            />
            <Button
              testID="extension-action-open-calendar"
              accessibilityLabel={[
                date().date,
                date().relative ?? date().weekday,
                tr("记录日历"),
              ].join(" · ")}
              disabled={!to()}
              onPress={calendar}
              style={{
                flex: 1,
                minWidth: 0,
                minHeight: p().touch,
                alignItems: "center",
                justifyContent: "center",
                gap: 2,
                backgroundColor: "transparent",
              }}
              activeStyle={pressed("row")}
            >
              {to() && (
                <View
                  style={{
                    flexDirection: "row",
                    gap: 7,
                    alignItems: "center",
                    justifyContent: "center",
                    flexWrap: "wrap",
                    rowGap: 0,
                  }}
                >
                  <View
                    style={{ flexDirection: "row", alignItems: "center", gap: 6, maxWidth: "100%" }}
                  >
                    <DesignIcon icon="calendar" size={17} tone="accent" />
                    <View style={{ flexShrink: 1 }}>
                      <DesignText variant="headline" fit>
                        {date().date}
                      </DesignText>
                    </View>
                  </View>
                  <DesignText variant="caption" tone="muted">
                    {date().relative ?? date().weekday}
                  </DesignText>
                </View>
              )}
            </Button>
            <IconAction
              icon="chevron"
              label={tr("下一记录日")}
              disabled={!index()?.next}
              id="focus-next"
              feedback="selection"
              run={() => move(index()?.next)}
            />
          </View>
        )}
        <Tabs
          label={tr("记录类型")}
          options={(["all", "transaction", "meal", "body", "event"] as Kind[]).map((k) => ({
            value: k,
            label:
              k === "all"
                ? tr("全部")
                : k === "body"
                  ? tr("身体")
                  : k === "transaction"
                    ? tr("收支")
                    : kindNames[k],
            accessibilityLabel: tr("记录类型: %{v}", {
              v: k === "all" ? tr("全部") : k === "body" ? tr("身体") : kindNames[k],
            }),
            id: `kind-${k}`,
          }))}
          selected={kind() === "weight" || kind() === "garmin" ? "body" : kind()}
          onChange={(value) => select(value as Kind)}
        />
      </View>
      {focus && tools()}
      {!filterOpen() && activeFilters().length > 0 && (
        <View style={{ flexDirection: "row", alignItems: "center", flexWrap: "wrap", gap: 6 }}>
          <Each of={activeFilters()} key={(item) => item.key}>
            {(item) => (
              <Action
                label={item().label}
                accessibilityLabel={
                  item().key === "day" ? item().label : [tr("清除筛选"), item().label].join(" · ")
                }
                leading={
                  <DesignIcon
                    icon={item().key === "day" ? "calendar" : "close"}
                    size={14}
                    tone="accent"
                  />
                }
                variant={item().key === "day" ? "inline" : "tonal"}
                size="compact"
                id={activeFilters().length === 1 ? "clear-record-filters" : `remove-${item().key}`}
                feedback="selection"
                run={() => item().remove()}
              />
            )}
          </Each>
          {activeFilters().length > (bounded() && cursor() ? 2 : 1) && (
            <Action
              label={tr("重置")}
              accessibilityLabel={tr("清除筛选")}
              id="clear-record-filters"
              variant="inline"
              size="compact"
              run={resetFilters}
            />
          )}
        </View>
      )}
      {filterOpen() && (
        <View style={{ gap: 8 }}>
          <SearchBar
            value={searchInput()}
            canFilter={!focus || kind() === "all" || kind() === "transaction"}
            change={changeSearch}
            submit={() => {
              clearTimeout(searchTimer);
              search.set(searchInput());
            }}
            close={() => {
              changeSearch("");
              toggleSearch();
            }}
            filters={() => rangeOpen.set(true)}
          />
          {["body", "weight", "garmin"].includes(kind()) && (
            <Row>
              {(["body", "weight", "garmin"] as Kind[]).map((k) => (
                <Action
                  label={
                    k === "body"
                      ? tr("全部身体")
                      : k === "weight"
                        ? tr("只看体重记录")
                        : kindNames.garmin
                  }
                  id={`body-${k}`}
                  size="compact"
                  selected={kind() === k}
                  feedback={k === "body" && weightsOnly() ? "selection" : undefined}
                  run={() => select(k)}
                />
              ))}
              {!focus && kind() === "body" && (
                <Action
                  label={tr("只看有称重的日子")}
                  size="compact"
                  selected={weightsOnly()}
                  feedback="selection"
                  run={() => {
                    weightsOnly.set(!weightsOnly());
                  }}
                />
              )}
            </Row>
          )}
          {!focus && activeFilters().length > 0 && query.total() !== undefined && (
            <Note>{tr("共 %{v} 条记录", { v: query.total() })}</Note>
          )}
          {activeFilters().length > 0 && (
            <View
              style={{
                flexDirection: "row",
                flexWrap: "wrap",
                justifyContent: "space-between",
                alignItems: "center",
                columnGap: 6,
              }}
            >
              {bounded() && <Note>{dateRange()}</Note>}
              {!!cursor() && !focus && (
                <Action
                  label={bounded() ? tr("完整区间") : tr("全部日期")}
                  id="range-today"
                  size="compact"
                  run={() => cursor.set(undefined)}
                />
              )}
              <Action
                label={tr("清除筛选")}
                id="clear-record-filters"
                size="compact"
                variant="inline"
                run={resetFilters}
              />
            </View>
          )}
        </View>
      )}
      <If when={rangeOpen() && !!current()}>
        <FilterSheet
          initial={{
            period: period(),
            comparison: comparison(),
            start: startDate(),
            end: focus ? cursor() : rangeEnd(),
            money: money(),
          }}
          kind={kind()}
          focus={focus}
          today={current()}
          scope={props.scope}
          search={searchInput().trim()}
          weightsOnly={kind() === "body" && weightsOnly()}
          close={() => rangeOpen.set(false)}
          apply={applyFilters}
        />
      </If>
      <If when={current() && to() ? browsedYear() : undefined}>
        {(year) => (
          <RecordYear
            initialYear={year()}
            scope={props.scope}
            active={props.active}
            kind={kind()}
            search={search()}
            money={money()}
            weightsOnly={kind() === "body" && weightsOnly()}
            earliest={windowStart()}
            latest={latest()}
            selected={to() ?? current()}
            close={() => browsedYear.set(undefined)}
            onDay={(day) => {
              browsedYear.set(undefined);
              move(day);
            }}
          />
        )}
      </If>
      {!focus && <Drafts resource={drafts} run={props.run} />}
      {!query.previous() &&
        !query.error() &&
        (emptyCursor() ||
          (query.total() === 0 &&
            (focus ||
              pending() === 0 ||
              shown().kind !== "all" ||
              shown().filtered ||
              bounded()))) && (
          <View testID="records-empty-selection" style={{ gap: 8, paddingVertical: 12 }}>
            {emptyCursor() && <DateTitle day={shown().day ?? ""} current={current()} />}
            {empty() ? (
              <DesignText variant="title">{tr("还没有记录")}</DesignText>
            ) : (
              <Note>
                {!focus && !emptyCursor()
                  ? tr("所选区间与筛选条件下没有记录。")
                  : shown().kind === "all" && !shown().filtered
                    ? tr("这一天还没有记录。")
                    : tr("此日期没有符合筛选的记录。")}
              </Note>
            )}
            {(focus || emptyCursor()) && !shown().filtered && (
              <Row>
                {quickExpense()}
                <Action variant="inline" label={addLabel()} id="new-entry" run={add} />
              </Row>
            )}
            {empty() && (
              <Row>
                {quickExpense()}
                <Action variant="inline" label={tr("新增记录")} id="new-entry" run={add} />
                <Action
                  label={tr("导入账单")}
                  id="statement-import"
                  run={() => utility({ type: "statement-import" })}
                />
              </Row>
            )}
          </View>
        )}
      <TimelineList
        query={query}
        actions={actions}
        scope={props.scope}
        focus={focus}
        current={current}
        shown={shown}
        bounded={bounded()}
        clockError={clockError}
        returnToStart={returnToStart}
        pinnedHeight={headerHeight() + tabsHeight()}
      />
    </View>
  );
  return props.scope.type === "tab" ? (
    <View ref={bindTop}>
      <Screen
        title={tr("记录")}
        actions={toolbar()}
        pinTitle
        tab="records"
        onHeaderHeight={headerHeight.set}
        testID="native-records-overview"
      >
        {body()}
      </Screen>
    </View>
  ) : (
    <View ref={bindTop} style={{ gap: 16 }}>
      {!focus && (
        <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 2 }}>
          {toolbar()}
        </View>
      )}
      {body()}
    </View>
  );
}

export function Page(props: NativePageProps) {
  if (!props.granted.includes("read-records")) {
    const message = <Note>{tr("允许读取记录后，才能查看已保存的记录和待确认草稿。")}</Note>;
    return props.scope.type === "tab" ? <Screen title={tr("记录")}>{message}</Screen> : message;
  }
  const error = signal<string | null>(null);
  const active = () => props.active !== false;
  function run(intent: NaviExtension.Command) {
    error.set(null);
    void command(ID, props.scope, intent).catch((e: unknown) => error.set(String(e)));
  }
  if (props.scope.type === "tab") {
    return <Timeline scope={props.scope} active={active} run={run} error={error()} />;
  }
  return (
    <View
      testID={`native-records-${props.scope.type === "feature" ? props.scope.route : "overview"}`}
      style={{ gap: 16 }}
    >
      {error() && <Note error>{error()}</Note>}
      <Timeline scope={props.scope} active={active} run={run} input={props.input} />
    </View>
  );
}
