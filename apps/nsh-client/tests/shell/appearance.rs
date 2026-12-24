//! The appearance setting: the engine shows what it asks for at start and
//! on change, and 跟随系统 hands the decision back to the device.

use crate::common;

use common::*;
use nsh_core::{Command, StatusBarConfig, StatusBarStyle};

/// The status bar's content color marks what the engine shows: dark content
/// on the light canvas, light content on the dark one.
fn bar(style: StatusBarStyle) -> Command {
    Command::StatusBar(StatusBarConfig {
        style,
        hidden: false,
        animated: false,
    })
}

#[test]
fn the_app_shows_the_appearance_the_setting_asks_for() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    assert!(
        app.screen().sent(&bar(StatusBarStyle::Dark)),
        "the device asks for light, so the app shows light"
    );

    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Appearance, /")?;
    app.clear_commands();
    app.press_ready("text:Dark")?;
    app.wait_for("text:Dark")?;
    assert!(
        app.screen().sent(&bar(StatusBarStyle::Light)),
        "the app asks for dark and the engine follows"
    );

    // The light and dark samples make the same choice.
    app.clear_commands();
    app.press_ready("id:appearance-sample-light")?;
    assert!(app.screen().sent(&bar(StatusBarStyle::Dark)));
    app.clear_commands();
    app.press_ready("id:appearance-sample-dark")?;
    assert!(app.screen().sent(&bar(StatusBarStyle::Light)));

    // 跟随系统 hands the decision back: the device's light returns, and a
    // device change is followed again while it is chosen.
    app.clear_commands();
    app.press_ready("text:Match system")?;
    app.wait_for("text:Dark")?;
    assert!(app.screen().sent(&bar(StatusBarStyle::Dark)));
    app.clear_commands();
    app.set_environment("the device turns dark", |e| {
        e.color_scheme = nsh_core::platform::ColorScheme::Dark;
    })?;
    assert!(app.screen().sent(&bar(StatusBarStyle::Light)));
    app.clear_commands();
    app.set_environment("the device turns light", |e| {
        e.color_scheme = nsh_core::platform::ColorScheme::Light;
    })?;
    assert!(app.screen().sent(&bar(StatusBarStyle::Dark)));

    // The choice is kept, and a restart applies it before anything is pressed.
    app.clear_commands();
    app.press_ready("text:Dark")?;
    app.wait_for("text:Dark")?;
    assert!(app.screen().sent(&bar(StatusBarStyle::Light)));
    drop(app);
    let entries: Vec<_> = storage.entries().into_iter().collect();
    assert_eq!(saved_preferences(dir.path())["appearance"], "Dark");
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.wait_for("label:Personal Agent")?;
    assert!(
        app.screen().sent(&bar(StatusBarStyle::Light)),
        "the kept dark choice applies at start"
    );
    Ok(())
}

#[test]
fn color_theme_selection_persists_across_restart() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Appearance, /")?;
    app.wait_for("text:Color theme")?;
    for id in [
        "theme-option-iris",
        "theme-option-jade",
        "theme-option-parchment",
        "theme-option-terracotta",
        "theme-option-graphite",
    ] {
        app.wait_for(&format!("id:{id}"))?;
    }
    app.press_ready("id:theme-option-parchment")?;
    drop(app);
    let entries: Vec<_> = storage.entries().into_iter().collect();
    assert_eq!(saved_preferences(dir.path())["theme"], "parchment");
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Appearance, /")?;
    app.wait_for("id:theme-option-parchment")?;
    Ok(())
}

#[test]
fn visual_effects_persist_independently_of_theme_and_mode() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Appearance, /")?;
    app.press_ready("text:Simple")?;
    assert_eq!(saved_preferences(dir.path())["visual_effects"], "simple");
    // A preview makes the same choice as its label.
    app.press_ready("id:effect-sample-liquid")?;
    assert_eq!(saved_preferences(dir.path())["visual_effects"], "liquid");
    app.press_ready("text:Frosted")?;
    app.press_ready("text:Dark")?;
    app.press_ready("id:theme-option-jade")?;
    drop(app);
    let saved = saved_preferences(dir.path());
    assert_eq!(saved["visual_effects"], "frosted");
    assert_eq!(saved["theme"], "jade");
    assert_eq!(saved["appearance"], "Dark");

    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Appearance, /")?;
    app.press_ready("text:Liquid")?;
    assert_eq!(saved_preferences(dir.path())["visual_effects"], "liquid");
    Ok(())
}

#[test]
fn optional_setup_stays_in_its_own_row_and_opens_the_right_editor() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.wait_for("id:settings-index")?;
    assert!(!app.shows("id:settings-status"));
    app.press_ready("label:AI models, Not set up")?;
    app.wait_for("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Storage & backup, No backup yet")?;
    app.press_ready("label:Back")?;
    for group in [
        "text:Records & goals",
        "text:Personal Agent",
        "text:General",
    ] {
        app.wait_for(group)?;
    }
    assert!(!app.shows("text:Data flow"));
    app.press_ready("label:Web search")?;
    app.wait_for("task-sheet >> label:API key")?;
    app.type_ready("label:API key", "sample-local-key")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:/^Web search, Brave/")?;
    app.press_ready("label:/^Web search, /")?;
    assert_eq!(
        app.screen().input_text("label:API key")?,
        Some("sample-local-key")
    );
    app.press_ready("Clear key")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Keep editing".into()));
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for("task-sheet >> label:API key")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Discard".into()));
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:/^Web search, /")?;
    assert_eq!(
        app.screen().input_text("label:API key")?,
        Some("sample-local-key")
    );
    app.press_ready("Clear key")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:Web search")?;
    assert!(!app.shows("label:Garmin 健康"));
    assert!(!app.shows("label:AFU-WL 体脂秤"));
    Ok(())
}

#[test]
fn independent_settings_pages_reflow_and_return_to_index_with_large_text() -> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    let (mut app, _) = start(Vec::new(), None);
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text", |e| e.font_scale = 1.3)?;
    app.press_ready("label:Settings")?;
    for (row, expected_title, control) in [
        (
            "label:/^Appearance, /",
            "Appearance",
            "id:theme-option-iris",
        ),
        (
            "label:/^Body profile & goals, /",
            "Body profile & goals",
            "label:Height",
        ),
        (
            "label:/^Version & updates, /",
            "Version & updates",
            "text:NaviWealth",
        ),
    ] {
        app.press_ready(row)?;
        app.wait_for(&format!("text:{expected_title}"))?;
        let header = app
            .screen()
            .layout("id:page-title")?
            .expect("settings title");
        assert!(!header.clipped && header.bounds.size.width.0 <= 360.0);
        app.wait_for(control)?;
        if expected_title == "Appearance" {
            let mut right = 0.0;
            for choice in ["Match system", "Light", "Dark"] {
                let label = app
                    .screen()
                    .layout(&format!("text:{choice}"))?
                    .expect("mode");
                assert!(!label.clipped && label.bounds.origin.x.0 >= right);
                right = label.bounds.origin.x.0 + label.bounds.size.width.0;
            }
            assert!(right <= 360.0);
        }
        app.back()?;
        app.wait_for("id:settings-index")?;
    }
    app.back()?;
    app.wait_for("label:Personal Agent")?;
    Ok(())
}

#[test]
fn optional_hardware_provider_owns_its_weight_and_settings_entries() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    drop(db);
    let (mut fresh, _) = start_in(Some(dir.path()), Vec::new(), None);
    fresh.wait_for("id:extension-action-log-weight")?;
    fresh.press_ready("id:extension-action-log-weight")?;
    fresh.wait_for("Save weight")?;
    assert!(!fresh.shows("id:weight-scales"));
    fresh.press_ready("task-sheet >> label:Close")?;
    fresh.wait_for_gone("task-sheet", GONE)?;
    fresh.press_ready("label:Settings")?;
    assert!(!fresh.shows("label:AFU-WL 体脂秤"));
    drop(fresh);

    install_optional_fixtures(dir.path(), &[OptionalFixture::AfuWlScale]);
    let (mut enabled, _) = start_in(Some(dir.path()), Vec::new(), None);
    enabled.wait_for("id:extension-action-log-weight")?;
    assert!(!enabled.shows("id:extension-action-scale"));
    enabled.press_ready("id:extension-action-log-weight")?;
    enabled.wait_for("id:weight-scales >> text:Connect scale")?;
    enabled.press_ready("task-sheet >> label:Close")?;
    enabled.wait_for_gone("task-sheet", GONE)?;
    enabled.press_ready("label:Settings")?;
    enabled.press_ready("label:AFU-WL 体脂秤")?;
    enabled.wait_for("id:extension-action-scale")?;
    enabled.open_extension_section("Permissions")?;
    enabled.press_ready("text:Bluetooth measurements")?;
    enabled.wait_for_gone("id:extension-action-scale", GONE)?;
    enabled.press_ready("text:Allow Bluetooth measurements")?;
    enabled.wait_for("id:extension-action-scale")?;
    enabled.wait_for_gone("text:Allow Bluetooth measurements", GONE)?;
    drop(enabled);

    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "UPDATE ext_state SET enabled=0 WHERE ext='afu-wl-scale'",
        [],
    )
    .unwrap();
    drop(db);
    let (mut disabled, _) = start_in(Some(dir.path()), Vec::new(), None);
    disabled.wait_for("id:extension-action-log-weight")?;
    disabled.press_ready("id:extension-action-log-weight")?;
    disabled.wait_for("Save weight")?;
    assert!(!disabled.shows("id:weight-scales"));
    disabled.press_ready("task-sheet >> label:Close")?;
    disabled.wait_for_gone("task-sheet", GONE)?;
    disabled.press_ready("label:Settings")?;
    assert!(!disabled.shows("label:AFU-WL 体脂秤"));
    Ok(())
}

#[test]
fn saved_memories_are_available_directly_from_settings_without_a_model() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:Saved memories")?;
    app.wait_for("text:No saved memories.")?;
    app.press_ready("text:Add memory")?;
    app.type_ready("label:Memory text", "Tea without sugar")?;
    app.press_ready("Save memory")?;
    app.wait_for("text:Tea without sugar")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:/^Saved memories, 1 /")?;
    app.press_ready("label:/^Saved memories, 1 /")?;
    app.wait_for("text:Tea without sugar")?;
    Ok(())
}

#[test]
fn the_dock_keeps_its_labels_and_height_across_tabs() -> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    let (mut app, _) = start(Vec::new(), None);
    app.set_viewport(Size::new(Points(390.0), Points(560.0)))?;
    app.press_ready("label:Review")?;
    app.wait_for("text:Today")?;
    app.wait_for("id:review-presented-period")?;
    let before = app.screen().layout("id:floating-dock-bar")?.expect("dock");
    // The former compact state hid these on scroll; dock-native.test.ts
    // scrolls a long Records pane and checks the same.
    app.press_ready("label:Records")?;
    app.wait_for("id:pane-records")?;
    for name in ["Today", "Records", "Assets", "Review"] {
        app.wait_for(&format!("text:{name}"))?;
    }
    let after = app.screen().layout("id:floating-dock-bar")?.expect("dock");
    assert_eq!(before.bounds.size.height, after.bounds.size.height);
    Ok(())
}

#[test]
fn settings_opens_from_today_and_stays_out_of_the_other_headers() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    for (tab, pane) in [
        ("Records", "pane-records"),
        ("Assets", "pane-assets"),
        ("Review", "pane-review"),
    ] {
        app.press_ready(&format!("label:{tab}"))?;
        app.wait_for(&format!("id:{pane}"))?;
        app.wait_for_gone("label:Settings", GONE)?;
    }
    app.press_ready("label:Today")?;
    app.press_ready("label:Settings")?;
    app.wait_for("label:/^Appearance, /")?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("label:/^Appearance, /", GONE)?;
    Ok(())
}

#[test]
fn tab_switches_and_root_back_keep_one_active_pane_at_large_text() -> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    let (mut app, _) = start(Vec::new(), None);
    for (width, scale, reduced) in [(390.0, 1.15, false), (360.0, 1.3, true)] {
        app.set_viewport(Size::new(Points(width), Points(720.0)))?;
        app.set_environment("font scale and motion", |e| {
            e.font_scale = scale;
            e.reduce_motion = reduced;
        })?;
        for (tab, pane) in [
            ("Records", "pane-records"),
            ("Assets", "pane-assets"),
            ("Review", "pane-review"),
        ] {
            app.press_ready(&format!("label:{tab}"))?;
            app.wait_for(&format!("id:{pane}"))?;
            let active = app
                .screen()
                .layout(&format!("id:{pane}"))?
                .expect("active pane");
            assert!(!active.hidden && active.bounds.size.width.0 <= width + 0.1);
            for other in ["pane-today", "pane-records", "pane-assets", "pane-review"]
                .into_iter()
                .filter(|other| *other != pane)
            {
                app.wait_for_gone(&format!("id:{other}"), GONE)?;
            }
            assert!(app.screen().enabled("label:Personal Agent")?);
        }
        app.back()?;
        app.wait_for("label:Settings")?;
        app.wait_for_gone("id:pane-review", GONE)?;
    }
    // A pushed page still owns Back before the tab-level listener.
    app.press_ready("label:Settings")?;
    app.wait_for("id:settings-index")?;
    app.back()?;
    app.wait_for("label:Settings")?;
    Ok(())
}
