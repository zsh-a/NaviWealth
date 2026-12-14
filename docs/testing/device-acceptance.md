# Device and model acceptance

Use a signed build on the owner's phone for device checks. Record the build, device and Android version, starting state, actions, observations and any failures against each [open gate](../product/roadmap.md). Keep private evidence off the repository. Development tests cannot close these gates. [Historical Android evidence](android-evidence.md) identifies the exact older host and transport tested.

## Gate 1 — Physical Android Daily Path & Signed In-Place Upgrade
Verify on the owner's physical Android phone with a signed release APK (`com.naviwealth.app`):
- **In-place upgrade & migrations:** Upgrade from the previously installed signed release; confirm SQLite schema migrations (through the current version defined in `apps/nsh-client/src/infrastructure/database/migrations.rs`), photos, preferences, signed extension cutover, pending payment receipts and existing business records survive cleanly.
- **Clean-install restore:** Export an encrypted `NWBK` backup (with photos), restore onto a clean install via both WebDAV and the Android share sheet / Files picker, and verify balances, holdings, prices, recorded snapshots, conversations, memories and extensions match exactly.
- **Real networking & TLS:** Exercise live HTTPS/TLS on-device for LLM streaming (Anthropic / OpenAI Chat / Responses), Tencent quotes, Frankfurter FX, catalog download, Garmin Personal API, WebDAV backup, GitHub update check and signed Extension Store download.
- **Android system lifecycle:** Verify real IME/keyboard placement across sheets and composer, system Back across retained extension/native stacks, incoming Android shares (Alipay, WeChat, Gallery, Files) on both cold start and warm `singleTask` resume, opt-in Accessibility auto-capture on real WeChat Pay / Alipay payment-success and bill-detail screens (including background spool drain and notification tap), and process-death recovery (interrupted tasks never auto-replay).
- **Auto-record:** Verify the separate default-off switch. Confirm an account and merchant category, then check a new matching payment, an unknown merchant and a possible duplicate. Only the first should post automatically. Undo should return it to review without re-posting on resume. Check disabling and restoring a backup both stop automatic writes.
- **Bank SMS capture:** Verify ordinary receive-SMS eligibility for the actual signed APK install path and phone, explicit denial/revocation and off/on behavior, delivery while the activity is closed, and supported real bank purchase formats (synthetic fixtures do not establish coverage). Verify manual sharing without permission and matching/possible duplicate review with existing payment receipts and later statements.
- **Payment notification capture:** Verify system notification-access consent, denial/revocation, off/on, service reconnection and background delivery on the owner's phone. Check actual WeChat/Alipay completed automatic deductions, renewals, transit charges and merchant-scanned payment-code notices, with unsupported/reminder/refund notices ignored. Check observed-time labeling and possible duplicate review with accessibility, bank SMS and subsequent statements. Measure incremental callback CPU/use alongside the screen-capture power gate.

## Gate 2 — Physical AFU-WL Scale & Generic BLE Lifecycle
Prior physical evidence (2026-11-18/19, pre-extension bridge) confirmed `AFU-WL-TZ-A1` discovery in 49 ms with precise location granted and a complete `DF/08` + `D0` profile → stable `D5` → `D6` impedance sequence (7.652 s). That bridge has since been replaced by the generic BLE host and optional `afu-wl-scale` TypeScript extension (schema 62). Remaining physical gates:
- Complete fresh end-to-end weighing sessions through the installed `afu-wl-scale` package and compare weight/impedance against the scale display.
- Verify repeated reconnect, cold-start remembered-scale connect, protocol/profile initialization, permission denial/revocation, Bluetooth toggle off/on, and background/resume session fencing on a real phone.
- Validate experimental Wu 2015 / Sun 2003 applicability and readings carefully before relying on them over legacy Segal.

## Gate 3 — Physical-Device Performance, Material & Accessibility Acceptance
Measure on physical hardware (emulator timing is comparative only):
- App binary size, cold startup & signed module-load latency with the bundled packages and active Store packages.
- Rendering smoothness, floating surface blur/backdrop cost, and memory under simultaneous scoped mounts and tab/Back transitions; include deep Records timeline scrolling with meal photos, incremental loads and source-revision refresh.
- Battery use under foreground idle, screen-off background, active market refresh and normal WeChat/Alipay use with auto-capture on/off. Compare CPU activity, network requests and wakeups on the same device; verify real payment receipt coverage and latency after the bounded window traversal and scheduling changes, including Alipay merchant-scanned payment codes when a readable payment result is displayed.
- Large statement parsing latency in JavaScript (`statement-importers` on multi-megabyte real Alipay/WeChat exports) and real Android file picker reliability.
- Both light and dark themes, small-phone viewports, Android font scales **1.15×** and **1.3×**, and reduced-motion behavior across all 4 default extension tabs and Personal Agent.

## Gate 4 — Real-Model Quality Acceptance
Scripted loopback SSE fixtures verify protocol, cancellation, validation and persistence contracts, not model intelligence. Use [synthetic evaluation](agent-evaluation.md) first. Obtain owner approval before sending data to a real model. Check local OCR separately:
- Multimodal meal/receipt/screenshot recognition accuracy, clarification ergonomics and `source_image` attribution.
- Local RustO!/PP-OCRv6 Tiny receipt OCR on explicitly shared real payment images: supported-field coverage, exact amount and reference, uncertain-image fallback, cold/warm latency, peak memory and installed APK size.
- Long-conversation compaction/summary fidelity across real multi-day Main threads.
- Review AI reading usefulness and adherence to fact-only citation constraints.
