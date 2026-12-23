"""Run a quick local check or reproduce the exact phases used by Actions."""
import argparse
import os
from pathlib import Path
import shlex
import signal
import shutil
import subprocess
import sys

from plan import APP, CRATES, INTERACTION, changes, classify

# Public fixture key for the separately compiled Store installation tests.
STORE_KEY = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw="
NATIVE_FLOWS = ("tests/ui/extension-defaults-native.test.ts", "tests/ui/extension-store-native.test.ts")


class Checks:
    def __init__(self, dry_run):
        self.dry_run = dry_run
        self.prefix = ["rtk"] if shutil.which("rtk") else []

    def run(self, *args, cwd="."):
        print(f"\n+ (cd {cwd} && {shlex.join(args)})", flush=True)
        if not self.dry_run:
            subprocess.run([*self.prefix, *args], cwd=cwd, check=True)

    def app(self, *args):
        self.run(*args, cwd=APP)

    def test(self, *args):
        self.app("cargo", "test", "--locked", *args)

    def rust(self, workspace, test_filter=None):
        self.run("cargo", "fmt", "--all", "--", "--check", cwd=workspace)
        self.run("cargo", "clippy", "--all-targets", "--locked", "--", "-D", "warnings", cwd=workspace)
        self.run("cargo", "test", "--locked", *([test_filter] if test_filter else []), cwd=workspace)

    def ui(self, path):
        if path == "tests/ui/assistant-card-native.test.ts":
            self.app("env", "NW_PREVIEW=finance,account", "NW_PREVIEW_ROUTE=assistant-missing",
                     "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/date-picker-native.test.ts":
            self.app("env", "NW_PREVIEW=meals,weights,finance", "NW_PREVIEW_ROUTE=records-jump",
                     "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/asset-history-native.test.ts":
            self.app("env", "NW_PREVIEW=finance,assets,holdings,history,snapshots", "NW_PREVIEW_ROUTE=asset-history",
                     "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/design-system-native.test.ts":
            self.app("env", "NW_PREVIEW=account,meals,finance,assets,holdings,goal,weights,event-review",
                     "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/events-native.test.ts":
            self.app("env", "NW_PREVIEW=events", "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/extension-import-native.test.ts":
            self.app("env", "NW_PREVIEW=ccb-statement", "NW_PREVIEW_ROUTE=statement-import",
                     "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/subscription-hook-native.test.ts":
            self.app("env", "NW_PREVIEW=subscription-hook", "NW_PREVIEW_ROUTE=statement-import",
                     "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/garmin-health-native.test.ts":
            self.app("env", "NW_PREVIEW=garmin-health", "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/finance-native.test.ts":
            self.app("env", "NW_PREVIEW=finance,assets,holdings,meals",
                     "nsh", "test", "--target", "linux", path)
        elif path == "tests/ui/scale-mixed.test.ts":
            self.app("env", "NW_PREVIEW=afu-wl-scale", "nsh", "test", path)
        elif path.endswith("-mixed.test.ts") or path in NATIVE_FLOWS:
            self.app("nsh", "test", path)
        else:
            self.app("nsh", "test", "--target", "linux", path)

    def mixed(self):
        # A mixed file needs its own runner and, for the scale, its own preview.
        for path in sorted(Path(APP, "tests/ui").glob("*-mixed.test.ts")):
            self.ui(path.relative_to(APP).as_posix())

    def changed_ui(self, base):
        # NSH --changed accepts directories only. Mixed files have different
        # preview environments, so select with the repository's Git change map.
        paths = changes(base, local=True)
        tests = {p for p in paths if p.startswith(f"{APP}/tests/ui/") and p.endswith(".test.ts")}
        if "mixed" in classify(paths - tests).outputs()["client"]:
            self.mixed()
            return
        for path in sorted(classify(tests).ui):
            if path.endswith("-mixed.test.ts"):
                self.ui(path)

    def phase(self, name):
        match name:
            case "static":
                self.phase("app-format")
                self.phase("rust-static")
            case "rust-static":
                self.phase("rust-fmt")
                self.phase("clippy")
            case "app-format":
                self.app("npm", "run", "format:check")
            case "rust-fmt":
                self.app("cargo", "fmt", "--all", "--", "--check")
            case "clippy":
                self.app("cargo", "clippy", "--all-targets", "--locked", "--", "-D", "warnings")
            case "rust-core":
                self.test("--no-fail-fast", "--lib", "--test", "backup_file", "--test",
                          "extension_export", "--test", "extension_store")
                self.test("--doc")
            case "rust-assistant":
                self.test("--test", "headless", "--", *(f"{group}::" for group in INTERACTION))
            case "rust-business":
                # Complement, not a list of known groups: new modules are included automatically.
                skip = [arg for group in INTERACTION for arg in ("--skip", f"{group}::")]
                self.test("--test", "headless", "--", *skip)
            case "rust-headless":
                # Local aggregate. Actions runs the three parts independently.
                self.test("--test", "headless")
                self.phase("agent-replay")
            case "agent-replay":
                self.run("python3", "tool/assistant-eval.py", "replay")
            case "rust-extensions":
                self.test("--test", "extension_flows")
            case "converter":
                for script in ("test", "build", "roundtrip"):
                    self.run("npm", "run", script, cwd="tool/backup-converter")
            case "extensions":
                self.run("npm", "run", "check", cwd="extensions")
                self.phase("fixture")
            case "fixture":
                self.run("node", "tool/build-native-test-app.mjs", "--check")
            case "mixed":
                self.app("nsh", "check")
                self.mixed()
                for path in NATIVE_FLOWS:
                    self.ui(path)
            case "store":
                self.app("env", f"NW_EXTENSION_STORE_PUBLIC_KEY={STORE_KEY}",
                         "cargo", "test", "--locked", "--test", "extension_store", "--", "--ignored")
            case "docs":
                self.phase("links")
                self.phase("tooling")
            case "links":
                self.run("node", "--test", "tool/tests/check-docs.test.mjs")
                self.run("node", "tool/check-docs.mjs")
            case "tooling" | "signing":
                if name == "tooling":
                    self.run("node", "--test", "tool/tests/check-script.test.mjs")
                pattern = "test_*.py" if name == "tooling" else "test_nsh_signing.py"
                self.run("python3", "-B", "-m", "unittest", "discover", "-s", "tool/tests", "-p", pattern)
            case "android-host":
                self.run("./tool/build-nsh-android-host.sh", "runtime")
                self.run(f"./{APP}/android/gradlew", "-p", f"{APP}/android", "testReleaseUnitTest", "lintRelease")
            case "catalog":
                self.run("python3", "-m", "pytest", "tool/asset_catalog/tests")
                self.run("./tool/build-asset-catalog.sh")
                self.run("python3", "-m", "tool.asset_catalog.validate_release")
            case _:
                raise SystemExit(f"Unknown CI phase: {name}")

    def full(self):
        self.run("bash", "tool/clean-nsh-build-cache.sh")
        self.phase("docs")
        for crate in CRATES:
            self.rust(f"crates/{crate}")
        for name in ("static", "rust-core", "rust-headless", "rust-extensions",
                     "converter", "extensions", "mixed", "store", "android-host", "catalog"):
            self.phase(name)

    def changed(self, base):
        scope = classify(changes(base, local=True))
        quick = scope.quick
        self.phase("docs" if "tooling" in quick else "links")
        if scope.catalog:
            self.phase("catalog")
        if "extensions" in quick:
            self.run("npm", "run", "check", cwd="extensions")
        for crate in sorted(scope.domain):
            self.rust(f"crates/{crate}")
        if "typescript" in quick:
            self.phase("app-format")
            self.app("nsh", "check")
        if "fixture" in quick:
            self.phase("fixture")
        if quick & {"lib", "static"}:
            self.phase("rust-static")
        if "lib" in quick:
            self.test("--lib")
        if "converter" in quick:
            self.phase("converter")
        for binary, modules in sorted(scope.flows.items()):
            # One Cargo invocation per binary, even when several groups changed.
            filters = [] if "" in modules else sorted(modules)
            if len(filters) > 1:
                filters.insert(0, "--")
            self.test("--test", binary, *filters)
        for path in sorted(scope.ui):
            self.ui(path)
        if "agent-replay" in quick:
            self.phase("agent-replay")
        if scope.android_host:
            self.phase("android-host")


def main():
    parser = argparse.ArgumentParser(prog="./tool/check.sh", description=__doc__)
    parser.add_argument("--plan", action="store_true", help="only print commands")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--base", help="compare local changes against REF instead of origin/main")
    mode.add_argument("--changed-ui", nargs="?", const="", metavar="BASE",
                      help="run affected mixed UI tests from the Git change map")
    mode.add_argument("--full", action="store_true", help="all local checks except packaging")
    mode.add_argument("--rust", nargs="+", metavar="WORKSPACE", help="workspace and optional test filter")
    mode.add_argument("--ci", metavar="PHASE", help=(
        "static, app-format, rust-static, rust-fmt, clippy, rust-core, rust-headless, "
        "rust-assistant, rust-business, agent-replay, rust-extensions, extensions, "
        "mixed, store, converter, android-host, docs, catalog or signing"
    ))
    args = parser.parse_args()
    checks = Checks(args.plan)
    if args.full:
        checks.full()
    elif args.changed_ui is not None:
        checks.changed_ui(args.changed_ui)
    elif args.rust:
        name = args.rust[0].removeprefix("crates/")
        if len(args.rust) > 2 or name not in (*CRATES, APP, "nsh-client", "naviwealth-app"):
            parser.error("expected a known Rust workspace and optional filter")
        checks.rust(f"crates/{name}" if name in CRATES else APP, *args.rust[1:])
    elif args.ci:
        if not args.plan and (summary := os.getenv("GITHUB_STEP_SUMMARY")):
            with open(summary, "a") as file:
                print(f"Reproduce locally: `./tool/check.sh --ci {args.ci}`", file=file)
        checks.phase(args.ci)
    else:
        checks.changed(args.base)
    if not args.plan:
        print("\nVerification passed.")


if __name__ == "__main__":
    signal.signal(signal.SIGPIPE, signal.SIG_DFL)
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
