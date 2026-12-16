import { NativePages } from "naviwealth/native";
import type { Accessor } from "nsh";
import { batch, cleanup, computed, effect, signal, untracked } from "nsh";
import { tr } from "./copy";
import type { NaviExtension } from "./index";
import { LatestRead } from "./query-queue";
import {
  acceptPage,
  hasMorePages,
  needsPage,
  type PagePrefix,
  type PageSelector,
  type PresentedPages,
  pageOffset,
  pagePrefix,
  presentedPages,
  presentedResult,
  type QueryResult,
  queryAuthority,
  requestMore,
} from "./query-state";

export type PageScope = NaviExtension.Scope;
export type PageQuery = NaviExtension.Query;
export type PageCommand = NaviExtension.Command;

/** One-shot host input, separate from route identity so the page stays mounted. */
export interface FeatureInput {
  revision: number;
  action: "search" | "more" | { day: string };
}

export interface NativePageProps {
  input?: FeatureInput;
  extension: string;
  scope: PageScope;
  active?: boolean;
  granted: NaviExtension.Permission[];
}

// The source subscription changes only when the request's dependency shape
// changes. Paging, dates and search still participate in the exact result key.
function sourceKey(scope: PageScope, query: PageQuery) {
  const shape =
    query.type === "records" || query.type === "record-days"
      ? [query.type, [...query.kinds].sort()]
      : query.type === "record"
        ? [query.type, query.record.kind]
        : [query.type];
  return JSON.stringify([scope, shape]);
}

const moduleTicket = `${Date.now()}-${Math.random().toString(36).slice(2)}`;
let nextTicket = 0;

export interface QueryResource<T> {
  /** Exact requested parameters. Never use a retained result for a new command. */
  data: Accessor<T | undefined>;
  /** Last authorized result in the same presentation subject. */
  display: Accessor<T | undefined>;
  /** The display belongs to a different requested parameter set. */
  previous: Accessor<boolean>;
  loading: Accessor<boolean>;
  error: Accessor<string | null>;
  retry(): void;
}

type Request = {
  scope: PageScope;
  query: PageQuery;
  key: string;
  source: string;
  subject: string;
};

export function useQuery<T>(
  extension: string,
  scope: () => PageScope,
  query: () => PageQuery | null,
  enabled: () => boolean = () => true,
  continuity?: () => string,
): QueryResource<T> {
  return useQueryResource<T>(extension, scope, query, enabled, continuity);
}

function useQueryResource<T>(
  extension: string,
  scope: () => PageScope,
  query: () => PageQuery | null,
  enabled: () => boolean,
  continuity?: () => string,
) {
  const request = computed<Request | null>(() => {
    const current = scope();
    const q = query();
    if (!q) {
      return null;
    }
    const key = JSON.stringify([current, q]);
    const source = sourceKey(current, q);
    // Continuity is opt-in and always bounded by source/scope identity.
    // Callers include the actual object identity, never a different account,
    // record, dependency shape or route in the same presentation subject.
    return {
      scope: current,
      query: q,
      key,
      source,
      subject: continuity ? JSON.stringify([source, continuity()]) : key,
    };
  });
  const result = signal<QueryResult<T>>();
  const loading = signal(false);
  const failure = signal<{ key: string; message: string } | null>(null);
  const connectionError = signal<{ source: string; message: string } | null>(null);
  const retry = signal(0);
  const source = signal<{ key: string; revision: Accessor<string> } | null>(null);
  const subscriptionRevision = computed(() => {
    const current = request();
    const subscribed = source();
    return current && subscribed?.key === current.source ? subscribed.revision : undefined;
  });
  const observedRevision = computed(() => subscriptionRevision()?.());
  const authority = computed(() => {
    const revision = observedRevision();
    return revision === undefined ? undefined : queryAuthority(revision);
  });
  const shown = computed(() => presentedResult(result(), request(), authority()));
  // Separate accessors suppress irrelevant changes: a new desired range does
  // not change the instance or props of the already displayed result.
  const display = computed(() => shown()?.value);
  const data = computed(() => {
    const value = shown();
    return value?.key === request()?.key ? value?.value : undefined;
  });
  const previous = computed(() => {
    const value = shown();
    return value !== undefined && value.key !== request()?.key;
  });
  // Unlike display/data, this value must come from the currently observed
  // source revision. Incremental offset queries can only combine such reads.
  const exact = computed(() => {
    const value = shown();
    const identity = JSON.stringify([request()?.key, observedRevision(), retry()]);
    return value?.identity === identity ? value.value : undefined;
  });
  const queue = new LatestRead();
  let disposed = false;
  let subscription = 0;
  let pendingSource: string | undefined;
  let subscribedRetry = 0;
  let forcedRetry = 0;
  let scheduled: string | undefined;
  let ticket: string | undefined;

  function cancelNative() {
    if (ticket) {
      void NativePages.cancelQuery(extension, ticket);
      ticket = undefined;
    }
  }
  function cancelRead() {
    queue.cancel();
    cancelNative();
    scheduled = undefined;
  }

  cleanup(() => {
    disposed = true;
    subscription++;
    cancelRead();
  });

  // Acquire one dependency accessor per shape. A period/pagination change
  // only changes the exact read key, not the authorization subscription.
  effect(() => {
    const current = request();
    const retryCount = retry();
    if (!current) {
      subscription++;
      pendingSource = undefined;
      source.set(null);
      connectionError.set(null);
      return;
    }
    if (
      untracked(source)?.key === current.source ||
      (pendingSource === current.source && retryCount === subscribedRetry)
    ) {
      return;
    }
    pendingSource = current.source;
    subscribedRetry = retryCount;
    const generation = ++subscription;
    batch(() => {
      source.set(null);
      connectionError.set(null);
    });
    void NativePages.queryRevision(extension, current.scope, current.query).then(
      (revision) => {
        if (!disposed && generation === subscription) {
          pendingSource = undefined;
          source.set({ key: current.source, revision });
        }
      },
      (problem: unknown) => {
        if (!disposed && generation === subscription) {
          // Keep the failed shape marked until an explicit retry or a new
          // source. Parameter edits must not repeatedly request the same grant.
          batch(() => {
            connectionError.set({ source: current.source, message: String(problem) });
            loading.set(false);
          });
        }
      },
    );
  });

  effect(() => {
    const current = request();
    const revision = observedRevision();
    const auth = authority();
    const visible = enabled();
    const retryCount = retry();
    const old = untracked(result);
    // Drop detached or revoked results, including while the page is covered.
    if (old && !presentedResult(old, current, auth)) {
      result.set(undefined);
    }
    if (!visible || !current || !revision || !auth) {
      cancelRead();
      loading.set(visible && !!current && revision === undefined && !untracked(connectionError));
      return;
    }

    const identity = JSON.stringify([current.key, revision, retryCount]);
    if (identity === untracked(result)?.identity) {
      cancelRead();
      batch(() => {
        failure.set(null);
        loading.set(false);
      });
      return;
    }
    if (identity === scheduled) {
      return;
    }
    scheduled = identity;
    cancelNative();
    batch(() => {
      failure.set(null);
      loading.set(true);
    });

    const stillCurrent = () =>
      !disposed &&
      untracked(enabled) &&
      untracked(request)?.key === current.key &&
      untracked(observedRevision) === revision &&
      untracked(retry) === retryCount;

    queue.submit(
      () => {
        const force = retryCount !== forcedRetry;
        forcedRetry = retryCount;
        const currentTicket = `${moduleTicket}-${++nextTicket}`;
        ticket = currentTicket;
        return NativePages.queryResource(
          extension,
          current.scope,
          current.query,
          currentTicket,
          force,
        ).finally(() => {
          if (ticket === currentTicket) {
            ticket = undefined;
          }
        });
      },
      (value) => {
        if (!stillCurrent()) {
          return;
        }
        scheduled = undefined;
        batch(() => {
          result.set({
            key: current.key,
            subject: current.subject,
            authority: auth,
            identity,
            value: value as T,
          });
          loading.set(false);
        });
      },
      (problem: unknown) => {
        if (!stillCurrent()) {
          return;
        }
        scheduled = undefined;
        batch(() => {
          failure.set({ key: current.key, message: String(problem) });
          loading.set(false);
        });
      },
    );
  });

  return {
    data,
    display,
    previous,
    exact,
    revision: observedRevision,
    subscriptionRevision,
    loading,
    error: computed(() => {
      const current = request();
      const connection = connectionError();
      const error = failure();
      if (connection?.source === current?.source) {
        return connection?.message ?? null;
      }
      if (observedRevision()?.startsWith("unavailable:")) {
        return tr("当前查询不可用");
      }
      return error?.key === current?.key ? (error?.message ?? null) : null;
    }),
    retry: () => retry.set(untracked(retry) + 1),
  };
}

export interface InfiniteQueryResource<T, R = unknown> extends QueryResource<T> {
  /** Complete page envelopes from one authorized source revision. During a
   * refresh the preceding prefix may remain visible until the new one is ready. */
  pages: Accessor<readonly T[]>;
  /** A filter commits once, regardless of appends and revision refreshes. */
  listKey: Accessor<string | undefined>;
  items: Accessor<R[]>;
  total: Accessor<number | undefined>;
  hasMore: Accessor<boolean>;
  loadMore(): void;
}

/** Append bounded offset pages from one exact query, using the same native
 * revision, authorization, cancellation and latest-read queue as useQuery. */
export function useInfiniteQuery<T, R = unknown>(
  extension: string,
  scope: () => PageScope,
  query: (page: NaviExtension.PageRequest) => PageQuery | null,
  enabled: () => boolean = () => true,
  limit: number,
  selectPage: PageSelector<T, R>,
  continuity?: () => string,
): InfiniteQueryResource<T, R> {
  return usePageList(extension, scope, query, enabled, limit, selectPage, continuity);
}

/** Multiple independent lists share the same first envelope and subscription.
 * Only a request for a subsequent offset starts a list's own native read. */
export function usePageGroup<T>(
  extension: string,
  scope: () => PageScope,
  query: () => PageQuery,
  enabled: () => boolean,
  limit: number,
) {
  const first = useQueryResource<T>(extension, scope, query, enabled);
  function collection<R>(
    select: PageSelector<T, R>,
    next: (page: NaviExtension.PageRequest) => PageQuery,
    active = enabled,
  ) {
    return usePageList(
      extension,
      scope,
      (page) => (page.offset ? next(page) : query()),
      active,
      limit,
      select,
      undefined,
      first,
    );
  }
  return { ...first, collection };
}

function usePageList<T, R = unknown>(
  extension: string,
  scope: () => PageScope,
  query: (page: NaviExtension.PageRequest) => PageQuery | null,
  enabled: () => boolean = () => true,
  limit: number,
  selectPage: PageSelector<T, R>,
  continuity?: () => string,
  first?: ReturnType<typeof useQueryResource<T>>,
): InfiniteQueryResource<T, R> {
  const initial = computed(() => query({ offset: 0, limit }));
  const key = computed(() => {
    const q = initial();
    return q ? JSON.stringify([scope(), q]) : null;
  });
  const prefix = signal<PagePrefix<T>>();
  const offset = computed(() => {
    const current = prefix();
    if (!current || current.key !== key() || (first && first.revision() !== current.revision)) {
      return 0;
    }
    return pageOffset(current, selectPage);
  });
  const resource = useQueryResource<T>(
    extension,
    scope,
    () => (first && !offset() ? null : query({ offset: offset(), limit })),
    enabled,
  );

  const source = first ?? resource;
  effect(() => {
    const current = untracked(prefix);
    let next = pagePrefix(key(), source.revision(), current);
    const page = first && !offset() ? first : resource;
    const value = page.revision() === next.revision ? page.exact() : undefined;
    if (value) {
      next = acceptPage(next, value, selectPage);
    }
    if (next !== current) {
      prefix.set(next);
    }
  });

  const empty: readonly T[] = [];
  const shown = computed<PresentedPages<T> | undefined>((last?: PresentedPages<T>) => {
    const q = initial();
    const subject = continuity && q ? JSON.stringify([scope(), q.type, continuity()]) : key();
    return presentedPages(
      key(),
      subject,
      source.subscriptionRevision(),
      prefix(),
      continuity ? last : undefined,
    );
  });
  const pages = computed(() => shown()?.pages ?? empty);
  const previous = computed(() => {
    const value = shown();
    return !!value && (value.key !== key() || value.pages !== prefix()?.pages);
  });
  const hasMore = computed(() => !previous() && hasMorePages(pages(), selectPage));
  const loading = computed(() => {
    const current = prefix();
    return (
      enabled() &&
      key() !== null &&
      !first?.error() &&
      resource.error() === null &&
      (!current ||
        current.key !== key() ||
        current.revision !== source.revision() ||
        needsPage(current, selectPage))
    );
  });
  return {
    pages,
    listKey: computed(() => shown()?.key),
    display: computed(() => pages()[0]),
    data: computed(() => (previous() ? undefined : pages()[0])),
    previous,
    items: computed(() => pages().flatMap((value) => selectPage(value)?.items ?? [])),
    total: computed(() => {
      const last = pages().at(-1);
      return last === undefined ? undefined : (selectPage(last)?.total ?? 0);
    }),
    hasMore,
    loading,
    error: resource.error,
    retry: resource.retry,
    loadMore: () => {
      const current = untracked(prefix);
      if (
        current &&
        untracked(enabled) &&
        !untracked(loading) &&
        untracked(resource.error) === null &&
        untracked(hasMore)
      ) {
        const next = requestMore(current, selectPage);
        if (next !== current) {
          prefix.set(next);
        }
      }
    },
  };
}

export async function command(
  extension: string,
  scope: PageScope,
  intent: PageCommand,
): Promise<void> {
  await NativePages.command(extension, scope, intent);
}

export function today(): Promise<string> {
  return NativePages.today();
}

export function useDay() {
  const source = signal<Accessor<string> | null>(null);
  const error = signal<string | null>(null);
  let live = true;
  cleanup(() => {
    live = false;
  });
  void NativePages.currentDay().then(
    (value) => {
      if (live) {
        source.set(value);
      }
    },
    (problem: unknown) => {
      if (live) {
        error.set(String(problem));
      }
    },
  );
  return { day: () => source()?.() ?? "", error };
}

export type TrackingSheet =
  | { type: "create"; template?: NaviExtension.RecordKind }
  | { type: "configure" | "log"; kind: string }
  | { type: "record"; id: string };

/** Only opens a host sheet; writing requires an explicit action there. */
export function openTrackingSheet(extension: string, scope: PageScope, request: TrackingSheet) {
  return NativePages.trackingSheet(extension, scope, request);
}

/** A reactive view of the installed package's own declared record kinds. */
export function useOwnEvents(extension: string, scope: () => PageScope) {
  type Observation = {
    today: string;
    events: (NaviExtension.Event & { id: string; time: string })[];
    kinds: { kind: NaviExtension.RecordKind; archived: boolean; custom: boolean }[];
  };
  const source = signal<Accessor<Observation> | null>(null);
  const error = signal<string | null>(null);
  let generation = 0;
  cleanup(() => generation++);
  effect(() => {
    const ticket = ++generation;
    source.set(null);
    error.set(null);
    void NativePages.ownEvents(extension, scope()).then(
      (value) => {
        if (generation === ticket) {
          source.set(value as Accessor<Observation>);
        }
      },
      (problem: unknown) => {
        if (generation === ticket) {
          error.set(String(problem));
        }
      },
    );
  });
  return { data: () => source()?.(), error };
}

export type NativeData = NaviExtension.Inputs & {
  scope: NaviExtension.Scope;
  permissions: NaviExtension.Permission[];
};

export function useExtensionData(extension: string, scope: () => PageScope) {
  const source = signal<Accessor<{ data?: NativeData; error?: string }> | null>(null);
  const connectionError = signal<string | null>(null);
  let generation = 0;
  cleanup(() => generation++);
  effect(() => {
    const ticket = ++generation;
    source.set(null);
    connectionError.set(null);
    void NativePages.data(extension, scope()).then(
      (value) => {
        if (ticket === generation) {
          source.set(value as Accessor<{ data?: NativeData; error?: string }>);
        }
      },
      (problem: unknown) => {
        if (ticket === generation) {
          connectionError.set(String(problem));
        }
      },
    );
  });
  return {
    data: () => source()?.().data,
    error: () => connectionError() ?? source()?.().error ?? null,
  };
}

export async function setPreference(
  extension: string,
  scope: PageScope,
  key: string,
  value: NaviExtension.Json,
  expected: NaviExtension.Json | null,
): Promise<void> {
  await NativePages.setPreference(extension, scope, key, value, expected);
}
