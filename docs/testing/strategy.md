# Choosing the right check

From the repository root, inspect `./tool/check.sh --plan`, then run `./tool/check.sh`. It uses the same [change planner](../../tool/ci/plan.py) as CI. A quick local check can target a single test; CI selects whole jobs. For the full local non-release suite, first check the [build cache](../development/setup.md#nsh-test-and-build-cache), then run `./tool/check.sh --full`.

## Focused verification

| Change | Command from the root | Evidence |
|---|---|---|
| Documentation and automation | `./tool/check.sh --ci docs` | Links, images, anchors, index, architecture and tooling regressions |
| Rust domain | `./tool/check.sh --rust navi-finance trade` | Substitute crate and test filter. Includes formatting and strict Clippy. |
| Client core | `./tool/check.sh --ci rust-core` | Library and isolated native tests |
| Conversation or navigation | `./tool/check.sh --ci rust-assistant` | Assistant and shell groups |
| Other business workflows | `./tool/check.sh --ci rust-business` | Remaining headless groups |
| Extension host | `./tool/check.sh --ci rust-extensions` | Installed package flows |
| Agent scenarios | `./tool/check.sh --ci agent-replay` | [450 synthetic cases](agent-evaluation.md), no live model |
| SDK and installers | `./tool/check.sh --ci extensions` | Tooling, type and freshness checks |
| Signed Store installation | `./tool/check.sh --ci store` | Isolated Store verification with a test public key |
| Mixed UI | `./tool/check.sh --ci mixed` | Rust and TSX surfaces together |
| Android host | `./tool/check.sh --ci android-host` | JVM tests and lint |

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
The share-backed flows and signed Store checks retain separate processes.
From `apps/nsh-client/`, run a single flow module with
`cargo test --locked --test headless capture::` or
`cargo test --locked --test extension_flows extension_review_overview::`.

## Android interaction checks

Follow [setup](../development/setup.md#nsh-android-debugging-from-wsl2-emulator-on-windows) and run a single mixed file from `apps/nsh-client/`. Check state after the interaction as well as the visual result.

```bash
adb devices
NW_PREVIEW=afu-wl-scale nsh test --target android tests/ui/scale-mixed.test.ts
```

The generic emulator host is useful for layout and scripted UI flows. Use the [app-owned host](../../apps/nsh-client/android/README.md) for Kotlin behavior. Neither synthetic BLE events nor a successful debug upgrade closes a [physical gate](device-acceptance.md).
