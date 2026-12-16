# NSH engine 0.10.0

Source: the published [`nsh-engine` 0.10.0 crate](https://crates.io/crates/nsh-engine/0.10.0), upstream
[`longbridge/nsh`](https://github.com/longbridge/nsh), commit
`292a3489fbffc1002c8f6b70df44212d704f5316` (the crate's `.cargo_vcs_info.json`). Apache-2.0, see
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

Both the app manifest and its `.cargo/config.toml` select this snapshot. The
latter also applies to NSH CLI-generated Android and headless workspaces.
NSH 0.10's [launch extensions](https://github.com/longbridge/nsh/blob/v0.10.0/docs/dev/extensions.md)
load a fixed set at startup. They cannot supply a new signed module to a
running engine after the owner installs, updates or restores it. Remove the
patch when the host can serve a split-module import on demand upstream.
