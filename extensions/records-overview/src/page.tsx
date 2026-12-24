import { NativePages, RecordPhoto } from "naviwealth/native";
import { command } from "naviwealth-sdk/commands";
import { shiftDay } from "naviwealth-sdk/dates";
import { kindNames } from "naviwealth-sdk/format";
import { JournalRow, useJournalActions } from "naviwealth-sdk/journal";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import { type NativePageProps, type PageScope, useDay } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignIcon,
  DesignText,
  glassStyle,
  IconAction,
  type IconName,
  Note,
  PillSwitch,
  PinnedEdge,
  palette,
  pressed,
  Row,
  reflowOnChange,
  Screen,
  Surface,
  selectionHaptic,
  TabPlaceholder,
  Tabs,
  textStyle,
  useReading,
} from "naviwealth-sdk/ui";
import type { Accessor } from "nsh";
import {
  batch,
  cleanup,
  computed,
  effect,
  fontScale,
  List,
  linkedSignal,
  reduceMotion,
  signal,
  untracked,
  View,
} from "nsh";
import { Button, Input } from "nsh/base";
import type { ViewRef } from "nsh/types";
import { tr } from "./i18n";
import { dateLabel } from "./presentation";
import { ID, initialDay, type Kind, kinds, queryKinds } from "./queries";
import { dense, loneWeight, type TimelineDay, type TimelineItem, timelineDays } from "./timeline";
import { DateBand, Drafts } from "./timeline-ui";

import { RecordYear } from "./year";

const HISTORY_DAYS = 3660; // The records-overview manifest grants this inclusive window.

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
  const period = signal(HISTORY_DAYS);
  const end = signal(initialDay(props.scope));
  const to = () => end() ?? current();
  const from = () => {
    const day = to();
    if (!day) {
      return undefined;
    }
    if (focus) {
      return day;
    }
    const earliest = current() ? shiftDay(current(), 1 - HISTORY_DAYS) : day;
    const requested = shiftDay(day, 1 - period());
    if (requested < earliest) {
      return earliest;
    }
    return requested;
  };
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
  const typing = signal(false);
  // Only the tab has a pinned title above its filters.
  const headerHeight = signal(props.scope.type === "tab" ? 48 : 0);
  const tabsHeight = signal(48);
  const yearOpen = signal(false);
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
  const filtered = () => !!search().trim();
  type TimelineFilter = { kind: Kind; filtered: boolean; day?: string };
  const shown = computed(
    (last?: TimelineFilter): TimelineFilter =>
      query.previous() && last ? last : { kind: kind(), filtered: filtered(), day: to() },
  );
  const timeline = computed((previous?: ReturnType<typeof timelineDays>) =>
    timelineDays(query.pages(), previous),
  );
  const days = () => timeline().days;
  const leading = linkedSignal(() => {
    query.listKey();
    return 0;
  });
  const index = () => query.display()?.index;
  let top: ViewRef | undefined;
  // Scroll the page, not just its content below the title and actions.
  function bindTop(node: ViewRef) {
    top = node;
  }
  function returnToday() {
    if (end()) {
      selectionHaptic();
    }
    end.set(undefined);
    top?.reveal({ vertical: "start", animated: !reduceMotion() });
  }
  type Anchor = { revision: number; extension: string } & (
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
        batch(() => {
          if (anchor.day === null) {
            period.set(HISTORY_DAYS);
            rangeOpen.set(false);
            end.set(undefined);
          } else {
            kind.set(anchor.filter);
            end.set(anchor.day);
          }
        });
        top?.reveal({ vertical: "start", animated: false });
      }
    });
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
    if (period() !== HISTORY_DAYS) {
      results.push({
        key: "range",
        label: tr("近 %{v} 天", { v: period() }),
        remove: () => period.set(HISTORY_DAYS),
      });
    }
    if (end() && !focus) {
      results.push({
        key: "day",
        label: tr("截至 %{day}", { day: dateLabel(to() ?? "", current()).date }),
        remove: () => end.set(undefined),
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
    period.set(HISTORY_DAYS);
    rangeOpen.set(false);
    weightsOnly.set(false);
    if (kind() === "weight" || kind() === "garmin") {
      kind.set("body");
    }
    if (!focus) {
      end.set(undefined);
    }
  }
  // Warm tabs retain their scroll view and the List anchors its first visible
  // key across append and source revision changes.
  function select(value: Kind) {
    weightsOnly.set(false);
    kind.set(value);
  }
  function move(day?: string | null) {
    if (day) {
      end.set(day);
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
        } else {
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
    focus && shown().day && shown().day !== current()
      ? tr("补记 %{date}", { date: date().date })
      : tr("新增记录");
  function add() {
    const day = shown().day;
    utility(focus && day ? { type: "new-entry-on", day } : { type: "new-entry" });
  }
  const quickExpense = () => (
    <Action
      id="quick-expense"
      label={tr("快捷支出")}
      variant="tonal"
      size="compact"
      run={() => utility({ type: "quick-expense", day: (focus && shown().day) || current() })}
    />
  );
  /** The panel's actions share one look on a two-column grid. */
  const tool = (item: {
    id: string;
    icon: IconName;
    label: string;
    disabled?: boolean;
    run: () => void;
  }) => (
    <View style={{ width: fontScale() > 1.2 ? "100%" : "50%", alignItems: "flex-start" }}>
      <Action
        id={item.id}
        label={item.label}
        variant="inline"
        size="compact"
        disabled={item.disabled}
        leading={<DesignIcon icon={item.icon} tone="accent" size={16} />}
        run={item.run}
      />
    </View>
  );
  function calendar() {
    yearOpen.set(false);
    const day = shown().day;
    if (day) {
      utility({
        type: anchorError() ? "choose-day" : "choose-timeline-day",
        day,
        filter: shown().kind,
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
      <IconAction
        icon={toolsOpen() ? "close" : "plus"}
        label={tr("更多记录操作")}
        id="record-tools"
        run={toggleTools}
      />
    </View>
  );
  const settleTools = reflowOnChange(() =>
    [toolsOpen(), filterOpen(), filterOpen() && rangeOpen()].join(":"),
  );
  const record = (item: Accessor<TimelineItem>, day?: string) => (
    <JournalRow
      day={day ? dateLabel(day, current()) : undefined}
      row={item().row}
      id={`record-${item().index}`}
      last={item().last}
      inset={p().gutter}
      actions={actions}
    >
      <If when={item().row.record.kind !== "draft"}>
        <RecordPhoto
          extension={ID}
          scope={JSON.stringify(props.scope)}
          record={JSON.stringify(item().row.record)}
          height={72}
        />
      </If>
    </JournalRow>
  );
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
          // Older hosts report no scroll state, so the filters stay covered there.
          ...(focus || !p().glass?.pinned
            ? glassStyle(p(), "date")
            : reading()
              ? glassStyle(p(), "pinned")
              : { backgroundColor: "transparent" }),
          marginHorizontal: -p().gutter,
          paddingHorizontal: p().gutter,
        }}
      >
        {/* Stay within reach without giving up the place in the timeline. */}
        {toolsOpen() && (
          <View testID="extension-record-tools-panel" style={{ paddingBottom: 8 }}>
            <Surface padding={10} gap={2} radius={18}>
              <View style={{ flexDirection: "row", flexWrap: "wrap" }}>
                {tool({
                  id: "quick-expense",
                  icon: "wallet",
                  label: tr("快捷支出"),
                  run: () =>
                    utility({ type: "quick-expense", day: (focus && shown().day) || current() }),
                })}
                {tool({ id: "new-entry", icon: "sparkle", label: addLabel(), run: add })}
                {tool({
                  id: "statement-import",
                  icon: "import",
                  label: tr("导入账单"),
                  run: () => utility({ type: "statement-import" }),
                })}
              </View>
            </Surface>
          </View>
        )}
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
      {kind() === "event" && tracking?.()?.() && (
        <View style={{ alignItems: "flex-end" }}>
          <Action
            id="manage-tracking"
            label={tr("管理追踪")}
            variant="link"
            leading={<DesignIcon icon="settings" tone="accent" size={16} />}
            run={() => utility({ type: "tracking" })}
          />
        </View>
      )}
      {!filterOpen() && activeFilters().length > 0 && (
        <View style={{ flexDirection: "row", alignItems: "center", flexWrap: "wrap", gap: 6 }}>
          <Each of={activeFilters()} key={(item) => item.key}>
            {(item) => (
              <Action
                label={item().label}
                accessibilityLabel={[tr("清除筛选"), item().label].join(" · ")}
                leading={<DesignIcon icon="close" size={14} tone="accent" />}
                variant="tonal"
                size="compact"
                id={activeFilters().length === 1 ? "clear-record-filters" : `remove-${item().key}`}
                feedback="selection"
                run={() => item().remove()}
              />
            )}
          </Each>
          {activeFilters().length > 1 && (
            <Action
              label={tr("清除筛选")}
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
          <View style={{ flexDirection: "row", gap: 8, alignItems: "center" }}>
            <View
              style={{
                flex: 1,
                minWidth: 0,
                flexDirection: "row",
                alignItems: "center",
                gap: 8,
                paddingLeft: 16,
                paddingRight: searchInput() ? 0 : 16,
                borderRadius: p().touch / 2,
                backgroundColor: p().surface,
                borderWidth: 1,
                borderColor: typing() ? p().accent : p().line,
              }}
            >
              <DesignIcon icon="search" size={18} tone="muted" />
              <Input
                accessibilityLabel={tr("搜索记录")}
                placeholder={tr("搜索记录")}
                autoFocus
                returnKeyType="search"
                submitBehavior="blurAndSubmit"
                onSubmit={() => {
                  clearTimeout(searchTimer);
                  search.set(searchInput());
                }}
                onFocus={() => typing.set(true)}
                onBlur={() => typing.set(false)}
                value={searchInput()}
                maxLength={120}
                onChange={(event) => changeSearch(event.value)}
                style={{
                  ...textStyle("body"),
                  flex: 1,
                  minWidth: 0,
                  minHeight: p().touch,
                  paddingHorizontal: 0,
                  paddingVertical: 10,
                  backgroundColor: "transparent",
                  color: p().ink,
                  placeholderColor: p().muted,
                  caretColor: p().accentInk,
                }}
              />
              {searchInput() && (
                <IconAction
                  icon="close"
                  label={tr("清空搜索")}
                  id="clear-search"
                  run={() => changeSearch("")}
                />
              )}
            </View>
            {!focus && (
              <Action
                label={
                  period() === HISTORY_DAYS ? tr("全部日期") : tr("%{days}天", { days: period() })
                }
                accessibilityLabel={tr("日期范围")}
                id="toggle-record-period"
                leading={
                  <DesignIcon icon="filter" size={16} tone={rangeOpen() ? "accent" : "muted"} />
                }
                size="compact"
                variant="inline"
                run={() => rangeOpen.set(!rangeOpen())}
              />
            )}
          </View>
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
          {!focus && rangeOpen() && (
            <View style={{ gap: 4 }}>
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
                selected={period() === HISTORY_DAYS ? "all" : String(period())}
                onChange={(value) => {
                  period.set(value === "all" ? HISTORY_DAYS : Number(value));
                  rangeOpen.set(false);
                }}
              />
              <Action
                id="year-overview"
                label={tr("年度热力图")}
                variant="inline"
                leading={<DesignIcon icon="calendar" size={16} tone="accent" />}
                disabled={!to()}
                run={() => {
                  filterOpen.set(false);
                  rangeOpen.set(false);
                  yearOpen.set(true);
                  top?.reveal({ vertical: "start", animated: !reduceMotion() });
                }}
              />
            </View>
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
              {!focus && (end() || period() !== HISTORY_DAYS) && (
                <Note>
                  {end() && period() === HISTORY_DAYS
                    ? tr("截至 %{day}", { day: dateLabel(end() ?? "", current()).date })
                    : `${dateLabel(from() ?? "", current()).date} – ${dateLabel(to() ?? "", current()).date}`}
                </Note>
              )}
              {end() && !focus && (
                <Action label={tr("回到今天")} id="range-today" size="compact" run={returnToday} />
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
      <If when={yearOpen() && !!current() && !!to()}>
        <RecordYear
          scope={props.scope}
          active={props.active}
          kind={kind()}
          search={search()}
          weightsOnly={kind() === "body" && weightsOnly()}
          earliest={shiftDay(current(), 1 - HISTORY_DAYS)}
          latest={to() ?? current()}
          close={() => yearOpen.set(false)}
          onDay={(day) => {
            yearOpen.set(false);
            move(day);
          }}
        />
      </If>
      {!focus && <Drafts resource={drafts} run={props.run} />}
      {!query.previous() &&
        !query.error() &&
        query.total() === 0 &&
        (focus || pending() === 0 || shown().kind !== "all" || shown().filtered) && (
          <View style={{ gap: 12, paddingVertical: 12 }}>
            {empty() ? (
              <DesignText variant="title">{tr("还没有记录")}</DesignText>
            ) : (
              <Note>
                {!focus
                  ? tr("所选区间与筛选条件下没有记录。")
                  : shown().kind === "all" && !shown().filtered
                    ? tr("这一天还没有记录。")
                    : tr("此日期没有符合筛选的记录。")}
              </Note>
            )}
            {focus && !toolsOpen() && !shown().filtered && (
              <Row>
                {quickExpense()}
                <Action variant="inline" label={addLabel()} id="new-entry" run={add} />
              </Row>
            )}
            {empty() && !toolsOpen() && (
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
      <View testID="extension-records-timeline" style={{ marginHorizontal: -p().gutter }}>
        {focus &&
          index()?.days.map((day) =>
            day.records > 1 || shown().filtered ? (
              <DateBand
                day={day}
                focused
                kind={shown().kind}
                filtered={shown().filtered}
                current={current()}
              />
            ) : null,
          )}
        <If
          when={!!query.display() || !!query.error() || !!clockError()}
          else={<TabPlaceholder list />}
        >
          <ContinuousList<TimelineDay>
            testID="records-timeline"
            feedbackInset={p().gutter}
            items={days()}
            resource={query}
            keyExtractor={(group) => group.day}
            estimatedItemSize={138}
            autoLoad={!dense(days().at(-1))}
            onViewableItemsChange={
              focus
                ? undefined
                : ({ viewableItems }) => {
                    if (viewableItems.length) {
                      leading.set(Math.min(...viewableItems.map((item) => item.index)));
                    }
                  }
            }
            moreLabel={tr("加载更早记录")}
            loadingLabel={tr("正在加载更早记录…")}
            endContent={
              !focus &&
              (end() || days().at(-1)?.day !== current()) && (
                <View testID="extension-records-footer" style={{ alignItems: "center", gap: 4 }}>
                  <Action label={tr("回到今天")} id="records-return-today" run={returnToday} />
                </View>
              )
            }
          >
            {(group, position) => {
              // Only the pinned band and its neighbour on either side can
              // cross moving text. Older recycled groups need no sampling.
              const sampling = computed(() => Math.abs(position() - leading()) <= 1);
              const alone = computed(() => !focus && !shown().filtered && loneWeight(group()));
              return (
                <If when={!alone()} else={record(() => group().items[0], group().day)}>
                  <View>
                    {!focus && (
                      <View
                        style={{
                          position: "sticky",
                          top: headerHeight() + tabsHeight(),
                          zIndex: 1,
                          ...glassStyle(p(), "date"),
                          ...(!sampling() ? { backdropFilter: "none" as const } : {}),
                        }}
                      >
                        <PinnedEdge visible={sampling()} />
                        <If
                          when={group().detail}
                          else={
                            <View style={{ paddingVertical: 8, paddingHorizontal: p().gutter }}>
                              <DesignText variant="headline">
                                {dateLabel(group().day, current()).date}
                              </DesignText>
                            </View>
                          }
                        >
                          {(day) => (
                            <DateBand
                              day={day()}
                              kind={shown().kind}
                              filtered={shown().filtered}
                              current={current()}
                            />
                          )}
                        </If>
                      </View>
                    )}
                    <If
                      when={dense(group())}
                      else={
                        <Each of={group().items} key={(item) => item.key}>
                          {(item) => record(item)}
                        </Each>
                      }
                    >
                      {/* A page may extend just this day. Let its row count,
                      rather than the unchanged date count, re-arm paging. */}
                      <List<TimelineItem>
                        viewport="parent"
                        each={group().items}
                        keyExtractor={(item) => item.key}
                        estimatedItemSize={68}
                        loadMoreThreshold={1}
                        onLoadMore={() => {
                          if (group().day === days().at(-1)?.day) {
                            query.loadMore();
                          }
                        }}
                      >
                        {(item) => record(item)}
                      </List>
                    </If>
                  </View>
                </If>
              );
            }}
          </ContinuousList>
        </If>
      </View>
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
