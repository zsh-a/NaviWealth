import type { NaviExtension } from "./index";

/** An exact result is published with its presentation and authority identity. */
export type QueryResult<T> = {
  key: string;
  subject: string;
  authority: string;
  identity: string;
  value: T;
};

export type PresentationRequest = { key: string; subject: string };

/** Native revision: epoch, installed generation, source revision, dependency
 * authorization. Source changes refresh data; authority changes revoke the
 * previous projection, even when the query's parameters are unchanged. */
export function queryAuthority(revision: string): string | undefined {
  const parts = revision.split(":");
  return parts.length === 4 && parts.every((part) => /^\d+$/.test(part))
    ? [parts[0], parts[1], parts[3]].join(":")
    : undefined;
}

export function presentedResult<T>(
  result: QueryResult<T> | undefined,
  request: PresentationRequest | null,
  authority: string | undefined,
): QueryResult<T> | undefined {
  return result &&
    request &&
    authority &&
    result.subject === request.subject &&
    result.authority === authority
    ? result
    : undefined;
}

export type PageSelector<T, R = unknown> = (value: T) => NaviExtension.Page<R> | null | undefined;

/** A prefix of one immutable native source revision. During a refresh, the
 * previous authorized prefix remains displayed until the new prefix is ready. */
export type PagePrefix<T> = {
  key: string | null;
  revision: string | undefined;
  pages: readonly T[];
  pending: readonly T[];
  target: number;
};

export function pagePrefix<T>(
  key: string | null,
  revision: string | undefined,
  previous?: PagePrefix<T>,
): PagePrefix<T> {
  if (previous?.key === key && previous.revision === revision) {
    return previous;
  }
  const authority = revision && queryAuthority(revision);
  if (
    previous &&
    key !== null &&
    previous.key === key &&
    authority &&
    previous.revision &&
    queryAuthority(previous.revision) === authority
  ) {
    // Offset pages from different revisions cannot be stitched together:
    // inserting or removing a preceding row shifts every subsequent offset.
    return { ...previous, revision, pending: [] };
  }
  return { key, revision, pages: [], pending: [], target: 1 };
}

export type PresentedPages<T> = {
  key: string;
  subject: string;
  pages: readonly T[];
  authority: string;
  revision: () => string;
};

/** The viewport may hold one accepted prefix across a filter change. It never
 * feeds the offset accumulator. Keep observing its grant even when the next
 * filter needs a different dependency subscription (e.g. meals → all). */
export function presentedPages<T>(
  key: string | null,
  subject: string | null,
  revision: (() => string) | undefined,
  prefix: PagePrefix<T> | undefined,
  previous?: PresentedPages<T>,
): PresentedPages<T> | undefined {
  if (!key || !subject) {
    return undefined;
  }
  const authority = revision && queryAuthority(revision());
  if (revision && !authority) {
    return undefined;
  }
  if (
    revision &&
    authority &&
    prefix?.key === key &&
    prefix.pages.length &&
    prefix.revision &&
    queryAuthority(prefix.revision) === authority
  ) {
    return { key, subject, pages: prefix.pages, authority, revision };
  }
  if (
    previous?.subject === subject &&
    (!revision || previous.authority === authority) &&
    queryAuthority(previous.revision()) === previous.authority
  ) {
    return previous;
  }
  return undefined;
}

function tail<T>(pages: readonly T[], select: PageSelector<T>) {
  const last = pages.at(-1);
  return last === undefined ? undefined : select(last);
}

export function hasMorePages<T>(pages: readonly T[], select: PageSelector<T>) {
  const last = tail(pages, select);
  return !!last && last.offset + last.items.length < last.total;
}

export function needsPage<T>(prefix: PagePrefix<T>, select: PageSelector<T>) {
  return (
    prefix.pending.length === 0 ||
    (prefix.pending.length < prefix.target && hasMorePages(prefix.pending, select))
  );
}

/** Keep the last request attached at rest so it observes source revisions. */
export function pageOffset<T>(prefix: PagePrefix<T>, select: PageSelector<T>) {
  const last = tail(prefix.pending, select);
  return last ? last.offset + (needsPage(prefix, select) ? last.items.length : 0) : 0;
}

export function acceptPage<T>(
  prefix: PagePrefix<T>,
  value: T,
  select: PageSelector<T>,
): PagePrefix<T> {
  if (!needsPage(prefix, select)) {
    return prefix;
  }
  const page = select(value);
  if (!page) {
    // Some query envelopes have a valid non-paged state (no selected
    // allocation, reading still running). Publish that state, not stale rows.
    return { ...prefix, pending: [value], pages: [value], target: 1 };
  }
  if (page.offset !== pageOffset(prefix, select)) {
    return prefix;
  }
  const pending = [...prefix.pending, value];
  if (pending.length < prefix.target && hasMorePages(pending, select)) {
    return { ...prefix, pending };
  }
  return { ...prefix, pending, pages: pending, target: pending.length };
}

export function requestMore<T>(prefix: PagePrefix<T>, select: PageSelector<T>): PagePrefix<T> {
  if (needsPage(prefix, select) || !hasMorePages(prefix.pages, select)) {
    return prefix;
  }
  return { ...prefix, target: prefix.target + 1 };
}

/** Compare immutable JSON projections, not entire query results or live objects. */
export function sameSnapshot(a: unknown, b: unknown): boolean {
  if (a === b) {
    return true;
  }
  if (!a || !b || typeof a !== "object" || typeof b !== "object") {
    return false;
  }
  if (Array.isArray(a)) {
    if (!Array.isArray(b) || a.length !== b.length) {
      return false;
    }
    for (let i = 0; i < a.length; i++) {
      if (!sameSnapshot(a[i], b[i])) {
        return false;
      }
    }
    return true;
  }
  if (Array.isArray(b)) {
    return false;
  }
  const left = a as Record<string, unknown>;
  const right = b as Record<string, unknown>;
  const keys = Object.keys(left);
  if (keys.length !== Object.keys(right).length) {
    return false;
  }
  for (const key of keys) {
    if (!Object.hasOwn(right, key) || !sameSnapshot(left[key], right[key])) {
      return false;
    }
  }
  return true;
}
