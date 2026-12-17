pub mod backup;
pub(crate) mod clock;
pub(crate) mod database;
pub(crate) mod diagnostics;
pub(crate) mod photos;
pub(crate) mod tasks;
pub(crate) mod tls;

/// One NSH storage namespace per application generation. Domain owners
/// declare their own suffixes; credential cleanup only visits current slots.
macro_rules! kv_key {
    ($suffix:literal) => {
        concat!("nw.1.", $suffix)
    };
}
pub(crate) use kv_key;
