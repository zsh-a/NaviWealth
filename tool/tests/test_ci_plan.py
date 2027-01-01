"""Incremental checks select whole owners; incomplete diffs fail closed."""
import importlib.util
import json
import re
import tomllib
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "ci/plan.py"
SPEC = importlib.util.spec_from_file_location("ci_plan", SCRIPT)
PLAN = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PLAN)


class PlanTests(unittest.TestCase):
    def test_workspace_prose_does_not_compile(self):
        paths = ["docs/development/testing.md", "README.md", "extensions/README.md",
                 "apps/nsh-client/README.md", "apps/nsh-client/android/README.md",
                 "crates/navi-finance/README.md"]
        self.assertEqual(PLAN.classify(paths).outputs(), {
            "client": [], "domain": [], "android_host": False,
        })

    def test_domain_transitive_dependents_and_integration(self):
        finance = PLAN.classify(["crates/navi-finance/src/ledger.rs"])
        self.assertEqual(finance.domain, {"navi-finance"})
        self.assertEqual(finance.client, set(PLAN.CLIENT))
        self.assertEqual(PLAN.classify(["crates/navi-storage/src/lib.rs"]).domain,
                         {"navi-storage", "navi-finance", "navi-health"})
        self.assertEqual(PLAN.classify(["third_party/ppocr-v6-tiny/model.bin"]).domain, {"navi-ocr"})
        for path in ("third_party/potion-zh-en/model.safetensors", "third_party/model2vec-rs/src/lib.rs"):
            plan = PLAN.classify([path])
            self.assertEqual(plan.domain, set())
            self.assertEqual(plan.client, set(PLAN.CLIENT))
            self.assertIn("lib", plan.quick)
        self.assertEqual(PLAN.classify(["crates/navi-health/tests/body.rs"]).client, set())
        self.assertIn("rust-business", PLAN.classify(["crates/navi-ocr/tests/fixtures/receipt.png"]).client)
        self.assertIn("core", PLAN.classify(["tool/asset_catalog/tests/fixtures/catalog-sample.ndjson"]).client)

    def test_client_test_ownership(self):
        cases = {
            "assistant/responses.rs": {"rust-static", "rust-assistant"},
            "shell/backup.rs": {"rust-static", "rust-assistant"},
            "ledger/test.rs": {"rust-static", "rust-business"},
            "recording/incoming.rs": {"rust-static", "rust-business"},
            "packages/extensions.rs": {"rust-static", "rust-extensions"},
            "ui/scale-mixed.test.ts": {"mixed"},
            "common/provider.rs": set(PLAN.CLIENT),
            "fixtures/agent_recall.rs": {"core", "rust-assistant", "agent-replay"},
            "assistant/assistant_benchmark.rs": {"rust-static", "rust-assistant", "agent-replay"},
        }
        for path, expected in cases.items():
            with self.subTest(path=path):
                self.assertEqual(set(PLAN.classify(["apps/nsh-client/tests/" + path]).outputs()["client"]), expected)
        union = PLAN.classify(["apps/nsh-client/tests/shell/mod.rs", "apps/nsh-client/tests/ledger/mod.rs"])
        self.assertEqual(set(union.outputs()["client"]), {"rust-static", "rust-assistant", "rust-business"})

    def test_workflow_inputs_and_tools(self):
        self.assertEqual(PLAN.classify(["tool/assistant-eval.py"]).client, {"agent-replay"})
        for path in ("crates/navi-extensions/src/slot.rs", "extensions/sdk/contracts/scope.d.ts"):
            self.assertIn("tooling", PLAN.classify([path]).quick)
        self.assertEqual(PLAN.classify(["tool/tests/extension-i18n.test.mjs"]).client, {"mixed"})
        self.assertEqual(PLAN.classify(["tool/build-native-test-app.mjs"]).client, set(PLAN.CLIENT))
        self.assertTrue(PLAN.classify(["apps/nsh-client/nsh.json"]).android_host)
        self.assertEqual(PLAN.classify(["rust-toolchain.toml"]).domain, set(PLAN.CRATES))
        for path in ("tool/ci/check.py", "tool/check.sh", ".github/actions/setup-rust/action.yml",
                     ".github/workflows/nsh-client.yml"):
            self.assertEqual(PLAN.classify([path]).outputs(), PLAN.classify(None).outputs())

    def test_full_store_and_rust_inputs_match_the_repository(self):
        root = SCRIPT.parents[2]
        workflow = (root / ".github/workflows/nsh-checks.yml").read_text()
        phases = re.search(r"default: '(\[.*\])'", workflow).group(1)
        self.assertEqual(json.loads(phases), list(PLAN.CLIENT))
        toolchains = [tomllib.loads((root / path / "rust-toolchain.toml").read_text())["toolchain"]
                      for path in (".", PLAN.APP)]
        self.assertEqual(toolchains[0]["channel"], toolchains[1]["channel"])
        self.assertEqual({p.parent.name for p in root.glob("crates/*/Cargo.toml")}, set(PLAN.CRATES))
        manifest = json.loads((root / "extensions/package.json").read_text())
        for path in re.findall(r"\.\./(tool/tests/[^ ]+\.mjs)", manifest["scripts"]["test:tooling"]):
            self.assertIn("mixed", PLAN.classify([path]).client, path)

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
                "client": "[]", "domain": "[]", "android_host": "true",
            })
            for args in [("--full",), ("--base", "0" * 40), ("--base", "missing")]:
                actual = {k: json.loads(v) for k, v in route(*args).items()}
                self.assertEqual(actual, PLAN.classify(None).outputs())
                self.assertTrue(actual["android_host"])
                self.assertEqual(actual["client"], list(PLAN.CLIENT))
                self.assertEqual(actual["domain"], list(PLAN.CRATES))


if __name__ == "__main__":
    unittest.main()
