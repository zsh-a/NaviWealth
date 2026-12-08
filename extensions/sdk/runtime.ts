import { NativePages } from "naviwealth/native";
import type { Accessor } from "nsh";
import { batch, cleanup, computed, effect, signal, untracked } from "nsh";
import type { NaviExtension } from "./index";
import { LatestRead } from "./query-queue";
import { presentedResult, type QueryResult, queryAuthority } from "./query-state";

export type PageScope = NaviExtension.Scope;
export type PageQuery = NaviExtension.Query;
export type PageCommand = NaviExtension.Command;

export interface NativePageProps {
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
  const observedRevision = computed(() => {
    const current = request();
    const subscribed = source();
    return current && subscribed?.key === current.source ? subscribed.revision() : undefined;
  });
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
    loading,
    error: computed(() => {
      const current = request();
      const connection = connectionError();
      const error = failure();
      if (connection?.source === current?.source) {
        return connection?.message ?? null;
      }
      if (observedRevision()?.startsWith("unavailable:")) {
        return "当前查询不可用";
      }
      return error?.key === current?.key ? (error?.message ?? null) : null;
    }),
    retry: () => retry.set(untracked(retry) + 1),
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

/** A reactive view of the installed package's own declared record kinds. */
export function useOwnEvents(extension: string, scope: () => PageScope) {
  type Observation = { today: string; events: NaviExtension.Event[] };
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
