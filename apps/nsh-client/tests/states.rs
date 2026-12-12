//! V5 runtime states reflect actual platform connectivity; offline never erases
//! a committed meal or replaces it with a fabricated zero.
use crate::common;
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
        app.press_ready(&format!("label:{tab}"))?;
        app.wait_for(banner)?;
    }
    app.press_ready("label:Records")?;
    app.wait_for("text:Tomato pasta")?;
    app.set_environment("connected", |env| {
        env.network = Network::new(NetworkKind::Wifi)
    })?;
    app.wait_for_gone(banner, GONE)?;
    app.wait_for("text:Tomato pasta")?;
    Ok(())
}

#[test]
fn first_use_has_a_record_entry_and_local_setup_shortcuts() -> Result<(), String> {
    let (mut app, _) = start(account(true), None);
    app.wait_for("Start with your first record")?;
    app.wait_for("Say something or take a photo. AI turns it into a draft that's saved only after you confirm.")?;
    app.wait_for("Start recording")?;
    assert!(!app.shows("id:extension-action-garmin-settings"));
    assert!(!app.shows("id:extension-action-sync-garmin"));
    app.wait_for("id:extension-action-log-weight")?;
    app.press_ready("Start recording")?;
    app.wait_for("What can I help with?")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    app.wait_for("text:No records yet")?;
    app.wait_for("id:extension-action-new-entry")?;
    app.wait_for("id:extension-action-statement-import")?;
    app.press_ready("label:Assets")?;
    app.wait_for("id:extension-action-tool-create-account")?;
    app.press_ready("label:Review")?;
    app.wait_for("id:review-presented-period")?;
    app.wait_for("text:Start by recording for a week. Review compares spending, intake, weight and net worth across periods.")?;
    assert!(!app.shows("Generate reading"));
    assert!(!app.shows("Where did the money go?"));
    assert!(!app.shows("text:Finance"));
    Ok(())
}
