"""Exercise the publication gate and retry with real local Git and CLI fixtures."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


TOOL = Path(__file__).resolve().parents[1]


class PublicationTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "Fixture")
        self.git("config", "user.email", "fixture@example.test")
        self.git("config", "commit.gpgsign", "false")
        self.git("config", "tag.gpgsign", "false")
        self.remote = self.root / "remote.git"
        subprocess.run(["git", "init", "--bare", "-q", str(self.remote)], check=True)
        self.git("remote", "add", "origin", str(self.remote))
        (self.repo / "tool").mkdir()
        for name in ("release.py", "publish-nsh-release.sh"):
            shutil.copyfile(TOOL / name, self.repo / "tool" / name)
        catalog = self.repo / "extensions/store-offline.json"
        catalog.parent.mkdir()
        catalog.write_text('{"entries":[{"min_app_version":"0.31.49"}]}')
        self.app = self.repo / "apps/nsh-client"
        self.app.mkdir(parents=True)
        self.metadata("0.31.49", 102)
        self.git("add", ".")
        self.git("commit", "-qm", "latest release")
        self.git("tag", "-a", "nsh-v0.31.49", "-m", "previous")
        self.metadata("0.31.50", 103)
        self.git("add", ".")
        self.git("commit", "-qm", "NaviWealth 0.31.50", "-m", "User-facing notes\n\nNaviWealth-Release: nsh-v0.31.50")
        self.sha = self.git("rev-parse", "HEAD")
        self.git("push", "-q", "origin", "main", "nsh-v0.31.49")
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.state = self.root / "state.json"
        self.state.write_text(json.dumps({"latest": "nsh-v0.31.49", "release": None, "calls": []}))
        self.command("gh", '''import json, os, sys
from pathlib import Path
p = Path(os.environ["STATE"])
s = json.loads(p.read_text()); a = sys.argv[1:]
assert a[0] == "release", a
if "--notes-file" in a:
    notes = Path(a[a.index("--notes-file") + 1]).read_text()
    assert "User-facing notes" in notes and "[Release build]" in notes
s["calls"].append(a)
p.write_text(json.dumps(s))
if a[1] == "view":
    if a[2] == "--json":
        print(s["latest"])
    elif s["release"]:
        print(json.dumps(s["release"]))
    else:
        sys.exit(1)
elif a[1] == "create":
    s["release"] = {"isDraft": bool(os.environ.get("FAIL_CREATE")), "assets": [{"name": name, "size": 10} for name in ("NaviWealth.apk", "latest.json", "SHA256SUMS")], "url": "fixture"}
    if not s["release"]["isDraft"]: s["latest"] = a[2]
    p.write_text(json.dumps(s))
    if s["release"]["isDraft"]: sys.exit(1)
elif a[1] == "upload":
    assert s["release"]["isDraft"]
elif a[1] == "edit":
    assert s["release"]["isDraft"]
    s["release"]["isDraft"] = False; s["latest"] = a[2]; p.write_text(json.dumps(s))
else: raise AssertionError(a)
''')
        self.command("nsh", '''import json, sys
from pathlib import Path
assert sys.argv[1] == "update-manifest"
notes = Path(sys.argv[sys.argv.index("--notes") + 1]).read_text()
assert "User-facing notes" in notes and "NaviWealth-Release:" not in notes and "[Release build]" not in notes
apk = Path(sys.argv[-1])
assert apk.name == "NaviWealth-0.31.50-android-aarch64.apk"
assert apk.read_bytes() == b"signed artifact fixture"
out = Path(sys.argv[sys.argv.index("--out") + 1])
asset = {"size": apk.stat().st_size, "sha256": "a" * 64, "url": apk.name}
(out / "latest.json").write_text(json.dumps({"platforms": {"android-aarch64": asset}}))
''')
        self.artifact = self.repo / "artifact"
        self.artifact.mkdir()
        (self.artifact / "NaviWealth.apk").write_bytes(b"signed artifact fixture")
        self.env = {**os.environ, "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}",
                    "STATE": str(self.state), "GITHUB_SHA": self.sha, "GITHUB_EVENT_NAME": "push",
                    "GITHUB_REF": "refs/heads/main", "GITHUB_REPOSITORY": "test/fixture",
                    "GITHUB_RUN_ID": "123", "RELEASE_TAG": "nsh-v0.31.50",
                    "GITHUB_STEP_SUMMARY": str(self.root / "summary.md")}

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.repo, text=True, stderr=subprocess.PIPE).strip()

    def metadata(self, version, build):
        (self.app / "nsh.json").write_text(json.dumps({"version": version, "build": build}))
        (self.app / "Cargo.toml").write_text(f'[package]\nname = "naviwealth-app"\nversion = "{version}"\n')
        (self.app / "Cargo.lock").write_text(f'[[package]]\nname = "naviwealth-app"\nversion = "{version}"\n')

    def command(self, name, script):
        file = self.bin / name
        file.write_text("#!/usr/bin/env python3\n" + script)
        file.chmod(0o755)

    def publish(self, **env):
        return subprocess.run(["bash", "tool/publish-nsh-release.sh", "artifact"], cwd=self.repo,
                              env={**self.env, **env}, text=True, capture_output=True)

    def calls(self):
        return json.loads(self.state.read_text())["calls"]

    def test_promote_and_retry_are_immutable(self):
        result = self.publish()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.git("cat-file", "-t", "nsh-v0.31.50"), "tag")
        self.assertEqual(self.git("rev-parse", "nsh-v0.31.50^{commit}"), self.sha)
        self.assertTrue((self.artifact / "SHA256SUMS").exists())
        manifest = json.loads((self.artifact / "latest.json").read_text())
        self.assertEqual(manifest["platforms"]["android-aarch64"], {
            "size": len(b"signed artifact fixture"), "sha256": "a" * 64,
            "url": "https://github.com/test/fixture/releases/download/nsh-v0.31.50/NaviWealth.apk",
        })
        self.assertIn("nsh-v0.31.50", self.git("ls-remote", "--tags", "origin"))
        result = self.publish()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(sum(call[1] == "create" for call in self.calls()), 1)
        self.assertFalse(any(call[1] == "upload" for call in self.calls()))

    def test_draft_recovery_reuses_tag(self):
        self.assertNotEqual(self.publish(FAIL_CREATE="1").returncode, 0)
        tag_object = self.git("rev-parse", "nsh-v0.31.50")
        result = self.publish()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.git("rev-parse", "nsh-v0.31.50"), tag_object)
        self.assertEqual([call[1] for call in self.calls() if call[1] in ("create", "upload", "edit")], ["create", "upload", "edit"])

    def test_existing_tag_at_another_commit_blocks(self):
        self.git("tag", "nsh-v0.31.50", "HEAD^")
        result = self.publish()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("different commit", result.stderr)
        self.assertFalse(any(call[1] == "create" for call in self.calls()))

    def test_stale_build_blocks_before_tagging(self):
        self.metadata("0.31.50", 102)
        self.git("add", ".")
        self.git("commit", "--amend", "--no-edit", "-q")
        result = self.publish(GITHUB_SHA=self.git("rev-parse", "HEAD"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("newer version and build", result.stderr)
        self.assertNotIn("nsh-v0.31.50", self.git("tag", "-l"))


if __name__ == "__main__":
    unittest.main()
