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
