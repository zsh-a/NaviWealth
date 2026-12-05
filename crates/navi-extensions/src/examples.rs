//! Built-in example extensions, shipped as files so the app and the tests load the same package.

/// A packaged extension: its manifest and script.
pub struct Package {
    pub manifest: &'static str,
    pub script: &'static str,
}

/// 订阅追踪: monthly charges in the granted transactions, a Today card and a published fact.
pub const SUBSCRIPTIONS: Package = Package {
    manifest: include_str!("examples/subs.json"),
    script: include_str!("examples/subs.js"),
};
