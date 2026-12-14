# Model2Vec 0.6.1

The library sources and [MIT license](LICENSE) come from the published
[model2vec-rs 0.6.1](https://crates.io/crates/model2vec-rs/0.6.1) crate,
[upstream revision](https://github.com/MinishLab/model2vec-rs/tree/c4bb5b14efc46f7788847577c4f813b8cc9c6b63).
The manifest is based on Cargo.toml.orig, with publishing disabled and the
CLI and benchmarks omitted.

Upstream requires tokenizers 0.21. This snapshot uses 0.23 so the app can
enable the pure Rust regex backend for the same tokenizer used by the model.
The client enables local-only inference and embeds the
[Chinese/English model](../potion-zh-en/VENDORED.md).

When an upstream release supports the same tokenizer dependency, restore the
registry dependency in the client and remove this copy. Check that Cargo
resolves one tokenizer version and run the assistant recall tests.
