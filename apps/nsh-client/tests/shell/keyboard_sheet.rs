//! NSH's Android dialog keeps the full window height and reports the
//! software keyboard inset to the sheet.
use crate::common;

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
    app.press_ready("label:Edit weight")?;
    app.wait_for("task-body-scroll >> label:Weight")?;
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
    assert!(bottom(&app, "task-actions") <= keyboard_top + NAVIGATION + 1.0);
    keyboard(&mut app, 0.0)?;
    let rested = bottom(&app, "task-sheet");
    assert!(
        (rested - HEIGHT).abs() <= 1.0,
        "it returns to the bottom edge ({rested})"
    );
    Ok(())
}

#[test]
fn the_sheet_fits_a_tall_keyboard_using_actual_overlap() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    drop(start_in(Some(dir.path()), Vec::new(), None));
    seed_weight(dir.path(), 70.0);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.set_viewport(Size::new(Points(WIDTH), Points(HEIGHT)))?;
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.press_ready("label:Edit weight")?;
    app.wait_for("task-body-scroll >> label:Weight")?;
    let keyboard_height = 480.0;
    keyboard(&mut app, keyboard_height)?;
    let keyboard_top = HEIGHT - keyboard_height;
    let under = bottom(&app, "task-sheet") - keyboard_top;
    assert!(
        (under - NAVIGATION).abs() <= 1.0,
        "the sheet should reach {NAVIGATION} pt under the keyboard, not {under}"
    );
    assert!(bottom(&app, "task-header") < keyboard_top);
    assert!(bottom(&app, "task-actions") <= keyboard_top + NAVIGATION + 1.0);
    Ok(())
}

#[test]
fn compact_weight_editor_fits_the_available_surface_even_without_keyboard_overlap()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    drop(start_in(Some(dir.path()), Vec::new(), None));
    seed_weight(dir.path(), 70.0);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.set_viewport(Size::new(Points(WIDTH), Points(HEIGHT)))?;
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.press_ready("label:Edit weight")?;
    app.wait_for("task-body-scroll >> label:Weight")?;
    // Keep the navigation inset constant while changing only the viewport.
    keyboard(&mut app, 0.0)?;
    let resting = node(&app, "task-sheet").bounds;
    let short = HEIGHT - KEYBOARD;
    app.set_viewport(Size::new(Points(WIDTH), Points(short)))?;
    let resized = node(&app, "task-sheet").bounds;
    assert!((resized.origin.y.0 + resized.size.height.0 - short).abs() <= 1.0);
    assert!(
        resized.size.height.0 <= resting.size.height.0 + 1.0,
        "resting {resting:?}, resized {resized:?}"
    );
    assert!(
        resized.size.height.0 < short * 0.7,
        "a single value should fit its content, {resized:?}"
    );
    for selector in ["task-body-scroll >> label:Weight", "text:Save weight"] {
        let layout = app.screen().layout(selector)?.unwrap();
        assert!(!layout.clipped && !layout.hidden, "{selector}: {layout:?}");
    }
    assert!(bottom(&app, "task-actions") <= short + 1.0);
    Ok(())
}
