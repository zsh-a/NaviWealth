import assert from "node:assert/strict";
import { test } from "node:test";
import { LatestRead, QueryCache } from "../../extensions/native-sdk/query-queue.ts";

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

test("cache shares exact revision, invalidates on change or force and retries failures", async () => {
  const cache = new QueryCache(2);
  let count = 0;
  const load = () => Promise.resolve(++count);
  const original = cache.read("a", "1", load);
  assert.equal(cache.read("a", "1", load), original);
  assert.equal(await original, 1);
  assert.equal(await cache.read("a", "2", load), 2);
  assert.equal(await cache.read("a", "2", load, true), 3);
  await assert.rejects(cache.read("b", "1", () => Promise.reject(Error("offline"))), /offline/);
  assert.equal(await cache.read("b", "1", load), 4);
  await cache.read("c", "1", load);
  assert.equal(await cache.read("a", "2", load), 6);
});
