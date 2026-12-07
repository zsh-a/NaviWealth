//! Review-specific actions and selection assertions.
use super::Headless;

pub fn press(app: &mut Headless, selector: &str) -> Result<(), String> {
    super::tab::press(app, "pane-review", selector)
}

/// Wait for the actual accessibility selection of a period in the shared strip.
pub fn selected(app: &mut Headless, key: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-period-{key}");
    app.wait_until(&selector, super::GONE, |screen| {
        screen
            .accessibility(Some(&selector))
            .ok()
            .flatten()
            .is_some_and(|node| node.selected)
    })
}
