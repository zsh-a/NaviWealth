//! Favorites: saving a meal, logging it again with one tap (and Undo),
//! removing it from the conversation menu (and Undo), and keeping it across a restart and the
//! deletion of the meal it came from.

use crate::common;

use common::*;

const TILE: &str = "id:favorites >> label:Tomato pasta, 300 kcal";
const OPEN: &str = "label:Personal Agent";

fn open_favorites(app: &mut Headless) -> Result<(), String> {
    app.press_ready(OPEN)?;
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Favorite meals")?;
    app.wait_for("text:Favorites")?;
    Ok(())
}

fn stored_favorites(dir: &Path) -> Vec<Value> {
    let connection = rusqlite::Connection::open(database_in(dir)).expect("the database opens");
    let mut statement = connection.prepare("SELECT body FROM saved_meals").unwrap();
    statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|body| serde_json::from_str(&body.unwrap()).unwrap())
        .collect()
}

/// Saves today's pasta as a favorite from its page and goes back to Today.
fn save_pasta(app: &mut Headless) -> Result<(), String> {
    app.wait_for("text:300 kcal")?;
    app.press_ready("Tomato pasta")?;
    app.wait_for("text:Nutrition")?;
    app.press_ready("id:record-more")?;
    app.press_ready("id:record-menu >> text:Save as favorite")?;
    app.wait_for("id:record-menu >> text:Remove from favorites")?;
    Ok(())
}

/// The menu replaces Close with Back.
fn close_meal(app: &mut Headless) -> Result<(), String> {
    app.press_ready("task-sheet >> label:Back")?;
    app.press_ready("task-sheet >> label:Close")
}

#[test]
fn backfill_favorite_uses_the_displayed_date_and_undo_removes_only_that_meal() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    save_pasta(&mut app)?;
    close_meal(&mut app)?;
    app.wait_for_gone("task-sheet", GONE)?;
    open_backfill(&mut app)?;
    app.press_ready("text:Use a favorite meal")?;
    let yesterday = today().plus_days(-1);
    let day = comparison_date(yesterday.0, today().0);
    app.wait_for(&format!("text:Favorites · {day}"))?;
    app.press_ready(TILE)?;
    app.wait_for(&format!("text:Logged Tomato pasta · {day}"))?;
    let meals = stored_meals(dir.path());
    assert_eq!(meals.len(), 2);
    assert!(
        meals
            .iter()
            .any(|meal| meal["day"] == yesterday.to_string() && meal["id"] != "m1")
    );
    app.press_ready("text:Undo")?;
    let kept = stored_meals(dir.path());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["id"], "m1");
    Ok(())
}

#[test]
fn a_favorite_outlives_its_meal_and_logs_with_one_tap() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut fixture = pasta_today();
    let mut value: Value = serde_json::from_str(&fixture[0].1).unwrap();
    value["photos"] = json!({"m1":[[45,55,65],[135,145,155]]});
    fixture[0].1 = value.to_string();
    let (mut app, _) = start_in(Some(dir.path()), fixture, None);
    save_pasta(&mut app)?;
    let kept = stored_favorites(dir.path());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["source_meal"], "m1");
    assert_eq!(kept[0]["foods"][0]["name"], "Pasta");

    // The meal goes; the favorite stays.
    app.press_sheet_action("label:Delete meal")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:Not logged yet")?;

    app.press_ready("id:extension-action-log-meal")?;
    app.press_ready("id:extension-action-favorite-meals")?;
    app.wait_for("text:Favorites")?;
    app.wait_for("text:Edit")?;
    app.press_ready(TILE)?;
    app.wait_for("Logged Tomato pasta")?;
    meals_today(&mut app, 1)?;
    let meals = stored_meals(dir.path());
    assert_eq!(meals.len(), 1);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let mut q=db.prepare("SELECT storage_key FROM record_attachments r JOIN attachments a ON a.id=r.attachment_id WHERE record_id=?1 ORDER BY position").unwrap();
    for id in [
        kept[0]["id"].as_str().unwrap(),
        meals[0]["id"].as_str().unwrap(),
    ] {
        assert_eq!(
            q.query_map([id], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
            ["fixture-m1-0.png", "fixture-m1-1.png"]
        );
    }
    assert_ne!(meals[0]["id"], "m1", "a new meal");
    assert_eq!(meals[0]["day"], today().to_string());
    assert_eq!(meals[0]["foods"][0]["grams"], 300.0);
    assert_eq!(
        meals[0]["foods"][0]["source"]["fdc_id"], "168927",
        "the catalog source is kept: {meals:?}"
    );

    app.press_ready("Undo")?;
    app.wait_for("label:Not logged yet")?;
    assert!(stored_meals(dir.path()).is_empty());
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_favorites(&mut app)?;
    app.wait_for(TILE)?;
    Ok(())
}

#[test]
fn edit_removes_a_favorite_with_undo_and_no_long_press() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    save_pasta(&mut app)?;
    close_meal(&mut app)?;
    app.wait_for(OPEN)?;

    open_favorites(&mut app)?;
    app.wait_for(TILE)?;
    assert!(!app.shows("text:Tap to log · Hold for more"));
    app.press_ready("text:Edit")?;
    app.wait_for("text:Done")?;
    // In Edit a tap removes instead of logging.
    app.press_ready("id:favorites >> label:Remove from favorites, Tomato pasta")?;
    app.wait_for("Removed from favorites")?;
    assert!(stored_favorites(dir.path()).is_empty());
    assert_eq!(stored_meals(dir.path()).len(), 1);

    app.press_ready("Undo")?;
    app.wait_for_gone("Removed from favorites", GONE)?;
    assert_eq!(stored_favorites(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn a_favorite_can_be_removed_from_its_meal() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    save_pasta(&mut app)?;
    app.press_ready("id:record-menu >> text:Remove from favorites")?;
    app.wait_for("id:record-menu >> text:Save as favorite")?;
    assert!(stored_favorites(dir.path()).is_empty());
    Ok(())
}

#[test]
fn failed_favorite_writes_preserve_the_bookmark_and_allow_retry() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    let dialogs = storage_dialogs(&mut app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_favorite BEFORE INSERT ON saved_meals BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    app.press_ready("Tomato pasta")?;
    app.press_ready("id:record-more")?;
    app.press_ready("id:record-menu >> text:Save as favorite")?;
    assert_eq!(dialogs.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(stored_favorites(dir.path()).is_empty());
    app.wait_for("id:record-menu >> text:Save as favorite")?;
    db.execute_batch("DROP TRIGGER reject_favorite").unwrap();
    app.press_ready("id:record-menu >> text:Save as favorite")?;
    app.wait_for("id:record-menu >> text:Remove from favorites")?;
    db.execute_batch("CREATE TRIGGER reject_remove BEFORE DELETE ON saved_meals BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    app.press_ready("id:record-menu >> text:Remove from favorites")?;
    assert_eq!(dialogs.load(std::sync::atomic::Ordering::Relaxed), 2);
    assert_eq!(stored_favorites(dir.path()).len(), 1);
    app.wait_for("id:record-menu >> text:Remove from favorites")?;
    db.execute_batch("DROP TRIGGER reject_remove").unwrap();
    app.press_ready("id:record-menu >> text:Remove from favorites")?;
    app.wait_for("id:record-menu >> text:Save as favorite")?;
    assert!(stored_favorites(dir.path()).is_empty());
    Ok(())
}

#[test]
fn logging_a_favorite_rolls_back_the_meal_when_last_use_cannot_commit() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    save_pasta(&mut app)?;
    let before = stored_favorites(dir.path());
    close_meal(&mut app)?;
    let dialogs = storage_dialogs(&mut app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_last_use BEFORE UPDATE ON saved_meals BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    open_favorites(&mut app)?;
    app.press_ready(TILE)?;
    assert_eq!(dialogs.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(stored_meals(dir.path()).len(), 1);
    assert_eq!(stored_favorites(dir.path()), before);
    app.wait_for(TILE)?;
    db.execute_batch("DROP TRIGGER reject_last_use").unwrap();
    app.press_ready(TILE)?;
    app.wait_for("Logged Tomato pasta")?;
    app.conversation_home()?;
    meals_today(&mut app, 2)?;
    assert_eq!(stored_meals(dir.path()).len(), 2);
    Ok(())
}

#[test]
fn removing_a_favorite_preserves_the_scrolled_strip_and_neighboring_tiles() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    for n in 0..11 {
        let meal = food_meal(&format!("Rice{n}"), 250., Nutrients::new(130., 0., 0., 0.));
        let favorite = navi_health::favorite::Favorite::from_meal(&meal, format!("f{n}"), 1000 + n);
        navi_health::store::save_favorite(&db, &favorite).unwrap();
    }
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    app.press_ready("id:extension-action-log-meal")?;
    app.press_ready("id:extension-action-favorite-meals")?;
    app.wait_for("id:favorites")?;
    app.press_ready("text:Edit")?;
    app.wait_for("text:Done")?;
    app.scroll("id:favorites", nsh_core::geometry::Points(460.0))?;
    app.wait(Duration::from_millis(500))?;
    let tile = |n| format!("id:favorites >> label:Remove from favorites, Rice{n}");
    let x = |app: &Headless, n| {
        app.screen()
            .layout(&tile(n))
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .x
    };
    let first = x(&app, 10);
    let removed = x(&app, 6);
    let neighbor = app.screen().id(&tile(5))?;
    app.press_ready(&tile(6))?;
    app.wait_for("Removed from favorites")?;
    app.wait_for_gone(&tile(6), GONE)?;
    assert_eq!(app.screen().id(&tile(5))?, neighbor);
    assert_eq!(x(&app, 10), first);
    assert_eq!(x(&app, 5), removed);
    Ok(())
}
