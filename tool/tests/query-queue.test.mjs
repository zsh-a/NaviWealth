import assert from "node:assert/strict";
import { test } from "node:test";
import { readingForPeriod } from "../../extensions/review-overview/src/projection.ts";
import { LatestRead } from "../../extensions/sdk/query-queue.ts";
import { sameSnapshot } from "../../extensions/sdk/query-state.ts";

test("fresh snapshots preserve only equal sections and ordered rows", () => {
  const row = { id: "one", items: [null, { value: "2" }, 3] };
  assert.ok(sameSnapshot(row, { items: [null, { value: "2" }, 3], id: "one" }));
  assert.ok(!sameSnapshot(row, { ...row, items: [null, { value: 2 }, 3] }));
  assert.ok(!sameSnapshot([1, 2], [2, 1]));
  assert.ok(!sameSnapshot([], {}));
  assert.ok(!sameSnapshot({ x: undefined }, { y: undefined }));
  assert.ok(!sameSnapshot(row, { ...row, extra: null }));
});

const turn = () => new Promise((resolve) => setImmediate(resolve));

test("synchronous signal edits dispatch only the final query", async () => {
  const queue = new LatestRead();
  const dispatched = [];
  for (const query of ["old-filter", "old-page", "current"]) {
    queue.submit(
      () => { dispatched.push(query); return Promise.resolve(query); },
      (value) => assert.equal(value, "current"),
      assert.fail,
    );
  }
  await turn();
  assert.deepEqual(dispatched, ["current"]);
});

test("only the newest queued read executes and publishes after running work", async () => {
  const queue = new LatestRead();
  const dispatched = [];
  const applied = [];
  let finish;
  const first = new Promise((resolve) => { finish = resolve; });
  const submit = (id, result) => queue.submit(
    () => { dispatched.push(id); return result; },
    (value) => applied.push(value),
    assert.fail,
  );
  submit("a", first);
  await turn();
  submit("b", Promise.resolve("b"));
  submit("c", Promise.resolve("c"));
  finish("a");
  await turn();
  assert.deepEqual(dispatched, ["a", "c"]);
  assert.deepEqual(applied, ["c"]);
});

test("cancel discards undispatched work and suppresses results of running reads", async () => {
  const queue = new LatestRead();
  let started = 0;
  let finish;
  const running = new Promise((resolve) => { finish = resolve; });
  queue.submit(() => running, assert.fail, assert.fail);
  await turn();
  queue.submit(() => { started++; return Promise.resolve(); }, assert.fail, assert.fail);
  queue.cancel();
  finish();
  await turn();
  assert.equal(started, 0);
  queue.submit(() => { started++; return Promise.resolve(7); }, (value) => assert.equal(value, 7), assert.fail);
  await turn();
  assert.equal(started, 1);
});

test("presentation is retained for parameter changes, never another subject or authority", async () => {
  const { presentedResult, queryAuthority } = await import("../../extensions/sdk/query-state.ts");
  const authority = queryAuthority("1:4:10:0");
  const result = { key: "month", subject: "portfolio", authority, identity: "month-10", value: [10, 20] };
  const request = { key: "year", subject: "portfolio" };
  // Ordinary committed data revision changes keep the last authorized result.
  assert.equal(presentedResult(result, request, queryAuthority("1:4:11:0")), result);
  assert.notEqual(result.key, request.key);
  // New object, revoked scope, extension update or dependency grant change.
  assert.equal(presentedResult(result, { key: "year", subject: "other" }, authority), undefined);
  assert.equal(presentedResult(result, request, queryAuthority("unavailable:11")), undefined);
  assert.equal(presentedResult(result, request, queryAuthority("1:5:11:0")), undefined);
  assert.equal(presentedResult(result, request, queryAuthority("1:4:11:1")), undefined);
  assert.equal(presentedResult(result, null, authority), undefined);
});

test("an incremental prefix appends only contiguous pages and stops at the end", async () => {
  const { pagePrefix, acceptPage: acceptPageWith, requestMore: requestMoreWith, needsPage: needsPageWith, pageOffset: pageOffsetWith, hasMorePages: hasMorePagesWith } = await import("../../extensions/sdk/query-state.ts");
  const select = value => value.page;
  const acceptPage = (...args) => acceptPageWith(...args, select);
  const requestMore = (...args) => requestMoreWith(...args, select);
  const needsPage = (...args) => needsPageWith(...args, select);
  const pageOffset = (...args) => pageOffsetWith(...args, select);
  const hasMorePages = (...args) => hasMorePagesWith(...args, select);
  const page = (offset, items, total = 5) => ({ page: { offset, limit: 2, total, items } });
  let prefix = pagePrefix("all", "1:4:10:0");
  assert.equal(pageOffset(prefix), 0);
  assert.equal(needsPage(prefix), true);
  prefix = acceptPage(prefix, page(0, [1, 2]));
  assert.equal(needsPage(prefix), false);
  assert.equal(hasMorePages(prefix.pages), true);
  prefix = requestMore(prefix);
  assert.equal(pageOffset(prefix), 2);
  assert.equal(needsPage(prefix), true);
  // Multiple near-end events cannot queue additional requests.
  assert.equal(requestMore(prefix), prefix);
  assert.equal(acceptPage(prefix, page(0, [1, 2])), prefix);
  prefix = acceptPage(prefix, page(2, [3, 4]));
  assert.deepEqual(prefix.pages.flatMap((p) => p.page.items), [1, 2, 3, 4]);
  prefix = acceptPage(requestMore(prefix), page(4, [5]));
  assert.equal(hasMorePages(prefix.pages), false);
  assert.equal(requestMore(prefix), prefix);
  assert.equal(acceptPage(prefix, page(4, [5])), prefix);
  assert.deepEqual(prefix.pages.flatMap((p) => p.page.items), [1, 2, 3, 4, 5]);
});

test("source changes rebuild the prefix from offset zero and publish it atomically", async () => {
  const { pagePrefix, acceptPage: acceptPageWith, requestMore: requestMoreWith, needsPage: needsPageWith, pageOffset: pageOffsetWith, hasMorePages: hasMorePagesWith } = await import("../../extensions/sdk/query-state.ts");
  const select = value => value.page;
  const acceptPage = (...args) => acceptPageWith(...args, select);
  const requestMore = (...args) => requestMoreWith(...args, select);
  const needsPage = (...args) => needsPageWith(...args, select);
  const pageOffset = (...args) => pageOffsetWith(...args, select);
  const hasMorePages = (...args) => hasMorePagesWith(...args, select);
  const page = (offset, items, total = 6) => ({ page: { offset, limit: 2, total, items } });
  let prefix = acceptPage(pagePrefix("all", "1:4:10:0"), page(0, [1, 2]));
  prefix = acceptPage(requestMore(prefix), page(2, [3, 4]));
  const earlier = prefix.pages;
  // A new row at the start shifts all offsets. Keep the old view while
  // rebuilding the same depth, never combine the two different revisions.
  prefix = pagePrefix("all", "1:4:11:0", prefix);
  assert.equal(prefix.pages, earlier);
  assert.equal(pageOffset(prefix), 0);
  assert.equal(acceptPage(prefix, page(2, [2, 3])), prefix);
  prefix = acceptPage(prefix, page(0, [0, 1]));
  assert.equal(pageOffset(prefix), 2);
  assert.equal(prefix.pages, earlier);
  assert.equal(needsPage(prefix), true);
  prefix = acceptPage(prefix, page(2, [2, 3]));
  assert.deepEqual(prefix.pages.flatMap((p) => p.page.items), [0, 1, 2, 3]);
  assert.equal(needsPage(prefix), false);
  // A mass deletion shortens the requested prefix and an empty page is an
  // accepted result, not a failed first read or an infinite load loop.
  prefix = pagePrefix("all", "1:4:12:0", requestMore(prefix));
  prefix = acceptPage(prefix, page(0, [], 0));
  assert.equal(prefix.target, 1);
  assert.equal(prefix.pages.length, 1);
  assert.equal(needsPage(prefix), false);
  assert.equal(hasMorePages(prefix.pages), false);
});

test("filter and authority changes clear accumulated rows and interrupted rebuilds", async () => {
  const { pagePrefix, acceptPage: acceptPageWith, requestMore: requestMoreWith, pageOffset: pageOffsetWith } = await import("../../extensions/sdk/query-state.ts");
  const select = value => value.page;
  const acceptPage = (...args) => acceptPageWith(...args, select);
  const requestMore = (...args) => requestMoreWith(...args, select);
  const pageOffset = (...args) => pageOffsetWith(...args, select);
  const page = (offset, items, total = 6) => ({ page: { offset, limit: 2, total, items } });
  let prefix = acceptPage(pagePrefix("all", "1:4:10:0"), page(0, [1, 2]));
  prefix = acceptPage(requestMore(prefix), page(2, [3, 4]));
  prefix = pagePrefix("all", "1:4:11:0", prefix);
  prefix = acceptPage(prefix, page(0, [0, 1]));
  // A concurrent second revision interrupts the partial first rebuild.
  prefix = pagePrefix("all", "1:4:12:0", prefix);
  assert.deepEqual(prefix.pending, []);
  assert.equal(pageOffset(prefix), 0);
  for (const [key, revision] of [
    ["filter", "1:4:12:0"], ["all", "unavailable:1"], ["all", undefined],
    ["all", "1:4:12:1"], ["all", "1:5:12:0"], ["all", "2:4:12:0"],
  ]) {
    const changed = pagePrefix(key, revision, prefix);
    assert.deepEqual(changed.pages, []);
    assert.deepEqual(changed.pending, []);
    assert.equal(changed.target, 1);
  }
});


test("nested page selection independently retains metadata and handles unpaged states", async () => {
  const { pagePrefix, acceptPage, requestMore, needsPage, pageOffset, hasMorePages } = await import("../../extensions/sdk/query-state.ts");
  const select = result => result.detail?.items;
  const result = (offset, items) => ({ summary: "account", detail: { items: { offset, limit: 2, total: 3, items } } });
  let prefix = acceptPage(pagePrefix("account", "1:4:10:0"), result(0, [1, 2]), select);
  assert.equal(hasMorePages(prefix.pages, select), true);
  prefix = requestMore(prefix, select);
  assert.equal(pageOffset(prefix, select), 2);
  prefix = acceptPage(prefix, result(2, [3]), select);
  assert.deepEqual(prefix.pages.flatMap(value => select(value).items), [1, 2, 3]);
  assert.equal(needsPage(prefix, select), false);
  prefix = pagePrefix("account", "1:4:11:0", prefix);
  const unavailable = { summary: "not available", detail: null };
  prefix = acceptPage(prefix, unavailable, select);
  assert.deepEqual(prefix.pages, [unavailable]);
  assert.equal(needsPage(prefix, select), false);
  assert.equal(hasMorePages(prefix.pages, select), false);
});

test("filter continuity is presentation-only and watches both grants", async () => {
  const { pagePrefix, presentedPages } = await import("../../extensions/sdk/query-state.ts");
  let old = "1:4:10:0";
  const prefix = { ...pagePrefix("all", old), pages: ["a", "b"] };
  const shown = presentedPages("all", "timeline", () => old, prefix);
  const next = pagePrefix("meal", "1:4:11:0", prefix);
  assert.deepEqual(next.pages, []);
  const filter = (revision, subject = "timeline") =>
    presentedPages("meal", subject, revision, next, shown);
  assert.equal(filter(undefined), shown);
  assert.equal(filter(() => "1:4:11:0"), shown);
  assert.equal(filter(undefined, "other-scope"), undefined);
  assert.equal(filter(() => "unavailable:4"), undefined);
  assert.equal(filter(() => "1:5:11:0"), undefined);
  assert.equal(presentedPages(null, null, undefined, next, shown), undefined);
  const ready = { ...next, pages: ["c"] };
  assert.deepEqual(presentedPages("meal", "timeline", () => next.revision, ready, shown).pages, ["c"]);
  old = "1:4:12:1";
  assert.equal(filter(undefined), undefined);
  assert.equal(filter(() => "1:4:11:0"), undefined);
});

test("an independent reading can lead or lag the report but never changes its period", () => {
  const week = {
    selection: { period: "week", back: 1, currency: "CNY" },
    current: { from: "2026-11-23", to: "2026-11-29" },
  };
  const month = {
    selection: { ...week.selection, period: "month" },
    current: { from: "2026-11-01", to: "2026-11-30" },
  };
  assert.equal(readingForPeriod(week, month, week), week);
  assert.equal(readingForPeriod(month, week, week), undefined);
  assert.equal(readingForPeriod(month, month, week), month);
  assert.equal(readingForPeriod(week, undefined, week), undefined);
  assert.equal(readingForPeriod(undefined, week, week), undefined);
  assert.equal(readingForPeriod(week, { ...week, current: month.current }), undefined);
  assert.equal(readingForPeriod(week, { ...week, selection: { ...week.selection, currency: "USD" } }), undefined);
});
