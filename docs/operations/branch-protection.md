# Main Branch, CI And Release Policy

`main` is the only long-lived branch. Direct pushes are currently permitted without a GitHub branch-protection Ruleset, so CI acts as post-push validation on `main` and pre-merge validation on pull requests.

## One CI and Release Pipeline

`.github/workflows/nsh-client.yml` (**nsh client**) is the single entry for
pushes to `main`, pull requests and explicit APK release commits. The plan job
uses the event's base commit to select whole relevant suites; an unavailable
base runs all suites. Documentation runs on every change. Only obsolete runs
of the same ordinary suite are canceled; release runs are isolated by commit SHA.

| Suite | When | Checks |
|---|---|---|
| Client (`nsh-checks.yml`) | Client, domain, extensions, shared build inputs | Static checks and core Rust tests; parallel headless and extension flow tests; extension package/fixture freshness, mixed TSX and signed Store tests |
| Domain (`crates.yml`) | Domain crates, OCR models or shared Rust configuration | `fmt`, strict Clippy and `--locked` tests for all six domain workspaces |
| Documentation (`docs.yml`) | Every push/PR | Link/path checks and release/check tooling regression tests |
| Android host | Android host changes without an APK build | Pinned NSH Java runtime, JVM tests and strict release lint |
| Android packaging | Explicit release or manual main-branch Android build | Full ARM64 cross-compilation, JVM tests, lint and unsigned APK assembly |

A release runs all required suites on the exact candidate commit in parallel
with Android packaging. There is no second full CI run for a pushed tag.
`nsh-checks.yml`, `crates.yml` and `docs.yml` are reusable workflows; the
independent Extension Store continues to call the same client validation.
The rolling securities catalog workflow remains independent.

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
