//! NSH's Android dialog keeps the full window height and reports the
//! software keyboard inset to the sheet.
mod common;

use common::*;
use nsh_core::{Points, Size};

const WIDTH: f32 = 390.0;
const HEIGHT: f32 = 844.0;
const KEYBOARD: f32 = 300.0;
const NAVIGATION: f32 = 24.0;

fn node(app: &Headless, test_id: &str) -> nsh_testing::LayoutNode {
    app.screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some(test_id) && !n.hidden)
        .unwrap_or_else(|| panic!("no {test_id}"))
}

fn keyboard(app: &mut Headless, height: f32) -> Result<(), String> {
    app.set_environment("keyboard", |e| {
        e.keyboard_height = Points(height);
        e.safe_area.bottom = Points(NAVIGATION);
    })
}

fn bottom(app: &Headless, test_id: &str) -> f32 {
    let bounds = node(app, test_id).bounds;
    bounds.origin.y.0 + bounds.size.height.0
}

#[test]
fn the_saved_weight_editor_meets_the_keyboard_in_its_dialog() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    drop(start_in(Some(dir.path()), Vec::new(), None));
    seed_weight(dir.path(), 70.0);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.set_viewport(Size::new(Points(WIDTH), Points(HEIGHT)))?;
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.press_ready("Edit weight")?;
    app.wait_for("label:Weight")?;
    let resting = bottom(&app, "task-sheet");
    assert!(
        (resting - HEIGHT).abs() <= 1.0,
        "without a keyboard it rests on the bottom edge ({resting})"
    );
    keyboard(&mut app, KEYBOARD)?;
    // Only the navigation bar's inset padding lies under the keyboard: the
    // sheet's content ends just above it, with no gap of backdrop between.
    let keyboard_top = HEIGHT - KEYBOARD;
    let under = bottom(&app, "task-sheet") - keyboard_top;
    assert!(
        (under - NAVIGATION).abs() <= 1.0,
        "the sheet should reach {NAVIGATION} pt under the keyboard, not {under}"
    );
    assert!(bottom(&app, "task-header") < keyboard_top);
    keyboard(&mut app, 0.0)?;
    let rested = bottom(&app, "task-sheet");
    assert!(
        (rested - HEIGHT).abs() <= 1.0,
        "it returns to the bottom edge ({rested})"
    );
    Ok(())
}

#[test]
fn the_sheet_also_fits_a_taller_keyboard_than_it_planned_for() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    drop(start_in(Some(dir.path()), Vec::new(), None));
    seed_weight(dir.path(), 70.0);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.set_viewport(Size::new(Points(WIDTH), Points(HEIGHT)))?;
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.press_ready("Edit weight")?;
    app.wait_for("label:Weight")?;
    let keyboard_height = 480.0;
    keyboard(&mut app, keyboard_height)?;
    let keyboard_top = HEIGHT - keyboard_height;
    let under = bottom(&app, "task-sheet") - keyboard_top;
    assert!(
        (under - NAVIGATION).abs() <= 1.0,
        "the sheet should reach {NAVIGATION} pt under the keyboard, not {under}"
    );
    assert!(bottom(&app, "task-header") < keyboard_top);
    Ok(())
}
