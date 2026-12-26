import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const checker = fileURLToPath(new URL("../check.sh", import.meta.url));

// Only --plan is exercised in miniature Git repositories. Actual builds run
// against the real project, never fake dependency workspaces.
function repository(t) {
  const cwd = mkdtempSync(join(tmpdir(), "naviwealth-check-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", args, { cwd, stdio: "pipe", encoding: "utf8" }).trim();
  const write = (name, value) => {
    const path = join(cwd, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, value);
  };
  git("init", "-q");
  git("config", "user.name", "Checker fixture");
  git("config", "user.email", "fixture@example.test");
  git("config", "commit.gpgsign", "false");
  mkdirSync(join(cwd, "tool/ci"), { recursive: true });
  for (const file of ["check.py", "plan.py"]) {
    copyFileSync(join(dirname(checker), "ci", file), join(cwd, "tool/ci", file));
  }
  copyFileSync(checker, join(cwd, "tool/check.sh"));
  write(".gitignore", "ignored/\n");
  write("crates/navi-health/tests/body.rs", "old");
  write("apps/nsh-client/tests/headless.rs", "mod assistant;\n");
  write("apps/nsh-client/tests/assistant/mod.rs", "mod responses;\n");
  write("apps/nsh-client/tests/extension_flows.rs", "mod packages;\n");
  write("apps/nsh-client/tests/assistant/responses.rs", "old");
  write("apps/nsh-client/tests/ui/scale-mixed.test.ts", "old");
  write("apps/nsh-client/android/app/Host.kt", "old");
  git("add", ".");
  git("commit", "-qm", "baseline");
  git("update-ref", "refs/remotes/origin/main", "HEAD");
  const plan = (...args) =>
    execFileSync("bash", ["tool/check.sh", "--plan", ...args], { cwd, encoding: "utf8" });
  return { git, write, plan };
}

test("scope includes commits, staged, working and untracked files without full mixed runs", (t) => {
  const { git, write, plan } = repository(t);
  write("crates/navi-health/tests/body.rs", "committed");
  git("add", ".");
  git("commit", "-qm", "health fixture");
  write("apps/nsh-client/tests/assistant/responses.rs", "staged");
  git("add", "apps/nsh-client/tests/assistant/responses.rs");
  write("apps/nsh-client/tests/assistant/responses.rs", "old"); // staged reversal
  write("apps/nsh-client/android/app/Host.kt", "unstaged");
  write("apps/nsh-client/tests/ui/scale-mixed.test.ts", "changed");
  write("crates/navi-finance/tests/with spaces.rs", "untracked");
  write("ignored/extensions/test.ts", "ignored");
  const result = plan();
  assert.match(result, /cd crates\/navi-health && cargo test --locked/);
  assert.match(result, /cd crates\/navi-finance && cargo test --locked/);
  assert.match(result, /cargo test --locked --test headless assistant::responses::/);
  assert.match(result, /NW_PREVIEW=afu-wl-scale nsh test tests\/ui\/scale-mixed.test.ts/);
  assert.match(result, /gradlew -p apps\/nsh-client\/android testReleaseUnitTest lintRelease/);
  assert.doesNotMatch(result, /cargo test --locked --no-fail-fast/);
  assert.doesNotMatch(result, /nsh test tests\/extension-store-native.test.ts/);
  assert.doesNotMatch(result, /npm run check/);
});

test("native flows start with their own route, fixtures and model transport", (t) => {
  const { write, plan } = repository(t);
  for (const name of ["assistant-extension", "assistant-tasks", "body-detail", "event-review", "statement"]) {
    write("apps/nsh-client/tests/ui/" + name + "-native.test.ts", "changed");
  }
  const output = plan();
  assert.match(output, /NW_PREVIEW_ROUTE=assistant-extension nsh test --target linux tests\/ui\/assistant-extension-native/);
  assert.match(output, /python3 tests\/fixtures\/assistant-sse.py nsh test --target linux tests\/ui\/assistant-tasks-native/);
  assert.match(output, /NW_PREVIEW=weights nsh test --target linux tests\/ui\/body-detail-native/);
  assert.match(output, /NW_PREVIEW=account,event-review NW_PREVIEW_BASE_URL=http:\/\/127\.0\.0\.1:18799\/v1 nsh test --target linux tests\/ui\/event-review-native/);
  assert.match(output, /NW_PREVIEW=statement-review NW_PREVIEW_ROUTE=statement-import nsh test --target linux tests\/ui\/statement-native/);
});

test("clean main checks last commit; explicit base and rename boundaries are honored", (t) => {
  const { git, write, plan } = repository(t);
  write("crates/navi-health/tests/body.rs", "changed");
  git("add", ".");
  git("commit", "-qm", "health");
  git("update-ref", "refs/remotes/origin/main", "HEAD");
  assert.match(plan(), /cd crates\/navi-health && cargo test --locked/);
  assert.doesNotMatch(plan("--base", "HEAD"), /cargo test/);
  git("mv", "crates/navi-health/tests/body.rs", "apps/nsh-client/android/body.kt");
  const renamed = plan();
  assert.match(renamed, /cd crates\/navi-health && cargo test --locked/);
  assert.match(renamed, /testReleaseUnitTest lintRelease/);
});

test("focused and CI modes do not depend on changed paths", (t) => {
  const { plan } = repository(t);
  assert.match(plan("--rust", "navi-finance", "trade"), /cd crates\/navi-finance && cargo test --locked trade/);
  const core = plan("--ci", "rust-core");
  assert.match(core, /--lib --test backup_file --test extension_export --test extension_store/);
  assert.match(core, /cargo test --locked --doc/);
  assert.doesNotMatch(core, /--test headless|--test extension_flows/);
  const extensions = plan("--ci", "extensions");
  assert.match(extensions, /npm run check/);
  assert.match(extensions, /node tool\/build-native-test-app.mjs --check/);
  assert.match(plan("--ci", "rust-headless"), /cargo test --locked --test headless/);
  assert.match(plan("--ci", "rust-extensions"), /cargo test --locked --test extension_flows/);
  assert.match(plan("--ci", "store"), /NW_EXTENSION_STORE_PUBLIC_KEY=.* cargo test --locked --test extension_store -- --ignored/);
  assert.match(plan("--ci", "android-host"), /runtime[\s\S]*testReleaseUnitTest lintRelease/);
});

test("source edits keep feedback bounded while native declarations check TSX freshness", (t) => {
  const { write, plan } = repository(t);
  write("apps/nsh-client/src/features/settings/ui/model.rs", "new source");
  let result = plan();
  assert.match(result, /cargo test --locked --lib/);
  assert.doesNotMatch(result, /cargo test --locked --no-fail-fast|nsh test |build-native-test-app/);
  write("apps/nsh-client/src/lib.rs", "changed native exports");
  write("apps/nsh-client/tests/assistant/responses.rs", "changed flow");
  result = plan();
  assert.match(result, /nsh check/);
  assert.match(result, /node tool\/build-native-test-app.mjs --check/);
  assert.match(result, /cargo test --locked --lib/);
  assert.match(result, /cargo test --locked --test headless assistant::responses::/);
  assert.doesNotMatch(result, /nsh test |--test extension_flows/);
});

test("documentation and workflow tooling changes avoid application builds", (t) => {
  const { write, plan } = repository(t);
  write("docs/architecture/example.md", "guide");
  let result = plan();
  assert.match(result, /node tool\/check-docs.mjs/);
  assert.doesNotMatch(result, /cargo |nsh |npm |unittest discover/);
  write("tool/ci/extra.py", "changed workflow planner");
  write("tool/release.sh", "changed release entry");
  result = plan();
  assert.match(result, /node --test tool\/tests\/check-script.test.mjs/);
  assert.match(result, /python3 -B -m unittest discover/);
  assert.doesNotMatch(result, /cargo |nsh |npm /);
});

test("assistant runner changes replay locally without calling a live model", (t) => {
  const { write, plan } = repository(t);
  write("tool/assistant-eval.py", "changed driver");
  assert.match(plan(), /assistant-eval\.py replay/);
  assert.match(plan("--ci", "rust-headless"), /assistant-eval\.py replay/);
  assert.match(plan("--ci", "agent-replay"), /assistant-eval\.py replay/);
  assert.doesNotMatch(plan("--ci", "rust-assistant"), /assistant-eval|--skip/);
  assert.match(plan("--ci", "rust-business"), /--skip assistant:: --skip shell::/);
  const full = plan("--full");
  assert.equal(full.match(/assistant-eval\.py replay/g)?.length, 1);
  assert.doesNotMatch(full, /assistant-eval\.py live/);
});

test("extension tooling, package tests and benchmark fixtures use their owning checks", (t) => {
  const { write, plan } = repository(t);
  write("tool/tests/extension-i18n.test.mjs", "test");
  assert.match(plan(), /cd extensions && npm run check/);
  write("apps/nsh-client/tests/packages/extension_pairs.rs", "flow");
  assert.match(plan(), /--test extension_flows packages::extension_pairs::/);
  write("apps/nsh-client/tests/fixtures/agent_scenarios.rs", "case");
  assert.match(plan(), /assistant-eval\.py replay/);
});

test("batch changed modules once per binary and let a root edit select all flows", (t) => {
  const { write, plan } = repository(t);
  write("apps/nsh-client/tests/assistant/responses.rs", "changed");
  write("apps/nsh-client/tests/ledger/trade.rs", "changed");
  let result = plan();
  assert.equal(result.match(/cargo test --locked --test headless/g)?.length, 1);
  assert.match(result, /--test headless -- assistant::responses:: ledger::trade::/);
  write("apps/nsh-client/tests/headless.rs", "mod assistant;\nmod ledger;\n");
  result = plan();
  assert.match(result, /cargo test --locked --test headless\)/);
  assert.doesNotMatch(result, /responses::|trade::/);
  assert.match(result, /assistant-eval\.py replay/);
});

test("incremental mixed UI checks keep one file per runner and the scale preview", (t) => {
  const { write, plan } = repository(t);
  write("apps/nsh-client/tests/ui/scale-mixed.test.ts", "scale");
  write("apps/nsh-client/tests/ui/assets-native-mixed.test.ts", "assets");
  const output = plan("--changed-ui", "HEAD");
  assert.match(output, /NW_PREVIEW=afu-wl-scale nsh test tests\/ui\/scale-mixed.test.ts\)/);
  assert.match(output, /nsh test tests\/ui\/assets-native-mixed.test.ts\)/);
  assert.doesNotMatch(output, /cargo test|--changed/);
  write("apps/nsh-client/tests/ui/scale-mixed.test.ts", "old");
  assert.doesNotMatch(plan("--changed-ui", "HEAD"), /scale-mixed/);
  write("apps/nsh-client/tests/ui/chart-frame.ts", "shared");
  assert.match(plan("--changed-ui", "HEAD"), /scale-mixed/);
});
