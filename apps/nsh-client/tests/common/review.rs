//! Real pointer navigation of the scrollable Review overview under its floating dock.
use super::{FlowActions, Headless};
use nsh_core::geometry::Points;

pub fn press(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_for(selector)?;
    let screen = app.screen();
    let scoped = format!("id:pane-review >> {selector}");
    if let (Some(pane), Some(target), Some(active)) = (
        screen.layout("id:pane-review")?,
        screen.layout(&scoped)?,
        screen.layout(selector)?,
    ) && !pane.hidden
        && !target.hidden
        && target == active
    {
        let top = pane.bounds.origin.y.0 + 24.0;
        let bottom = screen
            .layout("label:Today")?
            .map(|dock| dock.bounds.origin.y.0)
            .unwrap_or(pane.bounds.origin.y.0 + pane.bounds.size.height.0);
        let y = target.bounds.origin.y.0;
        // Reveal the requested overview control instead of pressing through
        // the dock. The native scroll view remains the owner of the gesture.
        if y < top || y + target.bounds.size.height.0 > bottom {
            let center = y + target.bounds.size.height.0 / 2.0;
            app.scroll(&scoped, Points(center - (top + bottom) / 2.0))?;
        }
    }
    app.press_ready(selector)
}
