import type { InfiniteQueryResource } from "naviwealth-sdk/runtime";

/** View of a typed paged collection, independent of its native envelope. */
export type AssetPages<T> = Pick<
  InfiniteQueryResource<unknown, T>,
  | "listKey"
  | "previous"
  | "items"
  | "loading"
  | "error"
  | "hasMore"
  | "loadMore"
  | "retry"
  | "total"
>;
