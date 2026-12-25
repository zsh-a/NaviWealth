# Local-first data policy

NaviWealth serves one owner on one Android phone. There is no NaviWealth account, backend, automatic cross-device sync or cloud relay. Desktop builds are for development and tests.

## Storage and export

The live SQLite database is **not encrypted by the app**. It relies on Android's private app directory and OS protections, without SQLCipher or Keystore. Personal settings are stored with the records. The 5 MiB NSH KV store holds device-local state. Credentials and the backup passphrase stay in private storage and are excluded from backups.

- **Device backups:** `NWBK` files use Argon2id and XChaCha20-Poly1305. They include personal settings, model destinations, WebDAV address and username, signed packages, roots, grants, audits and private extension data. The owner selects a file destination or HTTPS WebDAV folder. Daily foreground backups include encrypted images when enabled. An existing records-only schedule stays records-only until the owner opts in. WebDAV can observe object sizes and reuse within a destination; it receives neither photo names nor plaintext digests. See [backup scope](data.md#backup-and-restore).
- **Explicit exports:** Readable extension data and exported diagnostic reports are separate from encrypted backups. Treat the destination as a recipient of that data.
- **Continuity:** Losing the device without a usable backup and its passphrase loses local records.

## What can leave the phone?

| Operation | Local work | Recipient and payload |
|---|---|---|
| Model setup | Filter returned IDs locally. Changing the server origin clears the draft key. | Opening the model picker requests metadata with the configured service key, if any. Testing sends a fixed tool check. Neither request includes personal records or chat history. |
| Conversation | Thread storage, context selection, tool execution, memory retrieval and confirmation | The [selected model endpoint](agent/overview.md#destination-and-consent) can receive submitted text/images, bounded history, account context, recalled memories and relevant tool results after destination consent. This includes model-assisted summarization. [App Actions](agent/tools.md#combine-changes-in-one-review) can return requested settings (including date of birth or sex), investments, visible daily tracker entries and selected pages of statement rows or mapping rules. The import tool does not send the original file. The request can include saved skill titles from the current topic. Tool discovery can return a matching skill, related memories, metric identifiers and relevant active goals. An explicit query may include target units, progress, current observations or insight evidence. When requested with record access, it can also return up to six same-day purchases or trades, or a day’s intake, activity and weight. The workspace tool can return the current conversation’s saved skill prompts, saved view definitions and pinned Today layout. Refreshing and filtering a saved view are local. Unconfirmed portion suggestions stay out of tool results and recall. |
| Review reading | Period calculations and figure insertion | The authorized service receives period summary facts or the selected event and its permitted companion facts. Period readings exclude raw entries, notes and photos. |
| Receipt capture | Offline OCR on an explicitly shared image; a sanitized copy stays with the pending receipt and can travel in photo-inclusive backups; local parsers for supported payments | Automatic capture makes no model or network request. An unsent image or text draft can later be sent by the owner. |
| Public research | Validate and bound requests | The owner-selected search endpoint receives the query, any configured parameters and optional API key. The search configuration stays in local secret storage outside backups. Fetching a public page contacts its publisher. |
| Markets and distribution | Offline catalog search, package verification | Tencent and Frankfurter serve market requests. GitHub serves catalog, update and Store assets. Update checks can run daily. The owner starts the APK download and separately confirms installation in Android. |
| Integrations and devices | Host mediates credentials, permissions and measurement review | Approved integrations contact declared HTTPS origins, e.g. Garmin. Bluetooth profiles communicate with the selected nearby device. |

## Enforced boundaries

- Only owner-configured models are eligible. Device-local service grants distinguish reviews, chat with reviews, cross-service history within each thread, and optional search across all topics and services. The last option includes message excerpts, task titles and status, and saved skill prompts. No background agent, shell/file tooling or dynamic pi-rust plugin loading. Restart and restore never replay tools. Saving a proposed record, goal, memory or reminder requires explicit confirmation.
- [Signed packages](extensions.md) share the NSH runtime. They contain a manifest and optional module source, not native binaries. Trust the publisher before installing. A file task receives only the single text file selected in the system picker, never a path or persistent directory access. The Store is a signed static catalog, not a backend.
- `source-tasks` use allowlisted adapters with per-call consent. Integration origins are exact, credentials host-isolated, redirects disabled and leases single-flight. Health sync is off by default and groups `run-integration` with `write-health-observations`. The host checks each operation separately.
- `use-ble` requires a reviewed GATT profile. Android handles permissions and foreground transport. `write-measurement-drafts` lets the host validate evidence for review, not silently save it.
- [Reminders](data.md#reminders) are checked on the phone without a model call. Planned notice text stays in app-private storage. A locked screen shows only the kind of reminder, never its figures.
- [Payment capture](android/capture.md) is opt-in per channel. Accessibility, receive-SMS and notification access are separate Android grants. Automatic SMS and notification handling reads no history, retains no raw messages and sends no SMS. Only supported completed payments become normalized evidence. A separate, default-off [auto-record grant](android/capture.md#auto-record-known-payments) covers new captures with confirmed account and merchant rules and no duplicate or conflict. Manual shares still need review and work without those grants.

See [product scope](../product.md) for supported workflows and [architecture](overview.md) for ownership of domain and storage invariants.
