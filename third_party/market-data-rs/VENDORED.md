# market-data-rs source snapshot

Upstream: independent `market-data-rs` repository (not yet published).
Revision: `6f4619a7f00426f46e948ccdbeaecbcc67cf8004`
License: MIT (see LICENSE).

Only the SDK crate is included; the workspace member list excludes the CLI.
README.md describes this host snapshot rather than the absent CLI/HTTP app.
SDK sources are unchanged. The host workspace aligns reqwest with the pinned
pi-rust providers (0.12, bundled WebPKI roots); NaviWealth injects its own
verified TLS client as before. Update from an explicit upstream revision, preserve
this provenance, and rerun the SDK and Android integration tests. Once a remote
repository is published, replace this snapshot with a pinned dependency.
