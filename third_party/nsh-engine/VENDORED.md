# NSH engine 0.9.0

Source: the published [`nsh-engine` 0.9.0 crate](https://crates.io/crates/nsh-engine/0.9.0), upstream
[`longbridge/nsh`](https://github.com/longbridge/nsh), commit
`82eb033376f57ece6285371e779718a2fc0be2a5` (the crate's `.cargo_vcs_info.json`). Apache-2.0, see
[license](LICENSE-APACHE). The production source is retained. The upstream
split-module integration tests are retained as `tests/module_source.rs` and
exercise registered sources, independent engines, claimed errors and normal platform fallback;
the core's shared geometry scanner is copied from the matching release so
the source is standalone.

Local change: a UI registry's initial setup can register a module source
resolver (`module_source::register`). Each engine captures its own resolvers.
`State::load_chunks` asks those resolvers before its platform sink, then
delivers source through the ordinary `Message::Chunk` import path. Unrelated
chunk requests keep the upstream platform behavior. There are no changes to
the JS loader, its module-name validation, or runtime capabilities.

The symbolicator also uses oxc_sourcemap 11. A missing source path leaves
its stack frame unchanged; the source index is retained so later entries
still resolve to the right file.

Both the app manifest and its `.cargo/config.toml` select this snapshot. The
latter also applies to NSH CLI-generated Android and headless workspaces.
When NSH gains an equivalent supported source-provider API, remove this
patch and use the upstream implementation.
