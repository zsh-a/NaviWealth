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
    let (mut app, _) = start(Vec::new(), None);
    app.wait_for("从第一条记录开始")?;
    app.wait_for("开始记录")?;
    app.wait_for("连接 Garmin")?;
    app.wait_for("id:extension-action-log-weight")?;
    app.press_ready("开始记录")?;
    app.wait_for("Start with a sentence")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    app.wait_for("所选区间与筛选条件下没有记录。")?;
    app.wait_for("新增记录")?;
    app.wait_for("导入账单")?;
    app.press_ready("label:Assets")?;
    app.wait_for("新增记录")?;
    app.press_ready("label:Review")?;
    app.wait_for("回顾期间")?;
    app.wait_for("本期 0 天 / 前期 0 天")?;
    assert!(!app.shows("Generate reading"));
    assert!(!app.shows("Where did the money go?"));
    assert!(!app.shows("text:Finance"));
    Ok(())
}
