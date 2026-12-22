//! Owner actions for an instrument. A watch never creates a posting.
use super::security_picker::Search;
use crate::{
    features::{finance::ledger, records::ui::gallery},
    i18n::{catalog::copy, s},
    infrastructure::{clock, database as db},
    shell::nav::{self, Route},
    ui::{
        Btn, Icon, Type, Typo, color,
        field::text_input,
        icon,
        sheet::{self, SheetMode},
        toast::show_toast,
    },
};
use navi_finance::{
    catalog::{self, Entry},
    currency::Currency,
    holdings::{self, Security},
};
use nsh_core::{prelude::*, storage::Storage};
use rusqlite::{Connection, params};
use std::rc::Rc;

#[derive(Clone, Default, PartialEq)]
struct Active(Option<Panel>);
#[derive(Clone, PartialEq)]
enum Panel {
    Journal(String),
    Photos(String),
}

fn show(panel: Panel) {
    global::<Active>().set(Active(Some(panel)))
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
fn register(c: &Connection, row: &Entry) -> Result<String, String> {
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
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

/// The saved security behind a listing, and whether it is followed (tracked).
fn saved(row: &Entry) -> Option<(String, bool)> {
    use crate::features::finance::catalog;
    let id = catalog::bindings()
        .into_iter()
        .find(|b| b.market == row.market && b.symbol == row.symbol && b.currency == row.currency)?
        .security;
    let watched = catalog::watched().contains(&id);
    Some((id, watched))
}
fn report(result: Result<(), String>) {
    if let Err(cause) = result {
        log::warn!("watchlist: {cause}");
        show_toast(s().error_transaction_storage, None);
    }
}
fn follow(row: &Entry) -> Result<String, String> {
    let id = db::with(|c| register(c, row)).ok_or("database unavailable")??;
    ledger::load()?;
    crate::features::finance::catalog::watchlist_changed();
    Ok(id)
}
fn follow_id(id: &str) -> Result<(), String> {
    sql(|c| watch(c, id))?;
    crate::features::finance::catalog::watchlist_changed();
    Ok(())
}

/// Stop following. Undo puts the listing back in its old place.
pub(crate) fn unwatch(id: &str) -> Result<(), String> {
    let rank: i64 = sql(|c| {
        c.query_row("SELECT rank FROM watchlist WHERE security=?1", [id], |r| {
            r.get(0)
        })
    })?;
    sql(|c| c.execute("DELETE FROM watchlist WHERE security=?1", [id]))?;
    crate::features::finance::catalog::watchlist_changed();
    let id = id.to_owned();
    show_toast(
        copy("Removed from watchlist", "已移出自选"),
        Some((
            s().undo.into(),
            Rc::new(move || {
                let result = sql(|c| {
                    c.execute(
                        "INSERT OR IGNORE INTO watchlist(security,rank) VALUES(?1,?2)",
                        params![id, rank],
                    )
                });
                crate::features::finance::catalog::watchlist_changed();
                report(result.map(|_| ()));
            }),
        )),
    );
    Ok(())
}

/// Follow or stop following the listing open in a detail page.
pub(crate) fn toggle(id: &str) {
    report(
        if crate::features::finance::catalog::watched().contains(&id.to_owned()) {
            unwatch(id)
        } else {
            follow_id(id)
        },
    );
}

const RECENT: &str = crate::infrastructure::kv_key!("finance.search.recent");
const MAX_RECENT: usize = 8;
fn recent() -> Vec<String> {
    Storage::get_item(RECENT)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}
fn remember(term: String) {
    if term.is_empty() {
        return;
    }
    let mut terms = recent();
    terms.retain(|saved| *saved != term);
    terms.insert(0, term);
    terms.truncate(MAX_RECENT);
    if let Ok(raw) = serde_json::to_string(&terms) {
        let _ = Storage::set_item(RECENT, raw);
    }
}

fn star(entry: &Entry) -> AnyElement {
    let entry = stored(entry.clone());
    let watched = computed(move || entry.with(|e| saved(e)).is_some_and(|(_, watched)| watched));
    nsh_base::button()
        .test_id(&format!("follow-{}", entry.with(|e| e.symbol.clone())))
        .accessibility_label(move || {
            Some(
                if watched.get() {
                    copy("Remove from watchlist", "移出自选")
                } else {
                    copy("Add to watchlist", "加入自选")
                }
                .into(),
            )
        })
        .on_press(move || {
            let row = entry.get();
            report(match untracked(|| saved(&row)) {
                Some((id, true)) => unwatch(&id),
                _ => follow(&row).map(|_| ()),
            });
        })
        .size(px(48.0))
        .mr(px(-12.0))
        .items_center()
        .justify_center()
        .child(dynamic(move || {
            if watched.get() {
                icon(Icon::StarFilled, 20.0, color::accent()).into_element()
            } else {
                icon(Icon::Star, 20.0, color::muted()).into_element()
            }
        }))
        .into_element()
}

/// One full page: search, follow from the result row, or open the listing.
pub(crate) fn search_page() -> nsh_core::element::NavPage {
    let search = Search::new();
    let terms = signal(recent());
    let open = move |entry: Entry| {
        remember(search.text());
        dismiss_keyboard();
        let known = untracked(|| saved(&entry));
        let id = match known {
            Some((id, _)) => Ok(id),
            // Prices are only collected for a followed listing.
            None => follow(&entry).inspect(|_| {
                show_toast(copy("Added to watchlist", "已加入自选"), None);
            }),
        };
        match id {
            Ok(id) => nav::push(Route::Holding(id)),
            Err(cause) => report(Err(cause)),
        }
    };
    let body = view()
        .gap_4()
        .child(search.input())
        .child(when(
            move || search.is_empty() && !terms.with(Vec::is_empty),
            move || {
                view()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                text(|| copy("Recent searches", "最近搜索"))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                            )
                            .child(
                                Btn::ghost()
                                    .size(crate::ui::Size::Small)
                                    .label(|| copy("Clear", "清除").into())
                                    .on_press(move || {
                                        Storage::remove_item(RECENT);
                                        terms.set(Vec::new());
                                    }),
                            ),
                    )
                    .child(view().flex_row().flex_wrap().gap_2().children(
                        terms.get().into_iter().map(move |term| {
                            let label = term.clone();
                            crate::ui::button::suggestion_chip(
                                move || label.clone().into(),
                                || false,
                                move || search.set(term.clone()),
                            )
                        }),
                    ))
            },
        ))
        .child(when(
            move || search.is_empty() && terms.with(Vec::is_empty),
            || {
                text(|| {
                    copy(
                        "Follow a listing without buying it.",
                        "关注证券，无需先记录买入。",
                    )
                })
                .typo(Type::Subhead)
                .text_color(color::muted())
            },
        ))
        .child(search.results(open, Some(star)));
    crate::features::settings::ui::kit::managed_page(
        || copy("Search securities", "搜索证券").into(),
        nav::pop,
        body,
        view(),
        crate::ui::toast::toast_view(|| safe_area().bottom.0 + 12.0),
        None,
    )
}

fn notes(
    id: String,
    draft: Signal<String>,
    editing: Signal<Option<String>>,
    revision: Signal<u32>,
    error: Signal<bool>,
) -> Result<AnyElement, String> {
    let book = ledger::holdings_snapshot();
    let sec = book
        .securities
        .iter()
        .find(|s| s.id == id)
        .ok_or("Unknown listing")?;
    let key = stored(id.clone());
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
            text_input(draft)
                .label(|| copy("Investment note", "投资笔记"))
                .placeholder(|| copy("What changed your view?", "记录判断和关注点")),
        )
        .child(when(
            move || !draft.get().trim().is_empty(),
            move || {
                Btn::primary()
                    .label(|| copy("Save note", "保存笔记").into())
                    .on_press(save)
            },
        ));
    let selected = signal(None::<String>);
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
    let count = history.len();
    for (index, (note, day, price, body_text)) in history.into_iter().enumerate() {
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
        let chosen = move || selected.with(|id| note_id.with(|n| id.as_ref() == Some(n)));
        // A dated line of dots; the actions of one note appear when it is pressed.
        let rail = view()
            .w(px(12.0))
            .items_center()
            .child(
                view()
                    .mt(px(6.0))
                    .size(px(7.0))
                    .rounded_full()
                    .bg(color::accent()),
            )
            .child(
                (index + 1 < count)
                    .then(|| view().flex_1().mt(px(4.0)).w(px(1.0)).bg(color::line())),
            );
        let entry = view()
            .flex_1()
            .min_w(px(0.0))
            .gap_1()
            .pb_4()
            .child(
                crate::ui::surface::row_button(move || {
                    selected.set((!chosen()).then(|| note_id.get()));
                })
                .flex_col()
                .items_start()
                .gap_1()
                .px_0()
                .py_0()
                .child(text(label).typo(Type::Caption).text_color(color::muted()))
                .child(
                    text(body_text.clone())
                        .typo(Type::Body)
                        .text_color(color::ink()),
                ),
            )
            .child((!files.is_empty()).then(|| gallery::preview(files, 110.)))
            .child(when(chosen, move || {
                let edit_text = body_text.clone();
                view()
                    .flex_row()
                    .child(
                        Btn::ghost()
                            .label(|| copy("Edit", "编辑").into())
                            .disabled(move || !draft.get().is_empty())
                            .on_press(move || {
                                editing.set(Some(note_id.get()));
                                draft.set(edit_text.clone());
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
                    )
            }));
        body = body.child(view().flex_row().gap_3().child(rail).child(entry));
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
                Panel::Photos(_) => journal(&owner.get()),
                _ => state.set(Active(None)),
            };
            let nested = matches!(panel, Panel::Photos(_));
            let title = match &panel {
                Panel::Journal(id) => {
                    owner.set(id.clone());
                    copy("Investment notes", "投资笔记")
                }
                Panel::Photos(_) => copy("Photos", "照片"),
            };
            let body = dynamic(move || {
                let _ = revision.get();
                let result = match selected.get() {
                    Panel::Journal(id) => notes(id, draft, editing, revision, error),
                    Panel::Photos(id) => Ok(gallery::editor("investment", id).into_element()),
                };
                result.unwrap_or_else(|_| text(s().error_transaction_storage).into_element())
            });
            sheet::task_sheet(
                move || state.with(|s| s.0.is_some()),
                back,
                || SheetMode::Detail,
                sheet::step_header(move || title.into(), move || nested, back),
                body,
                view().child(when(
                    move || error.get(),
                    || text(s().error_transaction_storage),
                )),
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
