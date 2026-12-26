# NSH client

Start with the [setup guide](../../docs/development/setup.md). Run `nsh run` here for a desktop preview, or `nsh run --target android` to try the generic development host. Use the [app-owned Android host](android/README.md) for BLE and system services.

## Shell Responsibilities & Layout

The client provides the native shell (four fixed semantic tabs, floating dock with a draggable selection, Personal Agent, Settings, Extension Manager/Store, confirmation dialogs, credential forms and native recovery) and bridges Rust crates (`navi-finance`, `navi-health`, `navi-storage`, `navi-assistant`, `navi-extensions`) to the installed TypeScript/TSX feature modules. Local receipt OCR runs in `navi-ocr` when the owner shares a single image.

```text
apps/nsh-client/
  src/
    app/              startup, foreground services and desktop preview
    shell/            routes, native actions, presentation, dock and retained slots
    features/         capture, import, records, finance, dining, health, metrics,
                      goals, reminders, review, assistant, models, extensions,
                      backup, storage and settings; native screens live in ui/
    extension_host/   registry, runtime, queries, effects, capabilities and NSH bridge
    infrastructure/   SQLite lifecycle, backup formats, photos, TLS, diagnostics and tasks
    platform/         incoming shares, capture services, keyboard and system updates
    ui/               shared components, materials, typography, motion and tokens;
                      it never imports a feature
    appearance.rs     the theme, light/dark mode and effects that Settings saves
                      and ui/ draws
    i18n/             English and Chinese copy, failure messages and formatting
  App.tsx       mixed entry mounting the Rust shell, extension pages & BLE bridge
  tsx/
    extensions/ host TSX module linker (Pages.tsx) and generic BLE bridge (BleTransport.ts)
  android/      app-owned Kotlin/Gradle foreground BLE & incoming-share host
  tests/        Rust headless flows (nsh-testing) and mixed TSX acceptance flows
```

The shell translates validated actions into native screens. For example, the
assistant resolves a saved card to a typed destination; only its UI decides how
to present that destination. Business modules do not import page components.
The app supplies market visibility to the quote scheduler, so it never needs
to interpret the route stack.

In `features/assistant/`, start with `ui/compose/` for message input and
`queue.rs` for live corrections and waiting drafts. `runtime.rs` dispatches
requests and retries; `model.rs` and `persistence/` own conversation state and
SQLite storage. See the [Agent implementation map](../../docs/architecture/agent/overview.md#implementation-map)
for tools, record validation and receipts.

The SDK and extension host share a typed contract; host
queries produce data, while `effects/commands.rs` handles owner actions.
The host coordinates ordered migrations and atomic restore under
`infrastructure/database/`. Each module describes its own tables, checks and
photo references in a `Store`; `app/stores.rs` lists them once.
Use `app/changes.rs` for committed record updates and `app/projections.rs` for
the journal and body snapshots shared by startup and restore.

## Desktop Previews

`src/app/preview.rs` (desktop-only) seeds synthetic state into a fresh data directory so views can be inspected or tested without real credentials:

```sh
XDG_DATA_HOME=$(mktemp -d) \
NW_PREVIEW=account,meals,finance,assets,light \
NW_PREVIEW_ROUTE=assets nsh run App.tsx --target linux
```

- `NW_PREVIEW` flags include `light`, `dark`, `account`, `responses`, `meals`, `goal`, `favorites`, `drafts`, `finance`, `assets`, `holdings`, `quotes` (with `holdings`: provider closes and a watched share), `afu-wl-scale`.
- `NW_PREVIEW_ROUTE` targets include `assets`, `assets-add`, `assets-empty`, `asset-history`, `asset-account`, `asset-balance`, `records`, `records-jump`, `records-day`, `review`, `review-month`, `transaction`, `edit`, `settings`, `model`, `assistant`, `assistant-ready`, `assistant-missing`, `assistant-ask`, `assistant-photo:<path>`.
- Optional helpers: `NW_PREVIEW_BASE_URL`, `NW_PREVIEW_PHOTOS`, `NW_PREVIEW_ASSISTANT_IMAGES` (colon-separated), `NW_PREVIEW_EDITOR=1`, `NW_PREVIEW_WIDTH`, `NW_PREVIEW_HEIGHT`.

Desktop GTK previews and emulator runs are development checks—they do not replace physical Android device acceptance.

## Shared controls and adapters

Use [the design system](DESIGN.md) and the components in `src/ui/`. The dock and `DesignSegments` share a draggable selection treatment. A drag previews the destination; release changes the selection. Vertical movement belongs to the parent scroll view. Use decimal strings for money fields.

The shell owns Android shares, BLE, permission prompts and update checks. Model streaming uses the [Agent runtime](../../crates/navi-assistant/README.md). A dedicated WebDAV worker keeps credentials off redirects. SQLite stores records and portable settings. NSH KV holds device-local state, credentials and service consent.

[Build and test](../../docs/development/testing.md) · [Queries and backups](../../docs/architecture/data.md) · [Extension host](../../docs/architecture/extensions.md)
