# NaviWealth Native Client (`apps/nsh-client`)

Engineering guide for NaviWealth's native shell on [NSH](https://github.com/longbridge/nsh) **0.9.0**.

- **Product behavior:** [`docs/product/product-scope.md`](../../docs/product/product-scope.md)
- **Extension platform & host contracts:** [`docs/architecture/extension-platform.md`](../../docs/architecture/extension-platform.md)
- **Personal Agent & conversation runtime:** [`docs/architecture/personal-agent.md`](../../docs/architecture/personal-agent.md)
- **Data, query queue & media runtime:** [`docs/architecture/data-runtime.md`](../../docs/architecture/data-runtime.md)
- **Visual language & motion standards:** [`DESIGN.md`](DESIGN.md)
- **Android BLE & share host:** [`android/README.md`](android/README.md)

## Shell Responsibilities & Layout

The client provides the native shell (four fixed semantic tabs, floating glass dock with a draggable selection lens, Personal Agent, Settings, Extension Manager/Store, confirmation dialogs, credential forms and native recovery) and bridges Rust crates (`navi-finance`, `navi-health`, `navi-storage`, `navi-assistant`, `navi-extensions`) to the installed TypeScript/TSX feature modules. Local receipt OCR runs in `navi-ocr` when the owner shares a single image.

```text
apps/nsh-client/
  src/
    domain/     cross-domain capture/proposal composition, review reading & backup models
    data/       SQLite db/migrations, reactive stores, query runtime, photo media cache,
                assistant runtime adapters, extension host adapters, WebDAV/file backup,
                market/catalog/update schedulers, generic BLE & measurement transactions
    ui/         Porcelain & Ink design tokens, native materials, sheets, charts, toasts,
                host-owned contextual extension surfaces
    pages/      home shell, dock, Personal Agent & directory/tasks, Settings,
                Extension Manager/Store, statement review, saved-record editors & recovery
    i18n/       English and Chinese copy
    preview.rs  desktop-only synthetic preview seeding (compiled out on phones)
  App.tsx       mixed entry mounting the Rust shell, extension pages & BLE bridge
  tsx/
    extensions/ host TSX module linker (Pages.tsx) and generic BLE bridge (BleTransport.ts)
  android/      app-owned Kotlin/Gradle foreground BLE & incoming-share host
  tests/        Rust headless flows (nsh-testing) and mixed TSX acceptance flows
```

## Development Commands

Run from `apps/nsh-client/`:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked                                         # unit tests & headless flows
cargo test --locked --test headless capture::                # focused native flow
cargo test --locked --test extension_flows extension_review_overview::

npm ci --ignore-scripts --no-audit
npm run format:check                                        # checks App.tsx, tsx/, tests/*.test.ts
nsh check                                                   # mixed TSX/native bridge type check
node ../../tool/build-native-test-app.mjs                   # rebuild compiled test bundle after App.tsx/tsx changes

nsh run                                                     # desktop GTK window (phone-sized)
nsh run --target android                                    # generic dev host (no BLE handlers)
NW_PREVIEW=afu-wl-scale nsh test tests/scale-mixed.test.ts  # mixed BLE/scale flow with fixtures
nsh test tests/share-mixed.test.ts                          # Android incoming share flow
nsh test tests/extension-defaults-native.test.ts            # default bundled extension providers
nsh test tests/extension-store-native.test.ts               # Store native flow
```

App-owned Android host builds (from repository root):

```sh
bash tool/build-nsh-android-host.sh debug     # side-by-side com.naviwealth.app.bledev APK (arm64)
bash tool/build-nsh-android-host.sh release   # unsigned production arm64 APK
```

- WSL2 + Windows emulator debugging setup: see [Local Development](../../docs/development/local-development.md#nsh-android-debugging-from-wsl2-emulator-on-windows).
- Native flow registration and build-cache cleanup: see [NSH test and build cache](../../docs/development/local-development.md#nsh-test-and-build-cache).
- Release signing (`tool/sign-nsh-apk.sh`) and `latest.json` updater manifest: see [Branch Protection & Releases](../../docs/operations/branch-protection.md#nsh-android-releases). Runtime diagnostics are available in the regular APK.

## Desktop Previews

`src/preview.rs` (desktop-only) seeds synthetic state into a fresh data directory so views can be inspected or tested without real credentials:

```sh
XDG_DATA_HOME=$(mktemp -d) \
NW_PREVIEW=account,meals,finance,assets,light \
NW_PREVIEW_ROUTE=assets nsh run App.tsx --target linux
```

- `NW_PREVIEW` flags include `light`, `dark`, `account`, `responses`, `meals`, `goal`, `favorites`, `drafts`, `finance`, `assets`, `holdings`, `afu-wl-scale`.
- `NW_PREVIEW_ROUTE` targets include `assets`, `assets-add`, `assets-empty`, `asset-history`, `asset-account`, `asset-balance`, `records`, `records-jump`, `records-day`, `review`, `review-month`, `transaction`, `edit`, `settings`, `model`, `assistant`, `assistant-ready`, `assistant-missing`, `assistant-ask`, `assistant-photo:<path>`.
- Optional helpers: `NW_PREVIEW_BASE_URL`, `NW_PREVIEW_PHOTOS`, `NW_PREVIEW_ASSISTANT_IMAGES` (colon-separated), `NW_PREVIEW_EDITOR=1`, `NW_PREVIEW_WIDTH`, `NW_PREVIEW_HEIGHT`.

Desktop GTK previews and emulator runs are development checks—they do not replace physical Android device acceptance.

## Official NSH 0.9.0 Reuse & Host Exceptions

Built against [NSH 0.9.0](https://github.com/longbridge/nsh/tree/v0.9.0). Controls, sheets, selectors, calendars, plots and toasts wrap `nsh-base` while keeping NaviWealth's Porcelain & Ink styles and transactional guarantees:

| Area | Official NSH API | App-Specific Contract Retained |
|---|---|---|
| Toasts (`src/ui/toast.rs`) | `ToastManager`, `ToastStack`, `Toast` | Single toast, 4.5 s Undo across sheets without timer reset, retiring View on new task |
| Choice chips & pickers (`src/ui/button.rs`, extensions) | `Toggle`/`ToggleGroup`, `Radio`/`RadioGroup` | Controlled selection, Rust `Memo` as TSX `Accessor` for measurement algorithm preference |
| Month calendars & date picker (`src/ui/date_picker.rs`, `src/pages/review_calendar.rs`) | `Calendar`, `Sheet`, `Button` | Heat shading, record/weight marks, locale week start, exact caller bounds |
| Disclosures & segmented controls | `Collapsible`, `Button.expanded`, `Tabs`/`Tab` | App-owned state and accessibility labels |
| Sheet keyboard lift (`src/ui/sheet.rs`) | `Sheet` Android keyboard inset | Planned sheet height and fixed actions without resizing |
| Backup export (`src/data/backup_file.rs`) | `nsh-extra::share` | Sealed `NWBK` file handoff and desktop save dialog fallback |
| Incoming Android shares (`src/data/incoming.rs`) | `on_host_event` | Batched text + up to 4 images (`IncomingShare.kt`) staged into unsent draft or statement review |
| App update checks (`App.tsx`, `src/data/updates.rs`) | `nsh/updater.checkForUpdate()` | Daily/manual checks, cached result, exact repository/tag validation before opening link |

**Deliberate native adapters (outside NSH 0.9.0 defaults):**
- **Generic BLE transport:** App-owned Kotlin host (`android/`) since NSH 0.9.0 has no BLE API.
- **Model SSE streaming:** Pinned pi-rust HTTP transport (`navi-assistant`), because NSH's Rust `fetch` aggregates full responses.
- **WebDAV (`PROPFIND`/`MKCOL`):** Blocking Rust `ureq` worker with WebPKI roots and no credential-carrying redirects.
- **Exact money fields:** Decimal strings (official `NumberInput` is floating-point).
- **Offline securities search:** Custom paged code/name/pinyin/alias index over SQLite.
- **Persistent business data:** SQLite (`rusqlite`, bundled); NSH KV (5 MiB) stays a preferences store only.

## Encrypted Backups (`NWBK`) & Photo Lifecycle

- **Format:** `NWBK` v2 uses Argon2id (32 MiB, 3 passes) + XChaCha20-Poly1305 with an authenticated header, sealing the SQLite database plus referenced photos (v1 DB-only files remain restorable).
- **Scope:** Includes finance ledger/holdings/manual prices & FX/audit/valuation snapshots, health meals/favorites/notes/weights/composition/source-tagged wearable observations, Personal Agent threads/segments/tasks/receipts/linked drafts/approved memories, and signed extensions/grants/audit/private data. **Excludes** all credentials/API keys/passphrases, re-fetchable caches (public catalog, provider quotes/bars), unlinked legacy drafts and scale drafts.
- **Transport:** Supports HTTPS WebDAV (daily foreground auto-backup without photos; manual backup with photos; timestamped conditional `PUT`, never auto-deleting remote files) and local file export via Android's `FilesProvider` share sheet (handoff cache expires after 24 h).
- **Staged atomic restore:** Verifies decryption, SQLite integrity, schema compatibility and replacement constraints on disposable scratch data, shows before/after counts, saves an encrypted local safety copy, then commits in one transaction. Content-addressed photos (`SHA-256` on Android) never overwrite existing files with different contents; startup reclaims unreferenced photos and interrupted scratch files.
