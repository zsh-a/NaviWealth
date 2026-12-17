#!/usr/bin/env python3
"""Prepare or detect the explicit release intent carried by a main commit."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
APP = Path("apps/nsh-client")
METADATA = APP / "nsh.json"
MANIFEST = APP / "Cargo.toml"
LOCK = APP / "Cargo.lock"
FIXTURE = APP / "tests/fixtures/mixed-app.json"
RELEASE_PATHS = (METADATA, MANIFEST, LOCK, FIXTURE)
TRAILER = "NaviWealth-Release"
VERSION_PATTERN = r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)"
TAG_PATTERN = "nsh-v" + VERSION_PATTERN
MAX_BUILD = 2_100_000_000


class ReleaseError(Exception):
    pass


def run(*args, capture=False, input_text=None):
    return subprocess.run(
        args,
        cwd=ROOT,
        check=True,
        text=True,
        input=input_text,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.PIPE if capture else None,
    ).stdout


def git(*args, input_text=None):
    return run("git", *args, capture=True, input_text=input_text).strip()


def git_status():
    return git("status", "--porcelain=v1", "--untracked-files=all")


def ancestor(older, newer):
    result = subprocess.run(
        ["git", "merge-base", "--is-ancestor", older, newer], cwd=ROOT
    )
    if result.returncode not in (0, 1):
        raise ReleaseError("Could not compare main history")
    return result.returncode == 0


def version_tuple(version):
    if not isinstance(version, str) or not re.fullmatch(VERSION_PATTERN, version):
        raise ReleaseError(f"Expected a strict X.Y.Z version, got {version!r}")
    return tuple(map(int, version.split(".")))


def tag_version(tag):
    if not re.fullmatch(TAG_PATTERN, tag):
        raise ReleaseError(f"Invalid {TRAILER}: {tag!r}")
    return tag.removeprefix("nsh-v")


def read_blob(path, ref=None):
    if ref is None:
        return (ROOT / path).read_text(encoding="utf-8")
    return git("show", f"{ref}:{path.as_posix()}")


def read_metadata(ref=None):
    config = json.loads(read_blob(METADATA, ref))
    manifest = tomllib.loads(read_blob(MANIFEST, ref))
    lock = tomllib.loads(read_blob(LOCK, ref))
    version = config["version"]
    version_tuple(version)
    build = config["build"]
    if type(build) is not int or not 1 <= build <= MAX_BUILD:
        raise ReleaseError(f"Invalid Android build number: {build!r}")
    package = manifest["package"]
    locked = [
        entry for entry in lock["package"] if entry["name"] == "naviwealth-app"
    ]
    if (
        package["name"] != "naviwealth-app"
        or package["version"] != version
        or len(locked) != 1
        or locked[0]["version"] != version
        or "source" in locked[0]
    ):
        raise ReleaseError("nsh.json, Cargo.toml and Cargo.lock versions must match")
    return version, build


def check_catalog(version, ref):
    catalog = json.loads(read_blob(Path("extensions/store-offline.json"), ref))
    minimum = max(
        (entry["min_app_version"] for entry in catalog["entries"]),
        key=version_tuple, default=None,
    )
    if minimum and version_tuple(version) < version_tuple(minimum):
        raise ReleaseError(
            f"The bundled catalog requires host {minimum} or later; "
            f"{version} is too old. Specify --version {minimum} or higher."
        )


def intent(ref="HEAD"):
    """Read committed trailers and validate the release metadata at that ref."""
    message = git("show", "-s", "--format=%B", ref)
    trailers = git("interpret-trailers", "--parse", input_text=message + "\n")
    values = []
    for line in trailers.splitlines():
        key, separator, value = line.partition(":")
        if separator and key.strip().lower() == TRAILER.lower():
            values.append(value.strip())
    if not values:
        return None
    if len(values) != 1:
        raise ReleaseError(f"Expected exactly one {TRAILER} trailer")
    tag = values[0]
    expected_version = tag_version(tag)
    version, _ = read_metadata(ref)
    if expected_version != version:
        raise ReleaseError(f"{TRAILER} version does not match release metadata")
    check_catalog(version, ref)
    return tag


def tagged_versions():
    tags = git("tag", "--list", "nsh-v*").splitlines()
    return {
        tag: version_tuple(tag_version(tag))
        for tag in tags
        if re.fullmatch(TAG_PATTERN, tag)
    }


def replace_package_version(body, package_header, old, new):
    # Limit editing to the matched package table; preserve unrelated formatting.
    pattern = rf"(?m)^{package_header}\n(?:(?!\n\[)[\s\S])*?(?=\n\[|\Z)"
    matching = [
        section for section in re.finditer(pattern, body)
        if re.search(r'(?m)^name = "naviwealth-app"$', section[0])
    ]
    if len(matching) != 1:
        raise ReleaseError("Could not find the naviwealth-app package table")
    section = matching[0]
    replaced, count = re.subn(
        rf'(?m)^version = "{re.escape(old)}"$', f'version = "{new}"', section[0]
    )
    if count != 1:
        raise ReleaseError("Could not update the package version")
    return body[: section.start()] + replaced + body[section.end() :]


def bump_metadata(old, version, build):
    config_path = ROOT / METADATA
    body = config_path.read_text(encoding="utf-8")
    config = json.loads(body)
    old_build = config["build"]
    config["version"] = version
    config["build"] = build
    body, versions = re.subn(
        rf'("version"\s*:\s*)"{re.escape(old)}"',
        lambda match: match[1] + json.dumps(version), body,
    )
    body, builds = re.subn(
        rf'("build"\s*:\s*){old_build}(?![0-9])',
        lambda match: match[1] + str(build), body,
    )
    if versions != 1 or builds != 1 or json.loads(body) != config:
        raise ReleaseError("Could not update only the app version and build in nsh.json")
    config_path.write_text(body, encoding="utf-8")
    for path, header in (
        (MANIFEST, r"\[package\]"),
        (LOCK, r"\[\[package\]\]"),
    ):
        target = ROOT / path
        target.write_text(
            replace_package_version(target.read_text(encoding="utf-8"), header, old, version),
            encoding="utf-8",
        )
    if read_metadata() != (version, build):
        raise ReleaseError("Version bump did not synchronize release metadata")


def check_cli():
    manifest = tomllib.loads(read_blob(MANIFEST))
    pin = manifest["dependencies"]["nsh-core"]
    if not isinstance(pin, str) or not pin.startswith("="):
        raise ReleaseError("Expected an exact nsh-core dependency version")
    expected = pin.removeprefix("=")
    actual = run("nsh", "--version", capture=True).split()
    if actual[:2] != ["nsh", expected]:
        raise ReleaseError(f"Release fixture requires nsh {expected}; found {' '.join(actual)}")


def report(tag, sha):
    print(f"{tag} — {sha}")
    print(f"gh run list --workflow nsh-client.yml --commit {sha}")
    print("If the release workflow failed: gh run rerun <run-id> --failed")
    print(f"gh release view {tag}")


def publish_commit(tag, sha, remote):
    if sha == remote:
        print("Release commit is already pushed; resume its existing CI run.")
    else:
        # Explicit refspec and --no-follow-tags: the workflow alone owns tags.
        try:
            run("git", "push", "--no-follow-tags", "origin", f"{sha}:refs/heads/main")
        except subprocess.CalledProcessError:
            print(f"Prepared {tag} at {sha}. Re-run ./tool/release.sh to retry the same commit.")
            raise
        print("Release commit pushed; CI will build, sign and publish it.")
    report(tag, sha)


def prepare(requested_version=None, notes=None):
    if git("rev-parse", "--abbrev-ref", "HEAD") != "main":
        raise ReleaseError("Run release on the main branch")
    if git_status():
        raise ReleaseError("Release requires a clean working tree and index")
    original = git("rev-parse", "HEAD")
    run("git", "fetch", "--tags", "origin", "+refs/heads/main:refs/remotes/origin/main")
    remote = git("rev-parse", "refs/remotes/origin/main")
    if not ancestor(remote, original):
        raise ReleaseError("Local main is behind or diverged from origin/main; reconcile first")
    if requested_version is not None:
        version_tuple(requested_version)

    current, build = read_metadata(original)
    tags = tagged_versions()
    latest = max(tags, key=tags.get) if tags else None
    pending = intent(original)
    if latest:
        latest_version, latest_build = read_metadata(f"refs/tags/{latest}")
        if latest_version != tag_version(latest):
            raise ReleaseError(f"Existing tag {latest} disagrees with its metadata")
    if pending:
        if requested_version and requested_version != tag_version(pending):
            raise ReleaseError(f"HEAD already requests {pending}; use that release intent")
        if pending in tags:
            if git("rev-parse", f"refs/tags/{pending}^{{commit}}") != original:
                raise ReleaseError(f"{pending} already points to a different commit")
            print("Release tag already exists; check the release or resume the same CI run.")
            report(pending, original)
            return
        if latest and (tags[latest] >= version_tuple(current) or build <= latest_build):
            raise ReleaseError(f"Release version/build conflicts with existing {latest}")
        publish_commit(pending, original, remote)
        return

    if latest:
        if (
            version_tuple(current) < tags[latest]
            or build < latest_build
            or (current == latest_version and build != latest_build)
        ):
            raise ReleaseError(f"Local release metadata conflicts with {latest}")

    major, minor, patch = version_tuple(current)
    version = requested_version or f"{major}.{minor}.{patch + 1}"
    check_catalog(version, original)
    tag = f"nsh-v{version}"
    if version_tuple(version) <= version_tuple(current) or tag in tags:
        raise ReleaseError(f"Release version must be newer than {current} and existing tags")
    if build == MAX_BUILD:
        raise ReleaseError("Android versionCode has reached its maximum")
    if notes is None:
        notes = git("log", "--no-merges", "--format=- %s", f"{latest}..{original}" if latest else original)
        if not notes:
            notes = "Prepare Android release."
    if any(re.match(rf"(?i)^\s*{TRAILER}\s*:", line) for line in notes.splitlines()):
        raise ReleaseError(f"Release notes cannot contain a {TRAILER} trailer")
    check_cli()
    run("bash", "tool/clean-nsh-build-cache.sh")

    try:
        bump_metadata(current, version, build + 1)
        run("node", "tool/build-native-test-app.mjs")
        run("node", "tool/build-native-test-app.mjs", "--check")
        if read_metadata() != (version, build + 1):
            raise ReleaseError("Fixture generation changed release metadata")
        run("git", "add", "--", *(str(path) for path in RELEASE_PATHS))
        if git("status", "--porcelain=v1", "--untracked-files=all", "--", ".", *(
            f":(exclude){path}" for path in RELEASE_PATHS
        )):
            raise ReleaseError("Unexpected changes during release preparation")
        message = f"NaviWealth {version}\n\n{notes.strip()}\n\n{TRAILER}: {tag}\n"
        run("git", "commit", "-F", "-", input_text=message)
    except BaseException:
        # Preserve an already-created release commit (e.g. a failed push must
        # be retried at the same SHA). Otherwise roll back only owned paths.
        if git("rev-parse", "HEAD") == original:
            run("git", "restore", f"--source={original}", "--staged", "--worktree", "--",
                *(str(path) for path in RELEASE_PATHS))
        raise
    sha = git("rev-parse", "HEAD")
    if intent(sha) != tag:
        raise ReleaseError("The release commit does not contain its expected intent; not pushed")
    publish_commit(tag, sha, remote)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("intent", help="print the validated release tag from HEAD, if any")
    release = commands.add_parser("prepare", help="create and push one main release commit")
    release.add_argument("--version", help="override the default next patch version (X.Y.Z)")
    release.add_argument("--notes", help="release notes; defaults to subjects since the last tag")
    args = parser.parse_args()
    try:
        if args.command == "intent":
            tag = intent()
            if tag:
                print(tag)
        else:
            prepare(args.version, args.notes)
    except (ReleaseError, OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as exc:
        print(f"Release error: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
