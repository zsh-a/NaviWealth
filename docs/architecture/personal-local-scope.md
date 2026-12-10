# Personal, Local-Only Scope

Status: accepted (2026-11-13; updated 2026-11-27 for Personal Agent, 2026-12-06/08 for the Extension-First platform and device/integration boundaries).

## Context

NaviWealth is built primarily for one owner on one Android phone:

- Holdings detail, double-entry accounting, meal/weight tracking and Garmin daily data stay in scope.
- Data stays on-device; only passphrase-encrypted backups leave the app sandbox.
- There is no parity goal with the retired Flutter client or Sync v3 backend (`flutter-final` tag, retired 2026-11-15).

[Product Scope](../product/product-scope.md) owns what is built and omitted; this ADR owns the non-negotiable scope, privacy and security boundaries.

## Decisions

1. **No backend, no sync, no accounts.** The client makes no calls to a NaviWealth backend. Sync v3, user accounts and cloud relays are retired. Data continuity from Flutter was handled by archive export only; no one-time Flutter importer exists.
2. **Android-only release target.** Desktop builds exist solely for development, previews and headless tests. Web and iOS are out of scope.
3. **Small crate set with strict domain boundaries.**

   | Package | Owns |
   |---|---|
   | `crates/navi-storage` | Neutral SQLite opening, versioned migrations, snapshots and atomic table replacement |
   | `crates/navi-finance` | Accounts, double-entry journal, categories, budget, securities catalog, trades, quotes, FX, derived positions and net worth |
   | `crates/navi-health` | Meal/favorite models and repositories, nutrition, weight/review calculations, measurement evidence and source-tagged wearable observation models |
   | `crates/navi-assistant` | Embedded pinned pi-rust (`rpi-runtime` / `rpi-agent` / `rpi-ai`) model resolution, native loop, bounded provider requests, compaction and single-turn calls |
   | `crates/navi-extensions` | Extension manifests, signed NSH package verification, typed capability contracts and schema validation |
   | `crates/navi-ocr` | Bounded local PP-OCRv6 Tiny inference and receipt candidate validation for owner-shared images |
   | `apps/nsh-client` | Native NSH shell, four semantic tabs, Personal Agent, Settings, reactive data/query runtime, device adapters (clock, photos, network, generic BLE), encrypted backup orchestration and cross-domain confirmation transactions |
   | `extensions/` | Independent TypeScript/TSX feature packages and shared `naviwealth-sdk` |

   Domain crates depend only on neutral infrastructure, never on sibling domain business models.
4. **No SQLCipher, no Keystore (2026-11-13; clarified 2026-11-18).** The active SQLite database lives unencrypted inside Android's app-private directory, relying on the OS sandbox and file-based encryption. Credentials (LLM, Brave Search, WebDAV, integration secrets, backup passphrase) stay in app-private storage and never enter exported backups. Only exported backup files (`NWBK`, Argon2id + XChaCha20-Poly1305) leave the sandbox and are passphrase-encrypted. Having an app-owned Gradle host for generic BLE does not add Keystore to this scope.
5. **Direct, user-owned AI only.** [Personal Agent](personal-agent.md) runs on-device through `navi-assistant` against owner-configured LLM profiles (Anthropic Messages, OpenAI Chat Completions or OpenAI Responses). Optional Brave Search uses the owner's own key. No NaviWealth AI relay, background daemon, shell/file tool set or pi-rust dynamic plugin loader is permitted. Destination-scoped consent precedes sending; saved memories and business records require explicit confirmation; restart/restore never replays tools.
6. **Extension-first native TSX platform (2026-12-06/08).** New user-facing features default to independent signed TypeScript/TSX packages running in NSH's shared application runtime ([Extension Platform](extension-platform.md)).
   - **No backend or third-party marketplace:** The first-party Extension Store is a static Ed25519-signed catalog and asset set on GitHub Releases (`extension-store` prerelease). Downloads and grants are explicit owner actions.
   - **No native binary plugins or device shell:** Packages contain only a business manifest and compiled ES module source. Modules share the NSH runtime rather than an instruction-level sandbox—install only trusted code.
   - **Network and hardware by explicit consent:**
     - `source-tasks` use fixed allowlisted host adapters (currently Brave Search) with per-call consent.
     - `integration` extensions declare exact HTTPS origins, keep credentials host-isolated (never script-visible), disable redirects, enforce single-flight leases and run only under default-off `run-integration` (plus `write-health-observations` for source-tagged health data such as Garmin Personal API).
     - `use-ble` hardware extensions declare exact reviewed GATT profiles; Android owns permissions and generic foreground BLE transport, while the host owns measurement validation and confirmation (`write-measurement-drafts`).
   - **Backups:** Signed packages, verification roots, grants, audit logs and extension private/event data enter encrypted backups; integration credentials do not.
7. **Deterministic truth stays native.** Money is exact integer minor units / decimal strings; postings balance per currency. Dated market quotes, FX and observations retain provenance and never overwrite manual entries on the same or newer day.
8. **Payment evidence is narrow and owner-controlled.** Android bank SMS and payment notification capture are independently default-off and require the ordinary system receive-SMS and notification-access grants. SMS is limited to supported bank purchase formats; notifications are limited to newly posted, supported completed WeChat Pay and Alipay payment/deduction formats. The app never reads history, retains raw automatic SMS/notification text, sends messages or calls the network/model for this capture. Only normalized transaction evidence enters the same explicitly confirmed receipt queue. A restricted or denied permission leaves automatic capture inactive; an owner may explicitly share supported receipt content instead.

## Consequences

- Single-device ownership means losing the phone without a recent encrypted backup loses local data; daily automatic WebDAV backups and local file export mitigate this. Reconsider Sync only if multi-device use becomes a real need (requires a new ADR).
- Moving user-facing features, Garmin API protocol, AFU-WL BLE protocol and statement parsers into signed TS packages keeps the Rust host focused on reusable capabilities while requiring physical-device acceptance for startup latency, frame pacing, BLE lifecycle and signed APK upgrades (tracked in [roadmap](../roadmap/roadmap-nsh.md)).
