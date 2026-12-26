import type { useJournalActions } from "naviwealth-sdk/journal";
import type { InfiniteQueryResource } from "naviwealth-sdk/queries";
import type { PageScope } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignText,
  PinnedEdge,
  palette,
  TabPlaceholder,
} from "naviwealth-sdk/ui";
import type { Accessor } from "nsh";
import { computed, List, linkedSignal, View } from "nsh";
import { Entry } from "./entry";
import { tr } from "./i18n";
import { dateLabel } from "./presentation";
import type { Kind } from "./queries";
import { dense, loneWeight, type TimelineDay, type TimelineItem, timelineDays } from "./timeline";
import { DateBand } from "./timeline-ui";

export function TimelineList(props: {
  query: InfiniteQueryResource<NaviExtension.RecordsResult, NaviExtension.RecordRow>;
  scope: PageScope;
  actions: ReturnType<typeof useJournalActions>;
  focus: boolean;
  current: Accessor<string>;
  shown: Accessor<{ kind: Kind; filtered: boolean }>;
  bounded: boolean;
  clockError: Accessor<string | null | undefined>;
  returnToStart: () => void;
  pinnedHeight: number;
}) {
  const p = palette();
  const { query, actions, focus, current, shown, clockError, returnToStart } = props;
  const timeline = computed((previous?: ReturnType<typeof timelineDays>) =>
    timelineDays(query.pages(), previous),
  );
  const days = () => timeline().days;
  const leading = linkedSignal(() => {
    query.listKey();
    return 0;
  });
  const index = () => query.display()?.index;
  const record = (item: Accessor<TimelineItem>, day?: string) => (
    <Entry
      item={item}
      day={day}
      current={current()}
      scope={props.scope}
      actions={actions}
      kind={shown().kind}
    />
  );
  return (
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
            days().length > 0 &&
            (props.bounded || days().at(-1)?.day !== current()) && (
              <View testID="extension-records-footer" style={{ alignItems: "center", gap: 4 }}>
                <Action
                  label={props.bounded ? tr("回到顶部") : tr("回到今天")}
                  id="records-return-today"
                  run={returnToStart}
                />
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
                        top: props.pinnedHeight,
                        zIndex: 1,
                        ...p().glass.date,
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
  );
}
