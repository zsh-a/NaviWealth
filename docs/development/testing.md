# Choosing the right check

From the repository root, inspect `./tool/check.sh --plan`, then run `./tool/check.sh`. It uses the same [change planner](../../tool/ci/plan.py) as CI. A quick local check can target a single test; CI selects whole jobs. For the full local non-release suite, first check the [build cache](setup.md#nsh-test-and-build-cache), then run `./tool/check.sh --full`.

## Focused verification

| Change | Command from the root | Evidence |
|---|---|---|
| Documentation and automation | `./tool/check.sh --ci docs` | Links, images, anchors, index, architecture and tooling regressions |
| Rust domain | `./tool/check.sh --rust navi-finance trade` | Substitute crate and test filter. Includes formatting and strict Clippy. |
| Client core | `./tool/check.sh --ci rust-core` | Library and isolated native tests |
| Cross-generation backup | `./tool/check.sh --ci converter` | Convert the frozen 0.31.72 file and restore it with the Rust client |
| Conversation or navigation | `./tool/check.sh --ci rust-assistant` | Assistant and shell groups |
| Other business workflows | `./tool/check.sh --ci rust-business` | Remaining headless groups |
| Extension host | `./tool/check.sh --ci rust-extensions` | Installed package flows |
| Agent scenarios | `./tool/check.sh --ci agent-replay` | [450 synthetic cases](evaluation.md), no live model |
| SDK and installers | `./tool/check.sh --ci extensions` | Tooling, type and freshness checks |
| Signed Store installation | `./tool/check.sh --ci store` | Isolated Store verification with a test public key |
| Mixed UI | `./tool/check.sh --ci mixed` | Rust and TSX surfaces together |
| Android host | `./tool/check.sh --ci android-host` | JVM tests and lint |

The core CI job also runs the [backup conversion check](../../tool/backup-converter/tests/roundtrip.ts). Its encrypted fixture is a synthetic 0.31.72 export augmented with scale and event records, an invalid installer and an old grant. Keep it independent of the current serializer. The test rejects tampering and a wrong passphrase, then checks the ledger, measurements, conversation, proposal, draft, photos and event after restore. Neither code nor grants may transfer. Install the locked dependencies with `npm ci --prefix tool/backup-converter --ignore-scripts` on Node.js 24 or later. Run `npm --prefix tool/backup-converter run browser` after building to exercise both the Pages route and the standalone HTML offline.

## Flow registration

The native client links the shared app into five integration test binaries:
`headless`, `extension_flows`, `backup_file`, `extension_export`, and
`extension_store`. Register each Rust flow in its group’s `mod.rs`. The `assistant`,
`recording`, `health`, `ledger` and `shell` groups belong to `headless`;
`packages` belongs to `extension_flows`. Mixed TSX flows live in `tests/ui/`.
The local `--ci rust-headless` aggregate runs the whole binary and Agent replay.
CI instead runs `rust-assistant` (Assistant and shell), `rust-business` (its
complement) and `agent-replay` in parallel. The replay driver runs only the
ignored benchmark groups and rejects missing or duplicate cases. Use
`--ci rust-extensions` for the separate package flows.
The docs CI phase also checks group registration and dependency boundaries
(`python3 -m unittest tool.tests.test_architecture`).
The [contract check](../../tool/tests/test_contracts.py) compares the Rust wire
types with the SDK declarations: fields, enum values, and what may be absent or
null in each direction. After changing either side, run
`python3 -m unittest tool.tests.test_contracts`.
The share-backed flows and signed Store checks retain separate processes.
From `apps/nsh-client/`, run a single flow module with
`cargo test --locked --test headless capture::` or
`cargo test --locked --test extension_flows extension_review_overview::`.

For a local mixed UI pass, run `./tool/check.sh --changed-ui` for local changes against the default base or
`./tool/check.sh --changed-ui main` to select against a revision. Edits to mixed tests run just those files.
Shared UI and application changes select the full mixed set, one file per NSH process. Keep the full mixed job for release coverage. The client TypeScript check
includes every extension source tree and SDK declarations.

## Android interaction checks

Follow [setup](setup.md#nsh-android-debugging-from-wsl2-emulator-on-windows) and run a single mixed file from `apps/nsh-client/`. Check state after the interaction as well as the visual result.

```bash
adb devices
nsh test --target android tests/ui/extension-defaults-native.test.ts
nsh test --target android tests/ui/merchant-rules-native.test.ts
nsh test --target android tests/ui/quick-expense-native.test.ts
nsh test --target android tests/ui/dining-native.test.ts
nsh test --target android tests/ui/subscription-scopes-native.test.ts
```

For the scale, run `NW_PREVIEW=afu-wl-scale nsh test tests/ui/scale-mixed.test.ts` for scripted BLE events and `NW_PREVIEW=afu-wl-scale nsh test --target linux tests/ui/afu-wl-scale-native.test.ts` for the installed UI. The preview installer is desktop-only, and simulated host handlers require the headless runner. To check the algorithm picker on Android, install the signed package on the emulator, allow Bluetooth measurements, then open the scale’s settings. No Bluetooth connection is needed to set the default.

The generic emulator host is useful for layout and scripted UI flows. Use the [app-owned host](../../apps/nsh-client/android/README.md) for Kotlin behavior. Neither synthetic BLE events nor a successful debug upgrade closes a [physical gate](../acceptance.md).

### Measure Android navigation

Use a separate debug install with enough synthetic history to scroll Records in both directions. Clear filters, unlock the emulator and close any sheets. Replace the package below with that install’s ID. Omit `--cold-start` to keep its current process; the flag force-stops that package before measuring startup.

```bash
rtk python3 tool/android-performance.py --serial emulator-5554 --package com.naviwealth.app.restoretest --cold-start
```

The script checks the selected controls in English or Chinese. It resets Android frame counters before each scenario and reports frames, janky frames, jank percentage and p95 in milliseconds under `scenarios`:

- `first_pass` and `warm_tabs`: the same circuit from Today through Records, Assets and Review and back. Only a cold launch gives the first circuit a fresh process.
- `records_scroll`: two opposing swipes. Unchanged target geometry fails the check rather than counting stationary frames.
- `review_period`: switch between week and month twice, ending on the original unit. The selected date range can change. The run finishes on Today.

For each scenario, `stages` reports p50 and p95 milliseconds for input handling through sync queueing, queueing through drawing commands, and drawing commands through buffer swap. Use these to locate a slowdown. Android retains only a recent window of per-frame timestamps; `samples` counts usable, unflagged frames in that window. Use the whole-scenario `frame_p95_ms` and jank rate to judge the result. A faster input stage alone does not mean smoother scrolling.

A cold run requires the bundled Today page with **Expense** (or **Quick expense** during onboarding) visible. `android_launch_ms` is Activity Manager’s TotalTime. `dock_observed_ms` and `today_action_observed_ms` are upper bounds on observing the dock and the enabled action after the Today query resolves. They include UI Automator idle waits and ADB latency, not just drawing time.

Keep timings and memory measurements separate. `pss_kib` is final process memory. Run again with `--sample-pss` to collect navigation samples at one-second intervals plus collection time. `navigation_pss_kib.max_observed` is the highest sample, not an instantaneous peak. Sampling itself can affect frame pacing. For a phone baseline, keep the APK, dataset and device fixed, record the appearance and repeat each cold run at least three times. Compare median launch time and the same scenario’s frame p95 and jank rate. Never mix emulator or test-host numbers into phone results.

To inspect NSH frame costs during a mixed scenario, run from the repository root:

```sh
set -o pipefail
(cd apps/nsh-client && nsh test --target android --fps -v tests/ui/assets-native-mixed.test.ts 2>&1) | python3 tool/android-performance.py --nsh-log -
```

For meal detail, substitute `tests/ui/meal-sheet-native.test.ts`. It opens one- and twelve-food meals three times each, with motion enabled. Compare the active samples between OPEN and CLOSE markers. The pauses separate transitions; do not treat idle FPS or test-driver elapsed time as animation performance.

The parser retains only numeric samples from the verbose stream. Each sample reports FPS,
refresh rate and p95 stage times in milliseconds. Idle periods can reduce FPS. Compare like
interactions; these samples are separate from Android’s frame counters above.

### Navigation reference on the Android emulator

On 2026-12-19, the API 36 x86_64 emulator ran the NSH 0.10.1 development host with Today 1.0.15, Records 1.0.21 and Review 1.0.12. Each appearance started a new test session in light mode, Chinese, motion enabled, with one synthetic lunch per day for 96 days ending 2026-12-05. The host was already running. Use `--package com.longbridge.nsh.host` without `--cold-start` while this fixture is open.

Each cell reports frame p95 in milliseconds and janky frames / rendered frames for one pass.

| Effect | First circuit | Warm circuit | Records scroll | Review period | Final PSS (MiB) |
|---|---:|---:|---:|---:|---:|
| Simple | 250 · 91/95 | 117 · 115/117 | 121 · 48/49 | 300 · 23/24 | 174.9 |
| Frosted | 400 · 77/77 | 133 · 108/109 | 150 · 41/41 | 250 · 23/24 | 182.0 |
| Liquid | 250 · 82/82 | 150 · 99/99 | 300 · 30/30 | 200 · 24/24 | 178.2 |

Android marked at least 95% of frames janky in every scenario. In a separate warm Liquid memory run the highest of 43 samples was 183,223 KiB, and scroll p95 was 121 ms instead of 300 ms. That variation makes this a useful stress case but a poor basis for ranking effects. Repeat Records scrolling on a physical phone before changing defaults.

## How CI selects jobs

On a pull request or push to `main`, [the workflow](../../.github/workflows/nsh-client.yml) compares the event base and both paths of each rename. A missing base, manual run, release commit or pipeline change selects the full checks. A later push cancels only the same phase or crate on the same ref. Release, manual and Store runs each have their own concurrency group.

| Changes | Checks |
|---|---|
| Every push or PR, including Markdown within workspaces | Documentation links, anchors, images, paths and index consistency, architecture rules, release and CI tooling tests |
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
the full client, domain and documentation checks. Signing waits for all required checks.
Pushing the release tag does not trigger a second validation. The independent
Extension Store uses the same complete client matrix. The rolling securities
catalog workflow remains independent.

[Signing and publication](release.md) · [Physical acceptance](../acceptance.md)
