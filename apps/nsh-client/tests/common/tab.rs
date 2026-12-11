//! Real pointer navigation of a tab's content under the floating dock.
use super::{FlowActions, Headless};
use nsh_core::geometry::Points;

pub fn press(app: &mut Headless, pane_id: &str, selector: &str) -> Result<(), String> {
    app.wait_for(selector)?;
    let screen = app.screen();
    let pane_selector = format!("id:{pane_id}");
    let scoped = format!("{pane_selector} >> {selector}");
    if let (Some(pane), Some(target), Some(active)) = (
        screen.layout(&pane_selector)?,
        screen.layout(&scoped)?,
        screen.layout(selector)?,
    ) && !pane.hidden
        && !target.hidden
        && target == active
    {
        let top = pane.bounds.origin.y.0 + 24.0;
        // The glass bar rises above its labels; its own top is the edge.
        let bottom = screen
            .layout("id:floating-dock-bar")?
            .or(screen.layout("label:Today")?)
            .map(|dock| dock.bounds.origin.y.0)
            .unwrap_or(pane.bounds.origin.y.0 + pane.bounds.size.height.0);
        let center = target.bounds.origin.y.0 + target.bounds.size.height.0 / 2.0;
        if center < top || center > bottom {
            let nodes = screen.layout_nodes();
            let pane_node = nodes
                .iter()
                .find(|node| node.test_id.as_deref() == Some(pane_id));
            let scrollable = pane_node.is_some_and(|pane_node| {
                nodes.iter().any(|node| {
                    if !node.scroll.as_ref().is_some_and(|scroll| {
                        !scroll.horizontal
                            && scroll.content_size.is_some_and(|content| {
                                content.height.0 > node.bounds.size.height.0 + 0.5
                            })
                    }) {
                        return false;
                    }
                    let mut parent = node.parent;
                    while let Some(ancestor) = nodes.iter().find(|node| node.id == parent) {
                        if ancestor.id == pane_node.id {
                            return true;
                        }
                        parent = ancestor.parent;
                    }
                    false
                })
            });
            // A short pane needs no scroll. If it still covers a control, the
            // real press below reports that; a real failed scroll also fails.
            if scrollable {
                app.scroll(&scoped, Points(center - (top + bottom) / 2.0))?;
            }
        }
    }
    app.press_ready(selector)
}

/// Reach a mounted row of a parent-viewport virtual list. A distant loaded row
/// is intentionally absent until the scroll window gets near it.
pub fn scroll_until(
    app: &mut Headless,
    scroll_selector: &str,
    target: &str,
    distance: Points,
    max_steps: usize,
) -> Result<(), String> {
    for _ in 0..max_steps {
        if app.screen().matches(target)? {
            return Ok(());
        }
        app.scroll(scroll_selector, distance)?;
    }
    app.wait_for(target)
}
