# Release operations

For the APK use the [release command](#nsh-android-releases) only on explicit request. Publishing the [Extension Store](#extension-store-publishing) is independent. Both rely on [CI](testing.md#how-ci-selects-jobs).

## NSH Android Releases

From a clean `main` branch, after committing the intended product changes:

```bash
./tool/release.sh
# Optional explicit version and user-facing release notes:
./tool/release.sh --version 1.0.0 --notes "Release highlights"
```

For the first API 4 release, specify `--version 1.0.0`. Tell owners to export and [convert](../guides/backup-restore.md) **before upgrading**. The release command and CI reject versions below the highest minimum host version in the committed offline catalog (currently 1.0.0). Publish it separately after the APK is available; leave the previous catalog and its assets intact.

The command checks remote history, increments the patch version (unless
specified) and Android build number, synchronizes `nsh.json`, `Cargo.toml` and
`Cargo.lock`, regenerates the mixed test fixture and verifies freshness. It
commits a `NaviWealth-Release: nsh-vX.Y.Z` trailer and pushes only `main`.
Ordinary development leaves version/build numbers unchanged. The trusted main
push is the explicit release request; PRs and ordinary commits cannot publish.

The [CI pipeline](testing.md#how-ci-selects-jobs) handles the following steps automatically:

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
   `SHA256SUMS`. The CLI reads the signed APK through a versioned ARM64 filename
   to produce the `android-aarch64` entry with its size and SHA-256. Publish
   that entry with the tag-specific URL ending in `/NaviWealth.apk`.
   The app displays the release notes. Only the GitHub release adds the build link and commit ID.
   Create the annotated `nsh-vX.Y.Z` tag on that exact commit and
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
- **Package identity:** Production package ID is `com.naviwealth.app` with a fixed
  signing certificate. The rolling securities catalog and
  `extension-store-v3` releases use `--latest=false`; the in-app updater reads APK
  releases. Keep existing release assets immutable.

## Backup converter on GitHub Pages

Before announcing the first 1.0 upgrade, check the frozen export with `./tool/check.sh --ci converter`. In **Settings → Pages**, select **GitHub Actions** as the source. Run [Publish backup converter](../../.github/workflows/backup-pages.yml) manually from the tested `main` revision. The workflow replaces the Pages site with the static converter. It does not publish an APK or Store packages.

Open [the converter](https://zsh-a.github.io/NaviWealth/convert/) and test the offline download with the synthetic fixture before sharing the link. To roll back, revert the converter change on main and publish the tested revision again.

## Extension Store Publishing

The manual `.github/workflows/extension-store.yml` workflow builds and verifies the optional signed `.nshpkg` installers and publishes immutable assets plus an Ed25519-signed format-3 `catalog.json` to the rolling `extension-store-v3` GitHub prerelease (never marked `latest`).

- `catalog.json` is uploaded last, after all referenced package assets are present, pinning each package's public verification root, revision identity, minimum app version, size and SHA-256 digest.
- The Android packaging job embeds `EXTENSION_STORE_PUBLIC_KEY` into `NW_EXTENSION_STORE_PUBLIC_KEY` and fails if absent or malformed. Local builds without that variable still display offline catalog metadata but disable downloads.
- Do not rotate the Store signing key without planning a client trust-anchor update; installed packages and backups never depend on Store reachability.

## Repository Secrets & Variables

| Name | Kind | Used by |
|---|---|---|
| `KEYSTORE_BASE64` | Secret | Signed Android APK releases (`nsh-client.yml`) |
| `KEYSTORE_PASSWORD` | Secret | Signed Android APK releases |
| `KEY_ALIAS` | Secret | Signed Android APK releases |
| `KEY_PASSWORD` | Secret | Signed Android APK releases |
| `EXTENSION_STORE_SIGNING_KEY` | Secret | Base64 PKCS#8 DER Ed25519 private key (`extension-store.yml`) |
| `EXTENSION_STORE_PUBLIC_KEY` | Variable | Standard base64 raw 32-byte Ed25519 public key embedded via `NW_EXTENSION_STORE_PUBLIC_KEY` |
