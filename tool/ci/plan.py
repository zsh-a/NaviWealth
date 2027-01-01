"""One change map for GitHub Actions and the local quick check."""
import argparse
from dataclasses import dataclass, field
import json
from pathlib import Path
import subprocess


APP = "apps/nsh-client"
CRATES = ("navi-storage", "navi-finance", "navi-health", "navi-assistant", "navi-extensions", "navi-ocr")
INTERACTION = ("assistant", "shell")
CLIENT = ("core", "rust-assistant", "rust-business", "rust-extensions", "agent-replay", "mixed")
EXTENSION_TOOLS = {
    "tool/build-extensions.mjs", "tool/build-extension-store.mjs",
    "tool/build-native-extension.mjs", "tool/build-extension-test-fixtures.mjs",
    "tool/extension-dev.mjs",
}
NATIVE_EXPORTS = {
    "src/lib.rs", "src/shell/notices.rs", "src/ui/design.rs", "src/platform/updates.rs",
    "src/features/extensions/ui/extension_surfaces/mod.rs", "src/extension_host/bridge/hardware.rs",
    "src/extension_host/bridge/measurements.rs", "src/extension_host/bridge/native_pages.rs",
    "src/extension_host/runtime/foreground.rs",
}


@dataclass
class Plan:
    client: set[str] = field(default_factory=set)
    domain: set[str] = field(default_factory=set)
    android_host: bool = False
    catalog: bool = False
    pipeline: bool = False
    # Fast local checks use the same classification, but can target a single module.
    quick: set[str] = field(default_factory=set)
    flows: dict[str, set[str]] = field(default_factory=dict)
    ui: set[str] = field(default_factory=set)

    def outputs(self):
        # Validate edits to CI itself on runners, without making a local
        # tooling edit rebuild the entire product.
        if self.pipeline:
            return classify(None).outputs()
        phases = [p for p in CLIENT if p in self.client]
        if "static" in self.quick and "core" not in self.client:
            phases.insert(0, "rust-static")
        return {
            "client": phases,
            "domain": [c for c in CRATES if c in self.domain],
            "android_host": self.android_host,
        }

    def app(self, *checks):
        self.client.update(CLIENT)
        self.quick.update(("lib", *checks))

    def rust_test(self, path):
        self.quick.add("static")
        group, _, filename = path.partition("/")
        if group in INTERACTION:
            self.client.add("rust-assistant")
        elif group in ("packages", "extension_flows.rs"):
            self.client.add("rust-extensions")
        elif group == "headless.rs":
            self.client.update(("rust-assistant", "rust-business"))
        elif group in ("health", "ledger", "recording"):
            self.client.add("rust-business")
        elif group in ("backup_file.rs", "extension_export.rs", "extension_store.rs"):
            self.client.add("core")
        else:
            self.app()
            return
        if path in ("assistant/assistant_benchmark.rs", "assistant/mod.rs", "headless.rs"):
            self.client.add("agent-replay")
            self.quick.add("agent-replay")
        if path == "assistant/assistant_benchmark.rs":
            return  # Only the replay driver exercises these ignored tests.
        if not filename:
            self.flows.setdefault(Path(path).stem, set()).add("")
            return
        binary = "extension_flows" if group == "packages" else "headless"
        module = f"{group}::"
        if filename != "mod.rs" and Path(APP, "tests", path).is_file():
            module += f"{Path(filename).stem}::"
        self.flows.setdefault(binary, set()).add(module)

    def client_path(self, path):
        if path.startswith("android/"):
            self.android_host = True
            return
        if path in ("nsh.json", "icon.png"):
            self.android_host = True
        if path.startswith("tests/fixtures/agent_"):
            self.client.update(("core", "rust-assistant", "agent-replay"))
            self.quick.update(("agent-replay", "lib"))
        elif path.startswith("tests/") and path.endswith(".rs"):
            self.rust_test(path.removeprefix("tests/"))
        elif path.startswith("tests/ui/"):
            self.client.add("mixed")
            self.quick.add("typescript")
            if path.endswith(("-mixed.test.ts", "-native.test.ts")) and Path(APP, path).is_file():
                self.ui.add(path)
        elif path in ("package.json", "package-lock.json", "tsconfig.json"):
            self.client.add("mixed")
            self.quick.add("typescript")
        elif (path in NATIVE_EXPORTS or path.startswith(("tsx/", "tests/fixtures/"))
              or path in ("App.tsx", "theme.json", "nsh.json", "Cargo.toml", "Cargo.lock")):
            self.app("typescript", "fixture")
        else:
            self.app()

    def include(self, path):
        if path.endswith(".md"):
            return
        if path.startswith("tool/asset_catalog/") or path in (
            "tool/build-asset-catalog.sh", ".github/workflows/securities-catalog.yml",
        ):
            self.catalog = True
            if path.startswith("tool/asset_catalog/tests/fixtures/"):
                self.app()
        elif path.startswith(("tool/ci/", ".github/actions/", ".github/workflows/")) or path == "tool/check.sh":
            self.pipeline = True
            self.quick.add("tooling")
        elif path.startswith(".cargo/") or path == "rust-toolchain.toml":
            self.domain.update(CRATES)
            self.app()
        elif path.startswith("crates/"):
            _, name, *parts = path.split("/")
            if name in CRATES:
                self.domain.add(name)
            else:
                self.domain.update(CRATES)
            if parts and parts[0] == "tests" and path.endswith(".rs"):
                return
            if name == "navi-extensions":
                self.quick.add("tooling")  # Compares the wire types with the SDK.
            if name == "navi-storage":
                self.domain.update(("navi-finance", "navi-health"))
            self.app()
            if path.startswith("crates/navi-extensions/examples/"):
                self.quick.add("extensions")
        elif path.startswith("third_party/ppocr-v6-tiny/"):
            self.domain.add("navi-ocr")
            self.app()
        elif path.startswith(("third_party/potion-zh-en/", "third_party/model2vec-rs/")):
            self.app()
        elif path.startswith(("third_party/nsh-engine/", "third_party/market-data-rs/")):
            self.app("typescript", "fixture")
        elif path.startswith(APP + "/"):
            self.client_path(path.removeprefix(APP + "/"))
        elif path == "tool/build-nsh-android-host.sh":
            self.android_host = True
        elif path.startswith("tool/backup-converter/") or path == "tool/tests/fixtures/synthetic-0.31.72.nwbk":
            self.client.add("core")
            self.quick.add("converter")
        elif path == "tool/assistant-eval.py":
            self.client.add("agent-replay")
            self.quick.add("agent-replay")
        elif path == "tool/build-native-test-app.mjs":
            self.app("typescript", "fixture")
        elif path.startswith("extensions/") or path in EXTENSION_TOOLS:
            self.domain.add("navi-extensions")
            self.app("extensions", "fixture", "typescript")
            if path.startswith("extensions/sdk/contracts/"):
                self.quick.add("tooling")
        elif path.startswith("tool/tests/") and path.endswith(".test.mjs") and not path.startswith("tool/tests/check-"):
            self.client.add("mixed")
            self.quick.add("extensions")
        elif path.startswith(("tool/tests/", "tool/sign-", "tool/release", "tool/publish-")):
            self.quick.add("tooling")


def classify(paths):
    if paths is None:
        return Plan(set(CLIENT), set(CRATES), android_host=True, catalog=True)
    plan = Plan()
    for path in paths:
        plan.include(path)
    return plan


def git(*args):
    return subprocess.check_output(["git", *args], stderr=subprocess.PIPE)


def changes(base, *, local=False):
    """Use event snapshots in CI. Locally include both sides of moves and staged reversals."""
    if not local and (not base or base == "0" * 40):
        return None
    implicit = local and not base
    if implicit:
        try:
            base = git("merge-base", "origin/main", "HEAD").decode().strip()
        except subprocess.CalledProcessError:
            base = "HEAD^" if git("rev-list", "--parents", "-n1", "HEAD").split()[1:] else "HEAD"
    diff = ("diff", "--name-only", "--no-renames", "-z")
    try:
        commit = git("rev-parse", "--verify", "--end-of-options", f"{base}^{{commit}}").decode().strip()
        data = git(*diff, commit, "HEAD", "--")
        if local:
            data += git(*diff, "--cached", "HEAD", "--") + git(*diff, "--")
            data += git("ls-files", "--others", "--exclude-standard", "-z")
    except subprocess.CalledProcessError:
        if local:
            raise SystemExit(f"Cannot compare local changes against {base}")
        return None
    if implicit and not data and git("rev-list", "--parents", "-n1", "HEAD").split()[1:]:
        data = git(*diff, "HEAD^", "HEAD", "--")
    return {p.decode(errors="surrogateescape") for p in data.split(b"\0") if p}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base")
    parser.add_argument("--full", action="store_true")
    args = parser.parse_args()
    plan = classify(None if args.full else changes(args.base))
    for name, value in plan.outputs().items():
        print(f"{name}={json.dumps(value, separators=(',', ':'))}")


if __name__ == "__main__":
    main()
