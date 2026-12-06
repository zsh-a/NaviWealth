//! V5 runtime states reflect actual platform connectivity; offline never erases
//! a committed meal or replaces it with a fabricated zero.
mod common;
use common::*;
use nsh_core::platform::{Network, NetworkKind};

#[test]
fn offline_notice_follows_the_link_across_all_four_tabs() -> Result<(), String> {
    let (mut app, _) = start(pasta_today(), None);
    let banner = "text:Offline · Your local records are still available.";
    assert!(!app.shows(banner));
    app.set_environment("offline", |env| {
        env.network = Network::new(NetworkKind::None)
    })?;
    for tab in ["Today", "Records", "Assets", "Review"] {
        app.press(&format!("label:{tab}"))?;
        app.wait_for(banner)?;
    }
    app.press("label:Records")?;
    app.wait_for("label:Tomato pasta, 300 kcal")?;
    app.set_environment("connected", |env| {
        env.network = Network::new(NetworkKind::Wifi)
    })?;
    app.wait_for_gone(banner, GONE)?;
    app.wait_for("label:Tomato pasta, 300 kcal")?;
    Ok(())
}

#[test]
fn first_use_has_a_record_entry_and_local_setup_shortcuts() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.wait_for("Nothing recorded today")?;
    app.wait_for("Start recording")?;
    app.wait_for("Connect Garmin")?;
    app.wait_for("label:Body metrics, Log weight")?;
    app.press("Start recording")?;
    app.wait_for("Start with a sentence")?;
    app.press("label:Back")?;
    app.press("label:Records")?;
    app.wait_for("Nothing recorded yet")?;
    app.wait_for("New entry")?;
    app.wait_for("Import statement")?;
    app.press("label:Assets")?;
    app.wait_for("Tell AI to add an account")?;
    app.press("label:Review")?;
    app.wait_for("Build a week of records")?;
    app.wait_for("0 of 7 days logged")?;
    assert!(!app.shows("Generate reading"));
    assert!(!app.shows("Where did the money go?"));
    assert!(!app.shows("text:Finance"));
    Ok(())
}
