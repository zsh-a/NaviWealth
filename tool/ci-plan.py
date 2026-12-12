#!/usr/bin/env python3
"""Route trusted commits to the repository's CI jobs; missing diff means full CI."""
import argparse
import subprocess


DOMAIN_PREFIXES = ("crates/", "third_party/ppocr-v6-tiny/")
DOMAIN_FILES = {"rust-toolchain.toml", ".cargo/config.toml", ".github/workflows/crates.yml"}
CLIENT_PREFIXES = (
    "apps/nsh-client/", "crates/", "extensions/", "third_party/market-data-rs/",
    "third_party/potion-zh-en/", "third_party/nsh-engine/", "third_party/ppocr-v6-tiny/", ".github/actions/nsh-build-setup/",
)
CLIENT_FILES = {
    "rust-toolchain.toml", ".cargo/config.toml", ".github/workflows/nsh-client.yml",
    ".github/workflows/nsh-checks.yml", ".github/workflows/extension-store.yml",
    "tool/check.sh", "tool/assistant-eval.py", "tool/release.sh", "tool/release.py", "tool/publish-nsh-release.sh",
    "tool/ci-plan.py", "tool/build-extensions.mjs", "tool/build-extension-store.mjs",
    "tool/build-native-extension.mjs", "tool/build-extension-test-fixtures.mjs",
    "tool/build-native-test-app.mjs", "tool/extension-dev.mjs",
    "tool/tests/build-extensions.test.mjs", "tool/tests/build-extension-store.test.mjs",
    "tool/tests/query-queue.test.mjs", "tool/tests/extension-dev.test.mjs",
}
ANDROID_FILES = {"tool/build-nsh-android-host.sh", "apps/nsh-client/nsh.json", "apps/nsh-client/icon.png"}


def classify(paths):
    def matches(prefixes, files, candidates=paths):
        return any(path.startswith(prefixes) or path in files for path in candidates)

    return {
        "client": matches(CLIENT_PREFIXES, CLIENT_FILES, (
            path for path in paths if not path.startswith("apps/nsh-client/android/")
        )),
        "domain": matches(DOMAIN_PREFIXES, DOMAIN_FILES),
        "android_host": matches(("apps/nsh-client/android/",), ANDROID_FILES),
    }


def changes(base):
    if not base or base == "0" * 40:
        return None
    result = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", "-z", base, "HEAD", "--"],
        capture_output=True, check=False,
    )
    if result.returncode:
        return None
    return [path.decode(errors="surrogateescape") for path in result.stdout.split(b"\0") if path]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", default="")
    parser.add_argument("--full", action="store_true")
    args = parser.parse_args()
    paths = None if args.full else changes(args.base)
    jobs = classify(paths) if paths is not None else dict.fromkeys(("client", "domain", "android_host"), True)
    for job, required in jobs.items():
        print(f"{job}={'true' if required else 'false'}")


if __name__ == "__main__":
    main()
