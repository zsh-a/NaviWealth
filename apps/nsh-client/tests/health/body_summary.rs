//! The default Today provider keeps the real measurement date and trend.
use crate::common;
use common::*;

#[test]
fn today_provider_preserves_measurement_date_and_trend() -> Result<(), String> {
    use nsh_core::platform::{Locale, LocaleSettings};
    for back in [0, 1] {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
        drop(app);
        let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
        let day = today().plus_days(-back);
        for offset in 0..15 {
            db.execute(
                "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
                rusqlite::params![
                    day.plus_days(-offset).to_string(),
                    70.0 + f64::from(offset) * 0.1
                ],
            )
            .unwrap();
        }
        drop(db);
        let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
        for tag in ["en", "zh-CN"] {
            let locale = Locale::parse(tag).unwrap();
            app.set_environment("language", |e| {
                e.locale = locale;
                e.locale_settings = LocaleSettings::of(locale);
            })?;
            app.wait_for("text:70.0 kg")?;
            // Extension copy follows the shown language, like native text.
            let (latest, trend) = if tag == "en" {
                ("Latest weight", "7d −0.7 kg")
            } else {
                ("最近体重", "7 天 −0.7 kg")
            };
            app.wait_for(&format!("label:/{latest} · {day}/"))?;
            app.wait_for(&format!("text:/{trend}/"))?;
        }
    }
    Ok(())
}
