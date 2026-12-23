# NSH engine 0.11.0

Source: the published [`nsh-engine` 0.11.0 crate](https://crates.io/crates/nsh-engine/0.11.0), upstream
[`longbridge/nsh`](https://github.com/longbridge/nsh), commit
`02c8f4fbae450c705340178e1ce34e49a44961c8` (the crate's `.cargo_vcs_info.json`). Apache-2.0, see
[license](LICENSE-APACHE). The production source is retained. The upstream
split-module integration tests are retained as `tests/module_source.rs` and
exercise registered sources, independent engines, claimed errors and normal platform fallback;
the core's shared geometry scanner is copied from the matching release so
the source is standalone.

Local change: a UI registry's initial setup can register a module source
resolver (`navi_module_source::register`). The shared, dependency-free
`module-source` crate keeps the application independent of the engine:
the CLI resolves its Rust UI modules against the published NSH crates,
and the runner owns the engine. Each engine captures its own resolvers.
`State::load_chunks` asks those resolvers before its platform sink, then
delivers source through the ordinary `Message::Chunk` import path. Unrelated
chunk requests keep the upstream platform behavior. There are no changes to
the JS loader, its module-name validation, or runtime capabilities.

The symbolicator also uses oxc_sourcemap 11. A missing source path leaves
its stack frame unchanged; the source index is retained so later entries
still resolve to the right file.

The app manifest selects this snapshot with `[patch.crates-io]`. NSH 0.11
carries the patch into generated runner workspaces. Its runtime extension
installer activates NSH extension packages rather than resolving a pending
named module from the [approved local registry](../../docs/architecture/extensions.md).
Remove the patch when upstream can supply this on-demand chunk source.
