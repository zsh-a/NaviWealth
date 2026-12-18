"""Release intent and publishing orchestration using temporary Git repositories."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
import unittest


TOOL = Path(__file__).resolve().parents[1]
APP = "apps/nsh-client"


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.repo = self.root / "repo"
        self.remote = self.root / "remote.git"
        self.repo.mkdir()
        self.git("init", "--bare", str(self.remote))
        self.git("init", "-b", "main")
        self.git("config", "user.email", "release-fixture@example.invalid")
        self.git("config", "user.name", "Release Fixture")
        self.git("remote", "add", "origin", str(self.remote))

        (self.repo / "tool").mkdir()
        for name in ("release.py", "release.sh"):
            shutil.copy2(TOOL / name, self.repo / "tool" / name)
        self.write("tool/clean-nsh-build-cache.sh", "#!/bin/bash\nexit 0\n")
        self.write(
            "tool/build-native-test-app.mjs",
            """import fs from "node:fs";
const app = "apps/nsh-client";
const path = app + "/tests/fixtures/mixed-app.json";
const metadata = fs.readFileSync(app + "/nsh.json", "utf8");
if (process.argv.includes("--check")) {
    if (process.env.FAIL_FIXTURE === "check" ||
        fs.readFileSync(path, "utf8") !== metadata) process.exit(1);
} else {
    fs.writeFileSync(path, metadata);
    if (process.env.FAIL_FIXTURE === "generate") process.exit(1);
}
""",
        )
        self.write("extensions/store-offline.json", '{"entries":[{"min_app_version":"1.0.0"}]}')
        self.write_metadata("1.2.3", 7)
        self.write(f"{APP}/tests/fixtures/mixed-app.json", self.metadata_text())
        self.commit("Initial release")
        self.git("tag", "-a", "nsh-v1.2.3", "-m", "Initial release")
        self.git("push", "origin", "main", "nsh-v1.2.3")
        self.base = self.git("rev-parse", "HEAD")

        tools = self.root / "bin"
        tools.mkdir()
        nsh = tools / "nsh"
        nsh.write_text("#!/bin/bash\necho 'nsh 0.10.1 (fixture)'\n")
        nsh.chmod(0o755)
        self.env = {**os.environ, "PATH": str(tools) + os.pathsep + os.environ["PATH"]}

    def write(self, name, contents):
        file = self.repo / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(contents, encoding="utf-8")

    def metadata_text(self):
        return (self.repo / APP / "nsh.json").read_text()

    def write_metadata(self, version, build):
        self.write(f"{APP}/nsh.json", json.dumps({"version": version, "build": build}) + "\n")
        self.write(
            f"{APP}/Cargo.toml",
            f'[package]\nname = "naviwealth-app"\nversion = "{version}"\n'
            '[dependencies]\nnsh-core = "=0.10.1"\n',
        )
        self.write(
            f"{APP}/Cargo.lock",
            'version = 4\n\n[[package]]\nname = "other"\nversion = "1.2.3"\n\n'
            f'[[package]]\nname = "naviwealth-app"\nversion = "{version}"\n'
            'dependencies = [\n "other",\n]\n\n[[package]]\nname = "zzz"\nversion = "1.2.3"\n',
        )

    def git(self, *args):
        return subprocess.run(
            ["git", *args], cwd=self.repo, check=True, capture_output=True, text=True
        ).stdout.strip()

    def remote_head(self):
        return self.git("--git-dir", str(self.remote), "rev-parse", "refs/heads/main")

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "--allow-empty", "-m", message)

    def release(self, *args, fail_fixture=None):
        env = self.env.copy()
        if fail_fixture:
            env["FAIL_FIXTURE"] = fail_fixture
        return subprocess.run(
            ["bash", "tool/release.sh", *args],
            cwd=self.repo,
            capture_output=True,
            text=True,
            env=env,
            check=False,
        )

    def intent(self):
        return subprocess.run(
            ["python3", "tool/release.py", "intent"],
            cwd=self.repo,
            text=True,
            capture_output=True,
            check=False,
        )

    def assert_success(self, result):
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def assert_clean(self):
        self.assertEqual(self.git("status", "--porcelain"), "")

    def assert_release(self, version, build):
        metadata = json.loads(self.metadata_text())
        self.assertEqual((metadata["version"], metadata["build"]), (version, build))
        manifest = tomllib.loads((self.repo / APP / "Cargo.toml").read_text())
        self.assertEqual(manifest["package"]["version"], version)
        lock = tomllib.loads((self.repo / APP / "Cargo.lock").read_text())
        versions = {package["name"]: package["version"] for package in lock["package"]}
        self.assertEqual(versions, {"other": "1.2.3", "naviwealth-app": version, "zzz": "1.2.3"})
        self.assertEqual((self.repo / APP / "tests/fixtures/mixed-app.json").read_text(), self.metadata_text())
        result = self.intent()
        self.assert_success(result)
        self.assertEqual(result.stdout.strip(), f"nsh-v{version}")
        self.assert_clean()

    def test_intent_reads_committed_metadata_only(self):
        result = self.intent()
        self.assert_success(result)
        self.assertEqual(result.stdout, "")
        self.commit("Prepare\n\nNaviWealth-Release: nsh-v1.2.3")
        self.write(f"{APP}/nsh.json", "{}")
        result = self.intent()
        self.assert_success(result)
        self.assertEqual(result.stdout, "nsh-v1.2.3\n")

    def test_intent_rejects_duplicate_invalid_and_mismatched_trailers(self):
        invalid = [
            "NaviWealth-Release: nsh-v1.2.3\nNaviWealth-Release: nsh-v1.2.3",
            "NaviWealth-Release: nsh-v01.2.3",
            "NaviWealth-Release: nsh-v1.2.3-rc.1",
            "NaviWealth-Release: nsh-v1.2.3+test",
            "NaviWealth-Release:",
            "NaviWealth-Release: nsh-v1.2.4",
        ]
        for trailer in invalid:
            with self.subTest(trailer=trailer):
                self.commit(f"Prepare\n\n{trailer}")
                result = self.intent()
                self.assertNotEqual(result.returncode, 0, result.stdout)
                self.assertEqual(result.stdout, "")

    def test_intent_requires_cargo_lock_and_valid_build(self):
        self.write(f"{APP}/Cargo.lock", '[ [invalid] ]')
        self.commit("Prepare\n\nNaviWealth-Release: nsh-v1.2.3")
        self.assertNotEqual(self.intent().returncode, 0)
        self.write_metadata("1.2.3", True)
        self.commit("Prepare\n\nNaviWealth-Release: nsh-v1.2.3")
        self.assertNotEqual(self.intent().returncode, 0)

    def test_release_requires_a_host_that_can_run_the_catalog(self):
        self.write("extensions/store-offline.json", json.dumps({
            "entries": [{"min_app_version": "1.2.9"}, {"min_app_version": "1.2.10"}]
        }))
        self.commit("Update catalog")
        original = self.git("rev-parse", "HEAD")
        for args in [(), ("--version", "1.2.9")]:
            result = self.release(*args, "--notes", "Release highlights")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("--version 1.2.10", result.stderr)
            self.assert_clean()
            self.assertEqual(self.git("rev-parse", "HEAD"), original)
            self.assertEqual(self.remote_head(), self.base)
        self.assert_success(self.release("--version", "1.2.10", "--notes", "Release highlights"))
        self.assert_release("1.2.10", 8)

    def test_default_patch_pushes_main_only_and_retry_reuses_commit(self):
        # Even user-configured automatic annotated-tag pushes are disabled.
        self.git("tag", "-a", "local-annotation", "-m", "local annotation")
        self.git("config", "push.followTags", "true")
        self.commit("Fix a bug")
        result = self.release()
        self.assert_success(result)
        sha = self.git("rev-parse", "HEAD")
        self.assertEqual(self.remote_head(), sha)
        self.assertIn(sha, result.stdout)
        self.assertIn("Fix a bug", self.git("log", "-1", "--format=%B"))
        self.assertEqual(self.git("--git-dir", str(self.remote), "tag"), "nsh-v1.2.3")
        self.assert_release("1.2.4", 8)
        self.assert_success(self.release(fail_fixture="generate"))
        self.assertEqual(self.git("rev-parse", "HEAD"), sha)
        self.assertNotEqual(self.release("--version", "1.2.5").returncode, 0)

    def test_explicit_version_notes_and_new_release_after_code_fix(self):
        result = self.release("--version", "2.0.0", "--notes", "Major changes")
        self.assert_success(result)
        self.assert_release("2.0.0", 8)
        self.assertIn("Major changes", self.git("log", "-1", "--format=%B"))
        self.write("fix.txt", "Fix failed release")
        self.commit("Retry with a code fix")
        self.assert_success(self.release())
        self.assert_release("2.0.1", 9)
        self.assertEqual(self.remote_head(), self.git("rev-parse", "HEAD"))

    def test_metadata_update_preserves_unrelated_layout(self):
        original = '{\n  "version": "1.2.3",\n  "build": 7,\n  "features": ["plot"]\n}\n'
        self.write(f"{APP}/nsh.json", original)
        self.commit("Change config layout")
        self.assert_success(self.release())
        self.assertEqual(self.metadata_text(), original.replace('"1.2.3"', '"1.2.4"').replace('"build": 7', '"build": 8'))

    def test_fixture_failure_restores_version_and_worktree(self):
        for failure in ("generate", "check"):
            with self.subTest(failure=failure):
                self.assertNotEqual(self.release(fail_fixture=failure).returncode, 0)
                self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
                self.assertEqual(self.remote_head(), self.base)
                self.assertEqual(json.loads(self.metadata_text())["version"], "1.2.3")
                self.assert_clean()

    def test_commit_failure_restores_version_and_index(self):
        hook = self.repo / ".git/hooks/pre-commit"
        hook.write_text("#!/bin/bash\nexit 1\n")
        hook.chmod(0o755)
        self.assertNotEqual(self.release().returncode, 0)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
        self.assertEqual(self.remote_head(), self.base)
        self.assert_clean()

    def test_push_failure_leaves_release_commit_for_retry(self):
        hook = self.remote / "hooks/pre-receive"
        hook.write_text("#!/bin/bash\nexit 1\n")
        hook.chmod(0o755)
        self.assertNotEqual(self.release().returncode, 0)
        sha = self.git("rev-parse", "HEAD")
        self.assertNotEqual(sha, self.base)
        self.assertEqual(self.remote_head(), self.base)
        self.assert_release("1.2.4", 8)
        hook.unlink()
        self.assert_success(self.release(fail_fixture="generate"))
        self.assertEqual(self.remote_head(), sha)
        self.assertEqual(self.git("rev-parse", "HEAD"), sha)

    def test_dirty_wrong_branch_and_divergent_main_are_rejected(self):
        self.write("untracked.txt", "keep me")
        self.assertNotEqual(self.release().returncode, 0)
        self.assertEqual((self.repo / "untracked.txt").read_text(), "keep me")
        (self.repo / "untracked.txt").unlink()
        self.git("switch", "-c", "branch")
        self.assertNotEqual(self.release().returncode, 0)
        self.commit("Remote change")
        self.git("push", "origin", "HEAD:main")
        self.git("switch", "main")
        self.commit("Local change")
        original = self.git("rev-parse", "HEAD")
        self.assertNotEqual(self.release().returncode, 0)
        self.assertEqual(self.git("rev-parse", "HEAD"), original)
        self.assert_clean()

    def test_pending_tag_conflict_does_not_push_or_bump(self):
        self.write_metadata("1.2.4", 8)
        self.commit("Prepare\n\nNaviWealth-Release: nsh-v1.2.4")
        self.git("tag", "nsh-v1.2.4", self.base)
        self.assertNotEqual(self.release().returncode, 0)
        self.assertEqual(self.remote_head(), self.base)
        self.assert_clean()

    def test_pending_release_requires_a_newer_build_than_existing_tag(self):
        self.write_metadata("1.2.4", 7)
        self.commit("Prepare\n\nNaviWealth-Release: nsh-v1.2.4")
        self.assertNotEqual(self.release().returncode, 0)
        self.assertEqual(self.remote_head(), self.base)
        self.assert_clean()

    def test_matching_tag_reports_same_release(self):
        self.assert_success(self.release())
        sha = self.git("rev-parse", "HEAD")
        self.git("tag", "nsh-v1.2.4")
        result = self.release(fail_fixture="generate")
        self.assert_success(result)
        self.assertIn("gh release view nsh-v1.2.4", result.stdout)
        self.assertEqual(self.git("rev-parse", "HEAD"), sha)


if __name__ == "__main__":
    unittest.main()
