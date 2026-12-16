import { type Accessor, cleanup, computed, effect, List, signal, View } from "nsh";
import type { JSX, ListRef } from "nsh/types";
import { tr } from "../copy";
import type { InfiniteQueryResource, QueryResource } from "../runtime";
import { Action } from "./actions";
import { Footnote, Note } from "./layout";
import { palette } from "./primitives";

/** Delay only the visual hint, never the read, disabled state or result. */
export function useLoadingHint(pending: Accessor<boolean>) {
  const active = computed(pending);
  const visible = signal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  effect(() => {
    clearTimeout(timer);
    visible.set(false);
    if (active()) {
      timer = setTimeout(() => visible.set(true), 160);
    }
  });
  return () => active() && visible();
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

/** Stable content owner: parameter edits preserve the mounted result subtree
 * while the next authorized projection loads. The callback receives a reactive
 * accessor, not a snapshot that recreates the whole subtree on every update. */
export function QueryContent<T>(props: {
  query: QueryResource<T>;
  render: (value: Accessor<T>) => JSX.Element;
}) {
  const ready = computed(() => props.query.display() !== undefined);
  return (
    <View style={{ gap: 4 }}>
      <If when={ready()}>{props.render(() => props.query.display() as T)}</If>
      <If when={!("pages" in props.query) || !ready() || props.query.previous()}>
        <ResourceState resource={props.query} />
      </If>
    </View>
  );
}

export function ResourceState<T>(props: { resource: QueryResource<T> }) {
  const hint = useLoadingHint(
    () => props.resource.loading() && props.resource.display() === undefined,
  );
  return (
    <>
      <If when={!!props.resource.error()}>
        <View style={{ gap: 4 }}>
          <Note error>{props.resource.error()}</Note>
          <Action label={tr("重试")} run={props.resource.retry} />
        </View>
      </If>
      <If when={hint()}>
        <Loading />
      </If>
    </>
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
    "listKey" | "loading" | "error" | "hasMore" | "loadMore" | "retry"
  >;
  autoLoad?: boolean;
  estimatedItemSize?: number;
  stickyHeaderIndices?: number[];
  stickyHeaderOffset?: number;
  ref?: ListRef | ((node: ListRef) => void);
  testID?: string;
  empty?: JSX.Element;
  endLabel?: string;
  endContent?: JSX.Element;
  moreLabel?: string;
  loadingLabel?: string;
}) {
  const resource = () => props.resource;
  const hint = useLoadingHint(() => !!resource()?.loading());
  // Native load-more fires once per row count. Reset that latch when a
  // different filter actually arrives, even if it also has e.g. eight rows.
  // A temporarily detached footer must not remount the retained viewport.
  const listKey = computed<string>((last) => resource()?.listKey() ?? last ?? "");
  const id = (suffix: string) => (props.testID ? `${props.testID}-${suffix}` : undefined);
  return (
    <View style={{ gap: 4 }}>
      <Each of={[listKey()]} key={(key) => key}>
        {() => (
          <List<T>
            viewport="parent"
            testID={props.testID}
            ref={props.ref}
            each={props.items}
            keyExtractor={props.keyExtractor}
            estimatedItemSize={props.estimatedItemSize ?? 60}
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
      {() => {
        const state = resource();
        if (state?.error()) {
          return (
            <View style={{ gap: 4, alignItems: "center" }}>
              <Note error>{state.error()}</Note>
              <Action label={tr("重试")} id={id("retry")} run={state.retry} />
            </View>
          );
        }
        if (state?.loading()) {
          if (!hint()) {
            return null;
          }
          return props.items.length ? (
            <Note>{props.loadingLabel ?? tr("正在加载…")}</Note>
          ) : (
            <Loading list />
          );
        }
        if (!props.items.length) {
          return props.empty;
        }
        if (state?.hasMore()) {
          return (
            <View style={{ alignItems: "center" }}>
              <Action
                label={props.moreLabel ?? tr("加载更多")}
                id={id("more")}
                size="compact"
                run={state.loadMore}
              />
            </View>
          );
        }
        return props.endContent ?? (props.endLabel ? <Footnote>{props.endLabel}</Footnote> : null);
      }}
    </View>
  );
}
