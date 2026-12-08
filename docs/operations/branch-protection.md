# Main Branch And Release Policy

`main` is the only long-lived branch. The repository currently permits direct
pushes and has no GitHub branch-protection rule or Ruleset. CI therefore acts as
post-push validation on `main` and as pre-merge validation when contributors
choose to use pull requests.

## CI checks

- `Rust domain crates`: fmt, clippy and tests for `navi-storage`, `navi-finance`,
  `navi-health` and `navi-assistant`, including recognition provider contracts
- `nsh checks`: client fmt, clippy and headless tests, TypeScript formatting,
  and mixed NSH type and flow checks
- `Documentation`: first-party document links/code paths, including `llms.txt`
  and the Android host README, plus checker regression tests
- `securities-catalog`: bakes the catalog from `tool/asset_catalog/sources/`
  and republishes the rolling catalog release when they change

Rust checks use path filters. The documentation checker also runs on source
changes so it can catch broken links after a move. The `nsh client` release
workflow calls `nsh checks` on the dispatched ref. It runs each
`*-mixed.test.ts` file directly because the Rust suite runs separately. CI uses an
unoptimized dev profile for most NSH dependencies and can restore Rust caches
saved on `main`. The arm64 APK is built with the Android release profile.

## Optional protected-main setup

If protected-main development is re-enabled, use a Ruleset and require only
checks that are present for the changed paths.

## Repository secrets

| Name | Used by |
|---|---|
| `KEYSTORE_BASE64` | Signed NSH Android releases |
| `KEYSTORE_PASSWORD` | Signed NSH Android releases |
| `KEY_ALIAS` | Signed NSH Android releases |
| `KEY_PASSWORD` | Signed NSH Android releases |
| `EXTENSION_STORE_SIGNING_KEY` | Store publisher, base64 PKCS#8 DER Ed25519 private key |

## Extension Store

The manual `extension-store` workflow builds and verifies optional signed NSH installers, then publishes immutable assets and a signed `catalog.json`
to the rolling `extension-store` prerelease (not the latest APK release).
The catalog is uploaded last, after referenced package assets are present. Its format 2 entries authenticate public package roots alongside revision identity and digest. Publish this catalog together with the first APK supporting signed packages; the retired catalog format is not accepted.
Packages are reviewed and downloaded only on owner request.

Before the first Store release, generate a dedicated Ed25519 key pair
outside the repository on a trusted machine. Keep the private key in secure
storage. Configure these two repository settings through GitHub's approved
secret/variable mechanism:

- Actions secret `EXTENSION_STORE_SIGNING_KEY`: base64 of the private key in
  PKCS#8 DER format.
- Actions variable `EXTENSION_STORE_PUBLIC_KEY`: standard base64 of the raw
  32-byte Ed25519 public key, corresponding to that private key.

The Android packaging job embeds the public pin through
`NW_EXTENSION_STORE_PUBLIC_KEY` and fails if the variable is absent or
malformed. The Store publishing job checks the signer corresponds to that pin.
Local development can set the same public variable before the NSH build;
without it, offline catalog entries remain visible but downloads are disabled.
No signing private key is needed in the application, developer build or test.

Publish the first signed Store catalog before distributing the Store-enabled
APK. Do not replace the key without planning a client trust-anchor update;
clients keep trusting the public key with which they were built. Existing
installed packages and backups do not depend on Store reachability.

## NSH releases

The `nsh client` manual workflow runs the Linux client checks in parallel with
`tool/build-nsh-android-host.sh release`. Its Gradle unit tests, lint and
assembly are the Android host checks for release.
The app-owned host packages the app-linked NSH 0.8.1 native library and TSX
bundle. The signing job waits for both jobs to pass, downloads the unsigned
APK from a one-day workflow artifact, and uses the fixed repository keystore.
It verifies the certificate and APK before uploading `naviwealth-release-arm64-v8a`
or, for a diagnostic dispatch, `naviwealth-diagnostic-arm64-v8a`.
Missing credentials, debug certificates or signature verification failures
stop publication. `tool/sign-nsh-apk.sh` keeps passwords out of command
arguments and removes temporary key material. Do not replace this with
freshly generated debug keys.

A standard build of an `nsh-vX.Y.Z` tag verifies that the tag, app metadata
in `apps/nsh-client/nsh.json` and Rust package version match. The release is
titled after the tag subject and uses the tagged commit's notes plus a link to
the build. It publishes `NaviWealth.apk`, the pinned `nsh update-manifest`
output `latest.json`, and `SHA256SUMS` covering both files. The manifest points
to the tagged release page for installation. Branch and diagnostic dispatches
stop after uploading the signed workflow artifact.

The package id is `com.naviwealth.app` (2026-11-15; the earlier
`com.naviwealth.health.nsh` installs migrate by clean-install restore from a
WebDAV backup). New NSH releases are marked latest so the official updater can
read `releases/latest/download/latest.json`. The rolling securities catalog is
always a prerelease with `--latest=false`.
Existing historical Flutter release artifacts are not overwritten. Subsequent
releases must retain the fixed key.

Version 0.21.0 is the first release configured to publish the update manifest.
