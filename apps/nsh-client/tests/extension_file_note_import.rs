//! The generated text-note reader cannot select a file or write a note
//! without separate owner actions, and previews never modify the source.
#![cfg(feature = "extensions")]

mod common;
use common::*;
use rusqlite::Connection;
use std::sync::atomic::{AtomicUsize, Ordering};

const PICK: &str = "id:extension-action-pick-file";
const PROPOSE: &str = "id:extension-action-propose-note";
const REVIEW: &str = "Review file request";
const FILE_GRANT: &str = "text:/^Read text files you pick/";
const NOTE_GRANT: &str = "text:/^Prepare record drafts/";
const SOURCE: &str = "Walked after dinner and felt calmer.";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}

fn grant(db: &Connection, permission: &str) -> bool {
    db.query_row(
        "SELECT granted FROM ext_grants WHERE ext='file-note-import' AND permission=?1",
        [permission],
        |row| row.get(0),
    )
    .unwrap()
}

fn file(app: &mut Headless, picks: &Arc<AtomicUsize>, name: &str, text: &str) {
    let picks = picks.clone();
    let name = name.to_owned();
    let bytes = text.as_bytes().to_vec();
    app.on_pick(move |_| {
        picks.fetch_add(1, Ordering::Relaxed);
        vec![PickedFile::new(
            name.clone(),
            "text/plain",
            ImageData::new(bytes.clone()),
        )]
    });
}

fn select_file(app: &mut Headless, picks: &Arc<AtomicUsize>, name: &str) -> Result<(), String> {
    let before = picks.load(Ordering::Relaxed);
    ready(app, PICK)?;
    app.wait_for(REVIEW)?;
    assert_eq!(picks.load(Ordering::Relaxed), before);
    ready(app, "id:file-task-choose")?;
    app.wait_for(&format!("text:{name}"))?;
    app.wait_for_gone(REVIEW, GONE)?;
    assert_eq!(picks.load(Ordering::Relaxed), before + 1);
    Ok(())
}

#[test]
fn generated_file_note_reads_only_after_consent_and_preserves_exact_confirmed_note()
-> Result<(), String> {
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
    let db = Connection::open(database_in(dir.path())).unwrap();
    let notes = || -> i64 {
        db.query_row("SELECT count(*) FROM review_notes", [], |row| row.get(0))
            .unwrap()
    };
    assert!(!grant(&db, "file-tasks"));
    assert!(!grant(&db, "propose-records"));
    let picks = Arc::new(AtomicUsize::new(0));
    file(&mut app, &picks, "walk.txt", SOURCE);
    app.press("Open extension page")?;
    app.wait_for("text:请在扩展权限中允许选择文本文件，才能预览文件。")?;
    assert!(!app.shows(PICK));
    assert_eq!(picks.load(Ordering::Relaxed), 0);
    app.press("label:Back")?;
    app.press(FILE_GRANT)?;
    assert!(grant(&db, "file-tasks"));
    assert!(!grant(&db, "propose-records"));
    app.press("Open extension page")?;
    ready(&mut app, PICK)?;
    app.wait_for(REVIEW)?;
    assert_eq!(picks.load(Ordering::Relaxed), 0);
    ready(&mut app, "id:file-task-cancel")?;
    app.wait_for_gone(REVIEW, GONE)?;
    assert_eq!(picks.load(Ordering::Relaxed), 0);
    select_file(&mut app, &picks, "walk.txt")?;
    app.wait_for(&format!("text:{SOURCE}"))?;
    app.wait_for("text:如需保存为复盘笔记，请单独授予笔记草稿权限。")?;
    assert!(!app.shows(PROPOSE));
    assert_eq!(notes(), 0);
    app.press("label:Back")?;
    app.press(NOTE_GRANT)?;
    assert!(grant(&db, "propose-records"));
    app.press("Open extension page")?;
    select_file(&mut app, &picks, "walk.txt")?;
    app.wait_for(PROPOSE)?;

    // Selecting an unsupported note replaces the old valid preview and
    // removes its proposal action rather than falling back to old text.
    file(&mut app, &picks, "multi.md", "First line\nSecond line");
    select_file(&mut app, &picks, "multi.md")?;
    app.wait_for("text:复盘笔记只能是单行；文件含换行，不能原样导入。")?;
    assert!(!app.shows(PROPOSE));
    assert!(!app.shows(&format!("text:{SOURCE}")));
    assert_eq!(notes(), 0);
    file(&mut app, &picks, "long.txt", &"x".repeat(281));
    select_file(&mut app, &picks, "long.txt")?;
    app.wait_for("text:原文超过 280 字符，不能原样导入为复盘笔记。")?;
    assert!(!app.shows(PROPOSE));

    // A note longer than the display preview is still proposed in full.
    let exact = format!("{}；完整保留尾部。", "原文".repeat(80));
    file(&mut app, &picks, "complete.MD", &exact);
    select_file(&mut app, &picks, "complete.MD")?;
    app.wait_for(&format!(
        "text:{} 字符 · 显示前 140 字符",
        exact.chars().count()
    ))?;
    assert_eq!(notes(), 0);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_storage WHERE ext='file-note-import' AND body != '{}'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0,
        "file content stays in transient mount state"
    );
    ready(&mut app, PROPOSE)?;
    app.wait_for("Confirm and save")?;
    assert_eq!(notes(), 0);
    app.press("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(
        db.query_row::<String, _, _>("SELECT text FROM review_notes", [], |row| row.get(0))
            .unwrap(),
        exact
    );
    app.press("Undo")?;
    app.wait_for("Save undone")?;
    assert_eq!(notes(), 0);
    assert_eq!(picks.load(Ordering::Relaxed), 5);
    Ok(())
}
