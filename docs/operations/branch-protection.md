# Main Branch, CI And Release Policy

`main` is the only long-lived branch. Direct pushes are currently permitted without a GitHub branch-protection Ruleset, so CI acts as post-push validation on `main` and pre-merge validation on pull requests.

## One CI and Release Pipeline

`.github/workflows/nsh-client.yml` (**nsh client**) is the single entry for
pushes to `main`, pull requests and explicit APK release commits. The
[shared planner](../../tool/ci/plan.py) compares the event base to the candidate,
including both paths of a rename. Missing bases, manual dispatches, release
commits and changes to the pipeline itself select every relevant job.
A later push cancels only the same phase or crate on the same ref. Explicit
release, manual and Store runs have separate concurrency groups per run.

| Changes | Checks |
|---|---|
| Every push or PR, including Markdown within workspaces | Documentation links and paths, architecture rules, release and CI tooling tests |
| Client or domain implementation, extensions or shared Rust inputs | Full client matrix in `nsh-checks.yml` |
| Individual Rust integration tests | Formatting, all-target Clippy and the owning flow group; shared helpers select all groups |
| Agent evaluation driver only | Local replay of 450 synthetic cases, never a live model |
| TSX tests or extension tooling tests | Client formatting, extension tooling and installer freshness, NSH types and mixed flows |
| Domain workspace | Format, strict Clippy and locked tests for the affected crate. Storage changes also test finance and health; shared Rust settings select all six |
| Android host, app metadata or icon | JVM tests and release lint; APK packaging includes both and replaces the separate host job |

The full client matrix runs six jobs in parallel: core (including signed Store
installation), Assistant and shell flows, remaining business flows, extension
flows, Agent replay, and mixed TSX with package validation. Rust jobs restore
one shared dependency cache; only core saves it. Mixed TSX and Android use
separate caches. Only jobs using the NSH CLI install it.

An explicit release or manual Android build on `main` builds ARM64 alongside
the full client, domain and documentation checks. Signing waits for all four.
Pushing the release tag does not trigger a second validation. The independent
Extension Store uses the same complete client matrix. The rolling securities
catalog workflow remains independent.

Local verification: `./tool/check.sh --plan` lists the affected checks;
`./tool/check.sh` runs the quick local checks, `./tool/check.sh --full` runs
the complete non-release gates, and `./tool/check.sh --ci PHASE` reproduces a
named CI phase. See [Local Development](../development/local-development.md).

## Repository Secrets & Variables

| Name | Kind | Used by |
|---|---|---|
| `KEYSTORE_BASE64` | Secret | Signed Android APK releases (`nsh-client.yml`) |
| `KEYSTORE_PASSWORD` | Secret | Signed Android APK releases |
| `KEY_ALIAS` | Secret | Signed Android APK releases |
| `KEY_PASSWORD` | Secret | Signed Android APK releases |
| `EXTENSION_STORE_SIGNING_KEY` | Secret | Base64 PKCS#8 DER Ed25519 private key (`extension-store.yml`) |
| `EXTENSION_STORE_PUBLIC_KEY` | Variable | Standard base64 raw 32-byte Ed25519 public key embedded via `NW_EXTENSION_STORE_PUBLIC_KEY` |

## Extension Store Publishing

The manual `.github/workflows/extension-store.yml` workflow builds and verifies the 5 optional signed `.nshpkg` installers and publishes immutable assets plus an Ed25519-signed format-2 `catalog.json` to the rolling `extension-store` GitHub prerelease (never marked `latest`).

- `catalog.json` is uploaded last, after all referenced package assets are present, pinning each package's public verification root, revision identity, minimum app version, size and SHA-256 digest.
- The Android packaging job embeds `EXTENSION_STORE_PUBLIC_KEY` into `NW_EXTENSION_STORE_PUBLIC_KEY` and fails if absent or malformed. Local builds without that variable still display offline catalog metadata but disable downloads.
- Do not rotate the Store signing key without planning a client trust-anchor update; installed packages and backups never depend on Store reachability.

## NSH Android Releases

From a clean `main` branch, after committing the intended product changes:

```bash
./tool/release.sh
# Optional explicit version and user-facing release notes:
./tool/release.sh --version 0.32.0 --notes "Release highlights"
```

The command checks remote history, increments the patch version (unless
specified) and Android build number, synchronizes `nsh.json`, `Cargo.toml` and
`Cargo.lock`, regenerates the mixed test fixture and verifies freshness. It
commits a `NaviWealth-Release: nsh-vX.Y.Z` trailer and pushes only `main`.
Ordinary development leaves version/build numbers unchanged. The trusted main
push is the explicit release request; PRs and ordinary commits cannot publish.

1. Run the client, domain and documentation suites once on the release commit,
   alongside `tool/build-nsh-android-host.sh release` (ARM64 build, JVM tests,
   strict lint). Rust/NSH build caches are split by Linux and Android; successful
   main builds can warm caches for subsequent releases. The Rust toolchain and
   NSH CLI are pinned.
2. After every required job succeeds, sign the unsigned APK with
   `tool/sign-nsh-apk.sh` using the fixed release key. Verify the certificate,
   APK contents, ABI, permissions and non-debuggable status. Keep unsigned and
   signed workflow artifacts for 14 days for partial retries.
3. Generate `latest.json` with the official `nsh update-manifest` command and
   `SHA256SUMS`; create the annotated `nsh-vX.Y.Z` tag on that exact commit and
   publish `NaviWealth.apk`, `latest.json` and `SHA256SUMS` as the latest GitHub
   release. Reject a tag pointing elsewhere or a version/build older than the
   published release. Never overwrite assets of a completed release.

The command prints the commit SHA and lookup commands. To inspect or resume:

```bash
gh run list --workflow nsh-client.yml --commit <sha>
gh run view <run-id> --log-failed
gh run rerun <run-id> --failed
gh release view nsh-vX.Y.Z
```

Retry the same run for an infrastructure or transient test failure; successful
jobs and their retained artifacts are reused. A code fix requires a new commit
and new release request. Re-running `tool/release.sh` on an existing release
commit does not bump again. Formal publication is complete only when the
GitHub Release contains all three files. A manual dispatch with
`android=true` on `main` builds and signs an artifact without publishing.

- **Diagnostics:** The normal APK includes the local diagnostic recorder.
  Detailed recording is an owner-controlled, time-bounded runtime setting.
- **Package identity:** Production package ID is `com.naviwealth.app` (fixed
  certificate since v0.2.1 build 4). The rolling securities catalog and
  `extension-store` releases use `--latest=false`; the in-app updater reads APK
  releases. Historical Flutter releases remain untouched.
