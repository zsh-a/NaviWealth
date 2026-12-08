import assert from "node:assert/strict";
import { test } from "node:test";
import { LatestRead } from "../../extensions/sdk/query-queue.ts";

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
