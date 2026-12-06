//! Native one-file disclosure and stale result handling, through the actual
//! picker contract rather than a script-accessible filesystem.
#![cfg(feature = "extensions")]

mod common;
use common::*;
use nsh_core::{picker::Pick, platform::Lifecycle};

const ACTION: &str = "id:extension-action-pick-file";
const REVIEW: &str = "Review file request";
const GRANT: &str = "text:/^Read text files you pick/";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}

fn open_picker(app: &mut Headless) -> Result<(), String> {
    ready(app, ACTION)?;
    app.wait_for(REVIEW)?;
    let count = app.screen().picks().len();
    ready(app, "id:file-task-choose")?;
    app.wait_until("native text picker", GONE, |screen| {
        screen.picks().len() > count
    })?;
    let Some(Pick::Files(request)) = app.pending_pick() else {
        return Err("expected file picker".into());
    };
    assert_eq!(request.limit, 1);
    assert_eq!(request.max_size, Some(8192));
    assert_eq!(request.filters.len(), 1);
    Ok(())
}

fn file(name: &str, bytes: Vec<u8>) -> PickedFile {
    PickedFile::new(name, "text/plain", ImageData::new(bytes))
}

#[test]
fn explicit_pick_rejects_invalid_files_and_waits_for_current_foreground() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "file-note-import.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::FILE_NOTE_IMPORT.to_vec()),
        )]
    });
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-file-note-import")?;
    app.press("text:文件笔记导入")?;
    app.press(GRANT)?;
    app.press("Open extension page")?;
    app.answer_picks_myself();
    let count = app.screen().picks().len();
    ready(&mut app, ACTION)?;
    app.wait_for(REVIEW)?;
    assert_eq!(app.screen().picks().len(), count);
    ready(&mut app, "id:file-task-cancel")?;
    app.wait_for_gone(REVIEW, GONE)?;
    assert_eq!(app.screen().picks().len(), count);

    open_picker(&mut app)?;
    app.answer_pick(vec![])?;
    app.wait_for_gone(REVIEW, GONE)?;
    assert!(!app.shows("文件预览"));

    for invalid in [
        file("oversized.txt", vec![b'x'; 8193]),
        file("unexpected.pdf", b"Text content".to_vec()),
        file("invalid.txt", vec![0xff, 0xfe]),
    ] {
        open_picker(&mut app)?;
        app.answer_pick(vec![invalid])?;
        app.wait_for_gone(REVIEW, GONE)?;
        app.wait_for("Could not complete the extension action.")?;
        assert!(!app.shows("文件预览"));
    }
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let notes = || {
        db.query_row("SELECT count(*) FROM review_notes", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    let drafts = || {
        db.query_row("SELECT count(*) FROM capture_drafts", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(notes(), 0);
    assert_eq!(drafts(), 0);

    // A changed source storage snapshot while the OS picker owns focus
    // invalidates that exact invocation; its callback cannot deliver bytes.
    open_picker(&mut app)?;
    db.execute("INSERT INTO ext_storage(ext,body) VALUES('file-note-import','{\"changed\":true}') ON CONFLICT(ext) DO UPDATE SET body=excluded.body",[]).unwrap();
    app.answer_pick(vec![file("stale.txt", b"Never delivered".to_vec())])?;
    app.wait_for_gone(REVIEW, GONE)?;
    assert!(!app.shows("Never delivered"));
    assert!(!app.shows("stale.txt"));

    // Android may pause while choosing and report a result before resume.
    // The same current invocation is permitted to finish only on Active.
    open_picker(&mut app)?;
    app.set_environment("picker background", |e| e.lifecycle = Lifecycle::Background)?;
    app.answer_pick(vec![file("kept.md", b"Current text".to_vec())])?;
    assert!(!app.shows("Current text"));
    app.set_environment("picker resumed", |e| e.lifecycle = Lifecycle::Active)?;
    app.wait_for("text:kept.md")?;
    app.wait_for("text:Current text")?;
    app.wait_for_gone(REVIEW, GONE)?;
    assert_eq!(notes(), 0);
    assert_eq!(drafts(), 0);
    let stored: String = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext='file-note-import'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&stored).unwrap(),
        json!({"changed":true})
    );
    let completed:i64=db.query_row("SELECT count(*) FROM ext_audit WHERE ext='file-note-import' AND event='file-task-completed'",[],|r|r.get(0)).unwrap();
    assert_eq!(completed, 1);
    Ok(())
}
