import { NativePages } from "naviwealth/native";
import type { Accessor } from "nsh";
import { cleanup, effect, signal, untracked } from "nsh";
import type { NaviExtension } from "./index";
import { LatestRead } from "./query-queue";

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
  data: Accessor<T | undefined>;
  loading: Accessor<boolean>;
  error: Accessor<string | null>;
  retry(): void;
}

export function useQuery<T>(
  extension: string,
  scope: () => PageScope,
  query: () => PageQuery | null,
  enabled: () => boolean = () => true,
): QueryResource<T> {
  const data = signal<T>();
  const loading = signal(false);
  const error = signal<string | null>(null);
  const connectionError = signal<string | null>(null);
  const retry = signal(0);
  const source = signal<{ key: string; revision: Accessor<string> } | null>(null);
  const queue = new LatestRead();
  let disposed = false;
  let subscription = 0;
  let previousKey: string | undefined;
  let forcedRetry = 0;
  let applied: string | undefined;
  let scheduled: string | undefined;
  let ticket: string | undefined;
  function cancelNative() {
    if (ticket) {
      void NativePages.cancelQuery(extension, ticket);
      ticket = undefined;
    }
  }
  cleanup(() => {
    disposed = true;
    subscription++;
    queue.cancel();
    cancelNative();
  });
  // Acquire the native dependency accessor once per scope; the revision is cheap
  // and subscriptions stay mounted when a page is temporarily covered.
  effect(() => {
    const current = scope();
    const q = query();
    retry();
    if (!q) {
      subscription++;
      source.set(null);
      return;
    }
    const key = sourceKey(current, q);
    if (untracked(source)?.key === key) {
      return;
    }
    const ticket = ++subscription;
    source.set(null);
    connectionError.set(null);
    void NativePages.queryRevision(extension, current, q).then(
      (revision) => {
        if (!disposed && ticket === subscription) {
          source.set({ key, revision });
        }
      },
      (problem: unknown) => {
        if (!disposed && ticket === subscription) {
          connectionError.set(String(problem));
          loading.set(false);
        }
      },
    );
  });
  effect(() => {
    const current = scope();
    const q = query();
    const subscribed = source();
    const retryCount = retry();
    const visible = enabled();
    const key = q ? JSON.stringify([current, q]) : undefined;
    if (key !== previousKey) {
      applied = undefined;
      previousKey = key;
      data.set(undefined);
      error.set(null);
    }
    if (!visible || !q || !subscribed || subscribed.key !== sourceKey(current, q)) {
      queue.cancel();
      cancelNative();
      scheduled = undefined;
      loading.set(visible && !!q && !subscribed && !untracked(connectionError));
      return;
    }
    const revision = subscribed.revision();
    const identity = JSON.stringify([key, revision, retryCount]);
    if (identity === applied) {
      queue.cancel();
      cancelNative();
      scheduled = undefined;
      loading.set(false);
      return;
    }
    if (identity === scheduled) {
      return;
    }
    scheduled = identity;
    cancelNative();
    error.set(null);
    loading.set(true);
    queue.submit(
      () => {
        const force = retryCount !== forcedRetry;
        forcedRetry = retryCount;
        const currentTicket = `${moduleTicket}-${++nextTicket}`;
        ticket = currentTicket;
        return NativePages.queryResource(extension, current, q, currentTicket, force).finally(
          () => {
            if (ticket === currentTicket) {
              ticket = undefined;
            }
          },
        );
      },
      (value) => {
        scheduled = undefined;
        applied = identity;
        data.set(value as T);
        loading.set(false);
      },
      (problem: unknown) => {
        scheduled = undefined;
        error.set(String(problem));
        loading.set(false);
      },
    );
  });
  return {
    data,
    loading,
    error: () => connectionError() ?? error(),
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
