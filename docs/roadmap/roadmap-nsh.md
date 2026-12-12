# NSH Client Roadmap

Status: active delivery & acceptance gate tracker (revised 2026-12-08).

## Contract And Baseline

- [Product Scope](../product/product-scope.md) owns what is built and omitted.
- [Personal Local Scope](../architecture/personal-local-scope.md) owns privacy, local-only and hardware/network policies.
- [Extension Platform](../architecture/extension-platform.md), [Personal Agent](../architecture/personal-agent.md) and [Data Runtime](../architecture/data-runtime.md) own implemented architecture and contracts.
- **This roadmap owns only active delivery sequencing and open acceptance gates.** Detailed commit history and past test counts live in `git log`, not in this document.

Flutter (`apps/mobile`) and Sync v3 (`apps/backend`) retired on 2026-11-15 and remain archived at the `flutter-final` tag. Headless tests, desktop GTK previews and Android emulator checks are development evidence—they **never** close a physical-device or signed-release gate.

## Delivered Foundation (Code-Complete; Headless / Emulator Verified)

| Milestone | Scope Delivered | Authoritative Reference |
|---|---|---|
| **Phases 0–1 — Health & Backups** | Local SQLite (`navi-storage`, `navi-health`), meals/favorites/nutrition, weight & body composition models (Segal / Wu 2015 / Sun 2003), encrypted `NWBK` WebDAV & local file backup/restore, staged dry-run restore | [Product Scope](../product/product-scope.md#health), [`apps/nsh-client/README.md`](../../apps/nsh-client/README.md) |
| **Phase 2 — Flutter Import** | Canceled 2026-11-15; owner archives Flutter backup + D1 directly | [Personal Local Scope](../architecture/personal-local-scope.md) |
| **Phase 3 — Double-Entry Ledger** | `navi-finance` multi-currency journal (CNY/HKD/USD), statement import review with duplicate detection & batch Undo, balance checks, monthly CNY budget | [Product Scope](../product/product-scope.md#ledger-double-entry) |
| **Phase 4 — Holdings & Valuations** | CN/HK/US securities catalog (GitHub Releases), trades & moving-average cost, Tencent quotes, Frankfurter ECB FX, historical closes/rates, immutable net-worth snapshots & exact attribution | [Product Scope](../product/product-scope.md#holdings) |
| **Phase 5 — Flutter Retirement** | Removed `apps/mobile` and `apps/backend` (tagged `flutter-final`); full Review with attribution & cash-flow Sankey | [Personal Local Scope](../architecture/personal-local-scope.md) |
| **Visual language (Porcelain & Ink)** | Shared light and dark tokens, a four-tab dock with a dedicated writing action, status-first Settings, object detail sheets, allocation & cash-flow Sankey across Rust and TSX | [`apps/nsh-client/DESIGN.md`](../../apps/nsh-client/DESIGN.md) |
| **Personal Agent (pi-rust)** | Unified conversation entry, permanent Main + topical threads, rolling bounded context segments with source-bound summaries, durable tasks/attempts/artifacts/receipts, inline editable cards, image evidence, Brave Search, AI-native Review reading & extension agent capabilities | [Personal Agent](../architecture/personal-agent.md) |
| **Extension-First Platform (R4 core)** | NSH 0.9.0 native TSX module linker, signed `.nshpkg` format, 6 bundled core packages (4 tabs incl. unified net-worth history/snapshots + `valuation-maintenance` + `statement-importers`), 5 curated Store packages (including TS-migrated `garmin-health` integration & `afu-wl-scale` generic BLE), typed query/resource runtime, local `extension-dev.mjs` CLI | [Extension Platform](../architecture/extension-platform.md), [Data Runtime](../architecture/data-runtime.md) |

---

## Active Open Gates

### Gate 1 — Physical Android Daily Path & Signed In-Place Upgrade
Verify on the owner's physical Android phone with a signed release APK (`com.naviwealth.app`):
- **In-place upgrade & migrations:** Upgrade from the previously installed signed release; confirm SQLite schema migrations (through current schema 64), photos, preferences, signed extension cutover, pending payment receipts and existing business records survive cleanly.
- **Clean-install restore:** Export an encrypted `NWBK` backup (with photos), restore onto a clean install via both WebDAV and the Android share sheet / Files picker, and verify balances, holdings, prices, recorded snapshots, conversations, memories and extensions match exactly.
- **Real networking & TLS:** Exercise live HTTPS/TLS on-device for LLM streaming (Anthropic / OpenAI Chat / Responses), Tencent quotes, Frankfurter FX, catalog download, Garmin Personal API, WebDAV backup, GitHub update check and signed Extension Store download.
- **Android system lifecycle:** Verify real IME/keyboard placement across sheets and composer, system Back across retained extension/native stacks, incoming Android shares (Alipay, WeChat, Gallery, Files) on both cold start and warm `singleTask` resume, opt-in Accessibility auto-capture on real WeChat Pay / Alipay payment-success and bill-detail screens (including background spool drain and notification tap), and process-death recovery (interrupted tasks never auto-replay).
- **Bank SMS capture:** Verify ordinary receive-SMS eligibility for the actual signed APK install path and phone, explicit denial/revocation and off/on behavior, delivery while the activity is closed, and supported real bank purchase formats (synthetic fixtures do not establish coverage). Verify manual sharing without permission and matching/possible duplicate review with existing payment receipts and later statements.
- **Payment notification capture:** Verify system notification-access consent, denial/revocation, off/on, service reconnection and background delivery on the owner's phone. Check actual WeChat/Alipay completed automatic deductions, renewals, transit charges and merchant-scanned payment-code notices, with unsupported/reminder/refund notices ignored. Check observed-time labeling and possible duplicate review with accessibility, bank SMS and subsequent statements. Measure incremental callback CPU/use alongside the screen-capture power gate.

### Gate 2 — Physical AFU-WL Scale & Generic BLE Lifecycle
Prior physical evidence (2026-11-18/19, pre-extension bridge) confirmed `AFU-WL-TZ-A1` discovery in 49 ms with precise location granted and a complete `DF/08` + `D0` profile → stable `D5` → `D6` impedance sequence (7.652 s). That bridge has since been replaced by the generic BLE host and optional `afu-wl-scale` TypeScript extension (schema 62). Remaining physical gates:
- Complete fresh end-to-end weighing sessions through the installed `afu-wl-scale` package and compare weight/impedance against the scale display.
- Verify repeated reconnect, cold-start remembered-scale connect, protocol/profile initialization, permission denial/revocation, Bluetooth toggle off/on, and background/resume session fencing on a real phone.
- Validate experimental Wu 2015 / Sun 2003 applicability and readings carefully before relying on them over legacy Segal.

### Gate 3 — Physical-Device Performance, Material & Accessibility Acceptance
Measure on physical hardware (emulator timing is comparative only):
- App binary size, cold startup & signed module-load latency with the 6 bundled packages and active Store packages.
- Rendering smoothness, floating surface blur/backdrop cost, and memory under simultaneous scoped mounts and tab/Back transitions; include deep Records timeline scrolling with meal photos, incremental loads and source-revision refresh.
- Battery use under foreground idle, screen-off background, active market refresh and normal WeChat/Alipay use with auto-capture on/off. Compare CPU activity, network requests and wakeups on the same device; verify real payment receipt coverage and latency after the bounded window traversal and scheduling changes, including Alipay merchant-scanned payment codes when a readable payment result is displayed.
- Large statement parsing latency in JavaScript (`statement-importers` on multi-megabyte real Alipay/WeChat exports) and real Android file picker reliability.
- Both light and dark themes, small-phone viewports, Android font scales **1.15×** and **1.3×**, and reduced-motion behavior across all 4 default extension tabs and Personal Agent.

### Gate 4 — Real-Model Quality Acceptance
Scripted loopback SSE fixtures verify protocol, cancellation, validation and persistence contracts, not model intelligence. Validate against real owner models and data:
- Multimodal meal/receipt/screenshot recognition accuracy, clarification ergonomics and `source_image` attribution.
- Local RustO!/PP-OCRv6 Tiny receipt OCR on explicitly shared real payment images: supported-field coverage, exact amount and reference, uncertain-image fallback, cold/warm latency, peak memory and installed APK size.
- Long-conversation compaction/summary fidelity across real multi-day Main threads.
- Review AI reading usefulness and adherence to fact-only citation constraints.

### Gate 5 — Remaining Extension Platform Capability Gaps (R4 Completion)
Only add new host capabilities when a concrete in-scope feature requires them (see [Extension Platform Completion Criteria](../architecture/extension-platform.md#completion-criteria)):
- **Extension-declared sheet routes** (arbitrary extension modal sheets beyond native task overlays).
- **Broader foreground event & service composition:** Business-draft suggestions from foreground events, additional allowlisted `source-tasks` adapters, and physical SQLite indexing for `private_data` only if real usage outgrows the 2,048-row / 1 MiB snapshot bound.
- **Authoring ergonomics:** Further `extension-dev.mjs` improvements driven by real package authoring; keep SDK types, capability tests, AI authoring prompts, permissions and integration tests updated together on every capability change.

---

## Operating Rules

- **Scope discipline:** Every new feature must answer a daily or weekly question; adding a new record kind requires a removal or written reason in [Product Scope](../product/product-scope.md).
- **Architecture discipline:** Domain truth stays in `navi-finance` and `navi-health`; new user-facing features default to TypeScript extensions under [Extension Platform](../architecture/extension-platform.md). Native code owns confirmation, recovery, credentials and reusable capabilities.
- **NSH pinning:** Pin NSH **0.9.0** behind local UI/host adapters; keep headless tests and physical-device acceptance strictly separated.
- **Owner-side Flutter archive checklist** (external to repository): Before deleting the retired cloud setup, ensure the final Flutter backup is archived in two places, export Cloudflare D1 (`npx wrangler d1 export naviwealth --remote --output=d1-archive.sql`, database `77b6d007-be46-432a-a0f6-8c74e3124997`, Worker `naviwealth-backend`), then delete the Worker and D1.
