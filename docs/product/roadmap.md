# Open acceptance gates

The [product scope](scope.md) describes shipped behavior. The next priority is a signed upgrade on the owner's Android phone, followed by hardware and performance verification. **All gates below remain open.** Headless tests, desktop previews, emulator screenshots and successful APK publication do not establish physical acceptance.

| Order | Required outcome | Procedure |
|---|---|---|
| 1 | Upgrade in place and recover from a clean install; verify TLS, Back, IME, shares, payment capture and interruption recovery. | [Daily path](../testing/device-acceptance.md#gate-1--physical-android-daily-path--signed-in-place-upgrade) |
| 2 | Complete weighing and reconnect through the installed AFU-WL extension and the generic Android transport. | [BLE lifecycle](../testing/device-acceptance.md#gate-2--physical-afu-wl-scale--generic-ble-lifecycle) |
| 3 | Measure startup, rendering, memory, power, import latency, themes and accessible display settings. | [Physical performance](../testing/device-acceptance.md#gate-3--physical-device-performance-material--accessibility-acceptance) |
| 4 | Check real receipt OCR, model recognition, long conversations and Review fidelity. Scripted replay covers contracts, not answer quality. | [Quality acceptance](../testing/device-acceptance.md#gate-4--real-model-quality-acceptance) |

## Gate 5 — Extend the platform only on demand
Only add new host capabilities when a concrete in-scope feature requires them (see [Extension Platform Completion Criteria](../architecture/extension-platform.md#completion-criteria)):
- **Extension-declared sheet routes** (arbitrary extension modal sheets beyond native task overlays).
- **Broader foreground event & service composition:** Business-draft suggestions from foreground events, additional allowlisted `source-tasks` adapters, and physical SQLite indexing for `private_data` only if real usage outgrows the 2,048-row / 1 MiB snapshot bound.
- **Authoring ergonomics:** Further `extension-dev.mjs` improvements driven by real package authoring; keep SDK types, capability tests, AI authoring prompts, permissions and integration tests updated together on every capability change.

## Operating rules

- **Scope discipline:** Every new feature must answer a daily or weekly question; adding a new record kind requires a removal or written reason in [Product Scope](scope.md).
- **Architecture discipline:** Domain truth stays in `navi-finance` and `navi-health`; new user-facing features default to TypeScript extensions under [Extension Platform](../architecture/extension-platform.md). Native code owns confirmation, recovery, credentials and reusable capabilities.
- **NSH pinning:** Pin NSH **0.9.0** behind local UI/host adapters; keep headless tests and physical-device acceptance strictly separated.

Flutter import was cancelled when Flutter and Sync v3 retired on 2026-11-15. The [owner archive checklist](../operations/maintenance.md#retired-flutter-services) is separate from Android acceptance.
