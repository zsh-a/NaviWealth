# Android host for the mixed NSH client

This host provides generic foreground Bluetooth LE transport to the NSH/Rust
application. It loads the TSX bundle from APK assets. Installed extensions own
device pairing flows and packet formats; Rust reviews the measurement evidence
and commits confirmed records.

- [Bluetooth lifecycle and permissions](../../../docs/architecture/android/hardware.md)
- [Incoming shares, local OCR, accessibility, payment notifications and bank SMS](../../../docs/architecture/android/capture.md)
- [Diagnostics and trace history](../../../docs/architecture/android/diagnostics.md)
- [Physical acceptance checklist](../../../docs/acceptance.md)

## APK updates

Only the release manifest declares `REQUEST_INSTALL_PACKAGES` and NSH’s
private `UpdateApkProvider`. The packaged `nsh-updater.json` selects GitHub.
Settings validates the version and exact release asset URL before requesting
a download. NSH verifies the file, requests install access when needed and
opens Android’s installer. No update starts automatically after a restart.

## Build

Use NSH **0.11.0**, Android SDK platform 36, build tools 35.0.1, an Android NDK for
NSH's native build, and JDK 17. The checked Gradle wrapper pins Gradle 8.13;
AGP 8.9.2 and Kotlin 2.1.20 are pinned in the build files. The Gradle host
and NSH both compile for and target API 36. Lint excludes only
`ChromeOsAbiSupport` for the deliberate phone/arm64 ABI choice; all other
warnings remain errors.

From the repository root:

```sh
./tool/build-nsh-android-host.sh runtime
./apps/nsh-client/android/gradlew -p apps/nsh-client/android testDebugUnitTest lintRelease
./tool/build-nsh-android-host.sh debug
./tool/build-nsh-android-host.sh release
```

`runtime` prepares the Java SDK and icon for Kotlin compilation/tests without
building the mixed native library. `prepare` builds the mixed APK and extracts
inputs without running Gradle. `NSH_BIN` selects the CLI; `NSH_MIXED_APK` can
reuse a previously built mixed APK; `NSH_ANDROID_AAR` can select the matching
SDK. The script checks or installs the CLI-matched Android runtime,
before pinning the runtime path, and verifies the exact 0.11.0 Java SDK digest. The default embedding
SDK download also verifies its pinned official release archive checksum.

The unified `nsh client` workflow checks host changes with JVM tests and strict
release lint; release commits run the same checks during APK assembly before
signing. Use `./tool/check.sh --ci android-host` from the repository root to check
the host without building the NDK library.

Only **classes.jar** and the consumer rules are taken from the embedding AAR.
Its prebuilt `libnsh.so` is never shipped: the application-linked library comes
from the mixed app's own NSH package. Generated files live under `.nsh/` and
`android/app/generated/`; both are ignored. The app id, version and build are
read from `nsh.json`. Its `android.allowBackup` setting disables system backup
in NSH's generated package. The app-owned host has its own manifest and data
extraction rules. The default NSH private storage path is retained. Like the official standalone
runner, `NaviStandalone` gives NSH ownership of system-bar appearance so its
icons follow the app’s light/dark choice.

The release APK is unsigned and non-debuggable:
`app/build/outputs/apk/release/app-release-unsigned.apk`. Apply the existing
`tool/sign-nsh-apk.sh` in CI using the fixed repository release key. A debug APK
uses the local Android debug key and the separate `com.naviwealth.app.bledev`
application id, preserving any installed release and its data.
Building this host does not publish or install anything.

Both APK variants compress native libraries for direct APK distribution.
Android extracts them during installation, reducing the download size at the
cost of additional installed storage compared with mapping uncompressed
libraries directly from the APK.

NSH 0.11.0 analyzes the mixed entry and selects release runner features rather
than building its full default runtime. Keep `plot` in `nsh.json` because
extension bundles loaded after startup use it; JS, SVG and the updater are
selected by the entry. NSH packages the native library with the generated
`runner` profile, which overrides Cargo's release settings. The Android build
script sets `opt-level = "s"`, Thin LTO and eight codegen units on that profile
so LLVM can work in parallel. This favors faster builds at the cost of a
larger extracted library; measure both the compressed APK and the installed
library when tuning. Unwind behavior and NSH's separate crash symbols remain
unchanged.
