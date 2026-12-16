//! Opt-in sources for independently installed native application modules.
//! A UI set registers its source during `Registry::setup`; each engine owns
//! its own resolver alongside the normal platform chunk loader.

use std::cell::RefCell;

pub type Source = Box<dyn Fn(&str) -> Option<Result<String, String>>>;

thread_local! {
    static SETUP: RefCell<Option<Vec<Source>>> = const { RefCell::new(None) };
}

/// Adds a source resolver during the engine's UI registry setup. Returning
/// `None` leaves an unrelated chunk to the normal platform loader. The
/// resolver runs on this engine's thread, and its source is compiled by the
/// same module loader as ordinary split bundles.
///
/// # Panics
/// Outside the registry setup phase.
pub fn register(source: impl Fn(&str) -> Option<Result<String, String>> + 'static) {
    SETUP.with(|setup| {
        setup
            .borrow_mut()
            .as_mut()
            .expect("module sources must be registered during engine setup")
            .push(Box::new(source));
    });
}

/// Runs one engine's registry setup and returns only its resolvers.
pub fn collect(setup: impl FnOnce()) -> Vec<Source> {
    SETUP.with(|sources| {
        let mut sources = sources.borrow_mut();
        assert!(sources.is_none());
        *sources = Some(Vec::new());
    });
    // Reset the temporary registration state even if a UI set panics.
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            SETUP.with(|sources| {
                sources.borrow_mut().take();
            });
        }
    }
    let _reset = Reset;
    setup();
    SETUP.with(|sources| sources.borrow_mut().take().unwrap_or_default())
}
