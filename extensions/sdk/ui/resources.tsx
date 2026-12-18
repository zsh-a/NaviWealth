import {
  type Accessor,
  cleanup,
  computed,
  context,
  effect,
  List,
  type ListProps,
  linkedSignal,
  View,
} from "nsh";
import type { JSX, ListRef } from "nsh/types";
import { tr } from "../copy";
import type { InfiniteQueryResource, QueryResource } from "../queries";
import { Action } from "./actions";
import { Footnote, glassStyle, Note } from "./layout";
import { palette } from "./primitives";

/** Delay only the visual hint, never the read, disabled state or result. */
export function useLoadingHint(pending: Accessor<boolean>) {
  const active = computed(pending);
  const visible = linkedSignal(() => {
    active();
    return false;
  });
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  effect(() => {
    clearTimeout(timer);
    if (active()) {
      timer = setTimeout(() => visible.set(true), 160);
    }
  });
  return () => active() && visible();
}

/** Pending parameters and a pending read are distinct: an error can leave
 * the previous view mounted, but must never leave an updating label. */
export function useSwitchHint(
  resource: Pick<QueryResource<unknown>, "previous" | "loading" | "error">,
) {
  const active = useLoadingHint(
    () => resource.previous() && resource.loading() && !resource.error(),
  );
  return () => {
    if (!resource.previous()) {
      return null;
    }
    return resource.error() ? "failed" : active() ? "updating" : null;
  };
}

function Loading(props: { list?: boolean }) {
  const p = palette();
  return (
    <View accessibilityLabel={tr("正在读取…")} style={{ gap: 14, paddingVertical: 16 }}>
      {(props.list ? [76, 58, 86] : [32, 64, 48]).map((width, i) => (
        <View
          style={{
            height: props.list ? 26 : i === 1 ? 30 : 12,
            width: `${width}%` as const,
            borderRadius: 6,
            backgroundColor: p().line,
            opacity: 0.66,
          }}
        />
      ))}
    </View>
  );
}

function QueryError(props: { message: string; retry: () => void; id?: string }) {
  return (
    <View style={{ gap: 4, alignItems: "flex-start" }}>
      <Note error>{props.message}</Note>
      <Action label={tr("重试")} id={props.id} run={props.retry} />
    </View>
  );
}

// A chart and its list can share one request. Report its failure once, even
// when the list is empty, collapsed or temporarily replaced by another view.
const Owner = context<Pick<
  QueryResource<unknown>,
  "previous" | "loading" | "error" | "retry"
> | null>(null);

export function QueryContent<T>(props: {
  query: QueryResource<T>;
  compact?: boolean;
  render?: (value: Accessor<T>) => JSX.Element;
}) {
  const ready = computed(() => props.query.display() !== undefined);
  const hint = useLoadingHint(() => !ready() && props.query.loading() && !props.query.error());
  const feedback = () => (
    <>
      <If when={!!props.query.error()}>
        <QueryError message={props.query.error() ?? ""} retry={props.query.retry} />
      </If>
      <If when={hint()}>{props.compact ? <Note>{tr("正在读取…")}</Note> : <Loading />}</If>
    </>
  );
  if (!props.render) {
    return feedback();
  }
  return (
    <View style={{ gap: 4 }}>
      <Owner.Provider value={props.query}>
        <If when={ready()}>{props.render(() => props.query.display() as T)}</If>
      </Owner.Provider>
      {feedback()}
    </View>
  );
}

/** A newly visited tab has no previous result to hold. Reserve the first
 * group immediately, without staging data or delaying the real controls. */
export function TabPlaceholder(props: { list?: boolean }) {
  const p = palette();
  if (props.list) {
    return (
      <View style={{ paddingHorizontal: p().gutter }}>
        <Loading list />
      </View>
    );
  }
  return (
    <View
      style={{
        marginHorizontal: -8,
        paddingHorizontal: 16,
        borderRadius: p().cardRadius,
        ...glassStyle(p(), "content"),
      }}
    >
      <Loading />
    </View>
  );
}

export function TabQueryContent<T>(props: {
  query: QueryResource<T>;
  render: (value: Accessor<T>) => JSX.Element;
}) {
  return (
    <If
      when={props.query.display() !== undefined || !!props.query.error()}
      else={<TabPlaceholder />}
    >
      <QueryContent query={props.query} render={props.render} />
    </If>
  );
}

/** One scroll owner for every extension list. Native cells are recycled by
 * the shell's viewport; the resource remains responsible for authorized reads. */
export function ContinuousList<T>(props: {
  items: readonly T[];
  keyExtractor: (item: T, index: number) => string;
  children: (item: Accessor<T>, index: Accessor<number>) => JSX.Element;
  resource?: Pick<
    InfiniteQueryResource<unknown>,
    "listKey" | "previous" | "loading" | "error" | "hasMore" | "loadMore" | "retry"
  >;
  autoLoad?: boolean;
  estimatedItemSize?: number;
  onViewableItemsChange?: ListProps<T>["onViewableItemsChange"];
  stickyHeaderIndices?: number[];
  stickyHeaderOffset?: number;
  ref?: ListRef | ((node: ListRef) => void);
  testID?: string;
  empty?: JSX.Element;
  endLabel?: string;
  endContent?: JSX.Element;
  moreLabel?: string;
  loadingLabel?: string;
  feedbackInset?: number;
}) {
  const resource = () => props.resource;
  const owner = Owner();
  const hint = useLoadingHint(() => !!resource()?.loading() && !resource()?.error());
  // Native load-more fires once per row count. Reset that latch when a
  // different filter actually arrives, even if it also has e.g. eight rows.
  const listKey = computed(() => resource()?.listKey() ?? "");
  const id = (suffix: string) => (props.testID ? `${props.testID}-${suffix}` : undefined);
  // A filter error at the end of a long retained list would be invisible.
  const atTop = () => !props.items.length || resource()?.previous();
  const footer = () => {
    const state = resource();
    if (state?.previous() || state?.error() || state?.loading()) {
      return atTop() ? null : feedback();
    }
    if (!props.items.length) {
      return props.empty;
    }
    return props.endContent ?? (props.endLabel ? <Footnote>{props.endLabel}</Footnote> : null);
  };
  const feedback = () => {
    const state = resource();
    if (!state || (state === owner && (atTop() || state.error()))) {
      return null;
    }
    const message = state.error();
    if (!message && !hint()) {
      return null;
    }
    return (
      <View style={{ paddingHorizontal: props.feedbackInset ?? 0 }}>
        {message ? (
          <QueryError message={message} id={id("retry")} retry={state.retry} />
        ) : state.previous() ? (
          <Note>{tr("正在读取…")}</Note>
        ) : props.items.length ? (
          <Note>{props.loadingLabel ?? tr("正在加载…")}</Note>
        ) : (
          <Loading list />
        )}
      </View>
    );
  };
  return (
    <View style={{ gap: 4 }}>
      {() => atTop() && feedback()}
      <Each of={[listKey()]} key={(key) => key}>
        {() => (
          <List<T>
            viewport="parent"
            testID={props.testID}
            ref={props.ref}
            each={props.items}
            keyExtractor={props.keyExtractor}
            estimatedItemSize={props.estimatedItemSize ?? 60}
            onViewableItemsChange={props.onViewableItemsChange}
            stickyHeaderIndices={props.stickyHeaderIndices}
            stickyHeaderOffset={props.stickyHeaderOffset}
            loadMoreThreshold={1}
            onLoadMore={
              props.autoLoad !== false && resource() ? () => resource()?.loadMore() : undefined
            }
          >
            {(item, index) => props.children(item, index)}
          </List>
        )}
      </Each>
      <If
        when={props.items.length > 0 && !resource()?.error() && resource()?.hasMore()}
        else={footer()}
      >
        <View style={{ alignItems: "center" }}>
          <Action
            label={
              hint() ? (props.loadingLabel ?? tr("正在加载…")) : (props.moreLabel ?? tr("加载更多"))
            }
            id={id("more")}
            size="compact"
            disabled={resource()?.loading()}
            run={() => resource()?.loadMore()}
          />
        </View>
      </If>
    </View>
  );
}
