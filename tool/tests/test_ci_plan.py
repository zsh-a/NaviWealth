"""The pipeline routes whole suites and never drops checks on a missing base."""
import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "ci-plan.py"
SPEC = importlib.util.spec_from_file_location("ci_plan", SCRIPT)
PLAN = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PLAN)


class PlanTests(unittest.TestCase):
    def test_documentation_only(self):
        self.assertEqual(PLAN.classify(["docs/operations/branch-protection.md", "README.md"]), {
            "client": False, "domain": False, "android_host": False,
        })

    def test_domain_change_checks_client_integration(self):
        self.assertEqual(PLAN.classify(["crates/navi-finance/src/ledger.rs"]), {
            "client": True, "domain": True, "android_host": False,
        })
        self.assertTrue(PLAN.classify(["third_party/ppocr-v6-tiny/model.bin"])["domain"])

    def test_memory_model_only_requires_client(self):
        self.assertEqual(PLAN.classify(["third_party/potion-zh-en/model.safetensors"]), {
            "client": True, "domain": False, "android_host": False,
        })

    def test_android_and_shared_tooling(self):
        self.assertEqual(PLAN.classify(["apps/nsh-client/android/app/Host.kt"]), {
            "client": False, "domain": False, "android_host": True,
        })
        self.assertTrue(PLAN.classify(["tool/build-native-test-app.mjs"])["client"])
        self.assertTrue(PLAN.classify(["rust-toolchain.toml"])["domain"])
        self.assertTrue(PLAN.classify([".github/workflows/nsh-client.yml"])["client"])

    def test_replay_driver_checks_client(self):
        self.assertTrue(PLAN.classify(["tool/assistant-eval.py"])["client"])

    def test_full_and_missing_base(self):
        with tempfile.TemporaryDirectory() as directory:
            def git(*args):
                return subprocess.check_output(["git", *args], cwd=directory, text=True).strip()

            def route(*args):
                return dict(line.split("=") for line in subprocess.check_output(
                    [sys.executable, str(SCRIPT), *args], cwd=directory, text=True,
                ).splitlines())

            git("init", "-q")
            git("config", "user.name", "CI fixture")
            git("config", "user.email", "fixture@example.test")
            git("config", "commit.gpgsign", "false")
            git("commit", "--allow-empty", "-qm", "base")
            base = git("rev-parse", "HEAD")
            path = Path(directory) / "apps/nsh-client/android/Host.kt"
            path.parent.mkdir(parents=True)
            path.write_text("// fixture\n")
            git("add", ".")
            git("commit", "-qm", "host")
            self.assertEqual(route("--base", base), {
                "client": "false", "domain": "false", "android_host": "true",
            })
            for args in [("--full",), ("--base", "0" * 40), ("--base", "missing")]:
                self.assertEqual(route(*args), dict.fromkeys(("client", "domain", "android_host"), "true"))


if __name__ == "__main__":
    unittest.main()
