# Personal, Local-Only Scope

Status: accepted.

Date: 2026-11-13. Updated 2026-11-27 for the owner-authorized local general assistant
and 2026-12-05/06 for the owner-authorized app extension platform and
extension-first direction.

## Context

The product owner decided how far the NSH rewrite goes:

- The app is primarily for the owner's own use.
- Holdings detail must be kept.
- Health is meals, weight and Garmin data, using Garmin's official Personal
  API launched in October 2026.
- Only local backups for now; no Sync.

[Product Scope](../product/product-scope.md) lists the kept and removed
features. The migration became a reduced rewrite, not a port.

## Decision

1. **No parity target.** The Flutter client was retired (2026-11-15) with its
   source archived at the `flutter-final` tag. The NSH client implements only
   Product Scope; KnowledgeOS, ExecutionOS, the Flutter named agents and Memory
   Runtime, and the removed Finance tools are not ported. The owner authorized
   a new general assistant on 2026-11-27 with persistent conversations,
   cross-task memory, web research and multi-step tasks.
2. **Local-only.** The NSH client has no Sync, account or login, and does not
   call a backend. `sync-wire` was never built; Sync v3 and the
   backend retired with Flutter.
3. **Data continuity by archive.** The one-time Flutter import was cut
   (2026-11-15). The exported Flutter backup archive is the record of removed
   data; nothing imports it.
4. **Small package set.**

   | Package | Owns |
   |---|---|
   | `crates/navi-storage` | Neutral SQLite opening, migration execution, snapshots and atomic table replacement |
   | `crates/navi-finance` | Accounts, transactions, categories, budget, statement parsers, securities, trades, quotes, FX, derived positions and net worth |
   | `crates/navi-health` | Meal/favorite models and validated repositories, nutrition, weight and review calculations, measurement evidence and source-tagged wearable observation model |
   | `crates/navi-assistant` | Embedded pi-rust Agent loop, provider adaptation, bounded execution and replay contracts |
   | `apps/nsh-client` | Four tabs, settings, reactive adapters, device clock/photos/network/BLE, encrypted backup orchestration and cross-domain capture/measurement transactions |
   | `navi-extensions` (client feature `extensions`) | Extension manifest validation, capability checks, namespaced extension storage and audit; native module capability contracts (decision 8) |

   No `knowledge-core`, `execution-core` or domain registry; the extension
   platform (decision 8) provides contributions and owner-selected
   page implementations within the fixed four tabs; it is not a domain registry.
   Recognition and the general assistant use pinned pi-rust `rpi-agent` / `rpi-ai` through
   `navi-assistant`. Recognition is a single-turn draft operation; only the
   general assistant uses the multi-step Agent loop. The app owns SQLite sessions,
   memory, permissions and business tools; NSH remains the UI. The pi-rust CLI,
   desktop shell/file tools, native plugin loader and server are not part of the
   app; the app's own extension runtime (decision 8) is separate from them.
5. **No SQLCipher, no Keystore (2026-11-13; host clarification 2026-11-18).**
   The database is plain SQLite in the app's private directory, protected by
   the Android sandbox and file-based encryption; model and Garmin credentials
   stay in app-private storage. Exported backups are the files that leave the
   sandbox, so they are encrypted with a passphrase. The app-owned Gradle host
   supplies generic Kotlin BLE transport to owner-approved hardware extensions; native access is
   technically available. That implementation does not expand the personal
   single-device credential-storage policy or add Keystore to this scope.
6. **Garmin through the Personal API.** Use the self-serve personal key and
   its token flow, read-only. The key and tokens stay in app-private storage
   and never enter exported backups. The reverse-engineered client is not
   ported. Endpoint changes or failures keep the last imported data visible.
7. **Assistant remains local-first.** Agent execution and durable state live on
   the phone. Model requests go directly to the configured user-owned profile;
   optional Brave Search queries and public-page fetches are explicit external
   tool requests. There is no NaviWealth backend, AI relay or background daemon.
   Before the first send to a model destination, separate consent covers chat,
   retrieved memories and requested local records. Saving memory requires
   owner confirmation; business changes use the existing capture review and
   atomic commit. Conversation and memory tables enter encrypted backups;
   model/search keys do not. Process death never authorizes tool replay.
8. **App extension platform (2026-12-05, native TSX direction 2026-12-07).** The
   owner authorized extending the app itself, not the embedded agent runtime.
   Installed native modules run in NSH's existing application runtime, with
   owner trust consent, native capability grants and namespaced storage. They mount inside the
   four tabs or supply the whole content of a tab selected by the owner
   (extension-first decision 2026-12-06), and change business data only through
   confirmed drafts.
   [Extension-first Architecture](extension-first.md) owns the target
   capability families and feature migration boundaries; the
   [current runtime](agent-runtime-current.md#app-extensions-and-the-assistant)
   owns the supported API and its implementation. Background or scheduled runs,
   native binary plugins, direct business writes, new main tabs and
   model-initiated installs, grants or provider selection remain excluded.
   [Product Scope](../product/product-scope.md#extension-platform) defines the
   boundary. It is consistent with the local-only scope:
   - **No backend.** The first-party Extension Store is a static signed
     public catalog and package distribution on GitHub Releases, with no
     account, third-party marketplace, sync, or personal data upload. The
     owner explicitly downloads a package, and all Store, file and assistant
     packages go through the same review before execution.
   - **No native binary plugins or shell.** Packages cannot contain native
     executable plugins or access a device shell. Interpreting scripts avoids
     Android's restrictions on executing code from app-writable storage.
     Native TSX means interpreted ES modules using NSH components, not an
     extension process or a separate sandbox. Only install trusted modules.
   - **Network by consent.** Declared source tasks use fixed allowlisted
     host adapters, a separate grant and explicit per-call foreground
     consent. The current public search source reuses the existing Brave
     connection; arbitrary network access and script-visible keys are excluded.
   - **Backups.** Packages, grants and extension data enter encrypted backups;
     extension credentials stay in app-private storage outside backups.

Also holds: Android only (no Web, no iOS), domain truth in Rust crates with
native shell and capabilities in `apps/nsh-client` and feature modules in
`extensions/`, no backend AI relay, NSH 0.8.1 pinned behind local UI adapters.

## Consequences

- Delivery starts with Health on the existing meal client; Finance follows
  (see the roadmap).
- Losing Sync means one device: a lost phone without a recent exported backup
  loses data. Automatic local backups plus manual export mitigate this;
  reconsider Sync only if a second device becomes a real need (new decision).
- Removed features stay available only in the archived Flutter backup.
- Garmin's Personal API was verified against Garmin's own documentation and
  a real key (2026-11-13).
- The extension platform adds a module loader, permission model and manifest
  format to maintain, and extension data to every backup and restore. Runtime
  startup cost and frame pacing need physical-device evidence from the shared native runtime.
