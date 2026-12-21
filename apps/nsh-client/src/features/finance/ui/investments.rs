//! Owner actions for an instrument. A watch never creates a posting.
use super::security_picker::Search;
use crate::{
    features::{finance::ledger, records::ui::gallery},
    i18n::{catalog::copy, s},
    infrastructure::{clock, database as db},
    shell::nav::{self, Route},
    ui::{
        Btn, Type, Typo, color,
        field::text_input,
        sheet::{self, SheetMode},
    },
};
use navi_finance::{
    catalog::{self, Entry},
    currency::Currency,
    holdings::{self, Security},
};
use nsh_core::prelude::*;
use rusqlite::{Connection, params};

#[derive(Clone, Default, PartialEq)]
struct Active(Option<Panel>);
#[derive(Clone, PartialEq)]
enum Panel {
    List,
    Search,
    Journal(String),
    Photos(String),
}

fn show(panel: Panel) {
    global::<Active>().set(Active(Some(panel)))
}
pub(crate) fn watchlist() {
    show(Panel::List)
}
pub(crate) fn journal(id: &str) {
    show(Panel::Journal(id.into()))
}

fn sql<T>(run: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> {
    db::with(run)
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}
fn watch(c: &Connection, id: &str) -> rusqlite::Result<usize> {
    c.execute("INSERT OR IGNORE INTO watchlist(security,rank) VALUES(?1,(SELECT coalesce(max(rank),0)+1 FROM watchlist))",[id])
}
fn register(c: &Connection, row: &Entry) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
    let bindings = catalog::bindings(&tx).map_err(|e| e.to_string())?;
    let id = if let Some(old) = bindings
        .iter()
        .find(|b| b.market == row.market && b.symbol == row.symbol && b.currency == row.currency)
    {
        old.security.clone()
    } else {
        let currency = Currency::parse(&row.currency)
            .filter(|_| row.supported())
            .ok_or("Unsupported listing")?;
        let book = holdings::store::load(&tx).map_err(|e| e.to_string())?;
        let name = holdings::suggested_name(row.name(), &row.symbol, &book.securities);
        let id: String = tx
            .query_row("SELECT lower(hex(randomblob(12)))", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let security = Security::new_in(&id, &name, currency).map_err(|e| e.to_string())?;
        holdings::store::insert_security(&tx, &security).map_err(|e| e.to_string())?;
        catalog::bind(&tx, &row.binding(&id)).map_err(|e| e.to_string())?;
        id
    };
    watch(&tx, &id).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}
fn list() -> Result<AnyElement, String> {
    let ids = sql(|c| {
        c.prepare("SELECT security FROM watchlist ORDER BY rank DESC,security")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })?;
    let book = ledger::holdings_snapshot();
    let mut rows = view().gap_2();
    if ids.is_empty() {
        rows = rows.child(
            text(copy(
                "Follow a listing without buying it.",
                "关注证券，无需先记录买入。",
            ))
            .text_color(color::muted()),
        );
    }
    for id in ids {
        let sec = book
            .securities
            .iter()
            .find(|s| s.id == id)
            .ok_or("Unknown listing")?;
        let quote = book
            .position(sec, clock::today().0)
            .map_err(|e| e.to_string())?
            .quote;
        let value = quote
            .map(|q| {
                format!(
                    "{} {} · {}",
                    sec.currency().code(),
                    holdings::format_units(q.price),
                    q.day
                )
            })
            .unwrap_or_else(|| copy("No quote", "暂无报价").into());
        let label = format!("{}   {}", sec.name, value);
        rows = rows.child(
            Btn::ghost()
                .label(move || label.clone().into())
                .on_press(move || {
                    global::<Active>().set(Active(None));
                    nav::push(Route::Holding(id.clone()));
                }),
        );
    }
    Ok(rows.into_element())
}
fn notes(
    id: String,
    draft: Signal<String>,
    editing: Signal<Option<String>>,
    revision: Signal<u32>,
    error: Signal<bool>,
) -> Result<AnyElement, String> {
    let watched = sql(|c| {
        c.query_row(
            "SELECT EXISTS(SELECT 1 FROM watchlist WHERE security=?1)",
            [&id],
            |r| r.get::<_, bool>(0),
        )
    })?;
    let book = ledger::holdings_snapshot();
    let sec = book
        .securities
        .iter()
        .find(|s| s.id == id)
        .ok_or("Unknown listing")?;
    let key = stored(id.clone());

    let toggle = move || {
        let result = sql(|c| {
            if watched {
                c.execute("DELETE FROM watchlist WHERE security=?1", [key.get()])
            } else {
                watch(c, &key.get())
            }
        });
        if result.is_ok() {
            crate::features::finance::catalog::watchlist_changed();
            revision.update(|n| *n += 1);
        } else {
            error.set(true)
        }
    };
    let save = move || {
        let day = clock::today().0;
        let book = ledger::holdings_snapshot();
        let id = key.get();
        let price = book
            .quotes
            .iter()
            .rev()
            .find(|q| q.security == id && q.day == day)
            .map(|q| q.price);
        let text = draft.get();
        let result = sql(|c| match editing.get() {
            Some(note) => c.execute(
                "UPDATE investment_notes SET body=?1 WHERE id=?2 AND security=?3",
                params![text.trim(), note, id],
            ),
            None => c.execute(
                "INSERT INTO investment_notes(id,security,day,price,body)
                 VALUES(lower(hex(randomblob(12))),?1,?2,?3,?4)",
                params![id, day.to_string(), price, text.trim()],
            ),
        });
        if matches!(result, Ok(1)) {
            editing.set(None);
            draft.set(String::new());
            revision.update(|n| *n += 1);
        } else {
            error.set(true)
        }
    };
    let mut body = view()
        .gap_3()
        .child(text(sec.name.clone()).typo(Type::Headline))
        .child(
            Btn::secondary()
                .label(move || {
                    if watched {
                        copy("Remove from watchlist", "移出自选").into()
                    } else {
                        copy("Add to watchlist", "加入自选").into()
                    }
                })
                .on_press(toggle),
        )
        .child(
            text_input(draft)
                .label(|| copy("Investment note", "投资笔记"))
                .placeholder(|| copy("What changed your view?", "记录判断和关注点")),
        )
        .child(
            Btn::primary()
                .label(|| copy("Save note", "保存笔记").into())
                .disabled(move || draft.get().trim().is_empty())
                .on_press(save),
        );
    let history = sql(|c| {
        c.prepare(
            "SELECT id,day,price,body FROM investment_notes WHERE security=?1 ORDER BY rowid DESC",
        )?
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()
    })?;
    for (note, day, price, body_text) in history {
        let label = price.map_or(day.clone(), |p| {
            format!(
                "{day} · {} {}",
                sec.currency().code(),
                holdings::format_units(p)
            )
        });
        let files = crate::features::records::attachments::current("investment", &note);
        let note_id = stored(note);
        let delete = move || {
            spawn(async move {
                if crate::ui::confirm::destructive(
                    copy("Delete note?", "删除笔记？"),
                    copy(
                        "Photos will be detached from this note.",
                        "同时移除本笔记关联的照片。",
                    ),
                    s().cancel,
                    copy("Delete", "删除"),
                )
                .await
                {
                    if matches!(
                        sql(|c| c
                            .execute("DELETE FROM investment_notes WHERE id=?1", [note_id.get()])),
                        Ok(1)
                    ) {
                        revision.update(|n| *n += 1);
                    } else {
                        error.set(true)
                    }
                }
            })
        };
        body = body
            .child(text(label).typo(Type::Caption).text_color(color::muted()))
            .child(text(body_text.clone()))
            .child((!files.is_empty()).then(|| gallery::preview(files, 110.)))
            .child(
                view()
                    .flex_row()
                    .child(
                        Btn::ghost()
                            .label(|| copy("Edit", "编辑").into())
                            .disabled(move || !draft.get().is_empty())
                            .on_press(move || {
                                editing.set(Some(note_id.get()));
                                draft.set(body_text.clone());
                            }),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("Photos", "照片").into())
                            .disabled(move || !draft.get().is_empty())
                            .on_press(move || show(Panel::Photos(note_id.get()))),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("Delete", "删除").into())
                            .disabled(move || editing.get().is_some())
                            .on_press(move || {
                                delete();
                            }),
                    ),
            );
    }
    Ok(body.into_element())
}

pub(crate) fn host() -> impl IntoElement {
    let state = global::<Active>();
    let owner = signal(String::new());
    sheet::retained_after_close(
        move || state.get().0,
        move |panel| {
            let revision = signal(0u32);
            let draft = signal(String::new());
            let editing = signal(None);
            let error = signal(false);
            let selected = stored(panel.clone());
            let back = move || match selected.get() {
                Panel::Search => watchlist(),
                Panel::Photos(_) => journal(&owner.get()),
                _ => state.set(Active(None)),
            };
            let nested = matches!(panel, Panel::Search | Panel::Photos(_));
            let title = match &panel {
                Panel::List => copy("Watchlist", "自选证券"),
                Panel::Journal(id) => {
                    owner.set(id.clone());
                    copy("Investment notes", "投资笔记")
                }
                Panel::Search => copy("Add to watchlist", "加入自选"),
                Panel::Photos(_) => copy("Photos", "照片"),
            };
            let body = dynamic(move || {
                let _ = revision.get();
                let result = match selected.get() {
                    Panel::List => list(),
                    Panel::Search => {
                        let search = Search::new();
                        Ok(view()
                            .gap_2()
                            .child(search.input())
                            .child(search.results(move |entry| {
                                let result = db::with(|c| register(c, &entry))
                                    .ok_or_else(|| "database unavailable".to_string())
                                    .and_then(|r| r)
                                    .and_then(|_| ledger::load());
                                if result.is_ok() {
                                    crate::features::finance::catalog::watchlist_changed();
                                    watchlist()
                                } else {
                                    error.set(true)
                                }
                            }))
                            .into_element())
                    }
                    Panel::Journal(id) => notes(id, draft, editing, revision, error),
                    Panel::Photos(id) => Ok(gallery::editor("investment", id).into_element()),
                };
                result.unwrap_or_else(|_| text(s().error_transaction_storage).into_element())
            });
            let action = matches!(panel, Panel::List).then(|| {
                Btn::primary()
                    .label(|| copy("Add to watchlist", "加入自选").into())
                    .on_press(|| show(Panel::Search))
            });
            sheet::task_sheet(
                move || state.with(|s| s.0.is_some()),
                back,
                || SheetMode::Detail,
                sheet::step_header(move || title.into(), move || nested, back),
                body,
                view()
                    .child(when(
                        move || error.get(),
                        || text(s().error_transaction_storage),
                    ))
                    .child(action),
            )
            .into_element()
        },
        || {},
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watching_an_instrument_twice_never_creates_an_opening_or_a_second_identity() {
        let mut connection = Connection::open_in_memory().unwrap();
        db::migrate(&mut connection).unwrap();
        let c = &connection;
        let row = Entry {
            symbol: "ABC".into(),
            market: "us_stock".into(),
            kind: "stock".into(),
            currency: "USD".into(),
            english: "Example".into(),
            chinese: String::new(),
            pinyin: String::new(),
            initials: String::new(),
            aliases: String::new(),
        };
        register(c, &row).unwrap();
        register(c, &row).unwrap();
        let book = holdings::store::load(c).unwrap();
        assert_eq!(book.securities.len(), 1);
        assert!(book.trades.is_empty());
        assert!(
            navi_finance::repository::transactions(c)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            c.query_row("SELECT count(*) FROM watchlist", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
}
